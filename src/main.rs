#![windows_subsystem = "windows"]
mod design;
use design::*;
mod encoding;
mod engine;
mod games;
mod install;
mod library;
mod notify;
mod preferences;
mod runtime;
mod settings;
mod shortcuts;
mod sound;
mod startup;
mod tray;
mod updates;
mod worker;
use eframe::egui::*;
use engine::{RATES, RESOLUTIONS};
use library::*;
use shortcuts::LENGTHS;
use std::{path::PathBuf, sync::mpsc::*, thread};
use worker::Event;
use worker::*;
const BG: Color32 = Color32::from_rgb(14, 15, 19);
const PANEL: Color32 = Color32::from_rgb(25, 27, 33);
const INPUT: Color32 = Color32::from_rgb(38, 41, 49);
const DIM: Color32 = Color32::from_rgb(158, 167, 190);
const WHITE: Color32 = Color32::from_rgb(243, 245, 251);
const GREEN: Color32 = Color32::from_rgb(187, 248, 111);
const PURPLE: Color32 = Color32::from_rgb(166, 148, 255);
fn brand_pixels() -> &'static [u8] {
    include_bytes!(concat!(env!("OUT_DIR"), "/brand.rgba"))
}
fn main() -> eframe::Result {
    match updates::wait_for_restart().and_then(|_| install::init()) {
        Ok(false) => return Ok(()),
        Ok(true) => {}
        Err(e) => {
            if std::env::args_os()
                .nth(1)
                .is_some_and(|a| a == "--prepare-installed")
            {
                std::process::exit(1);
            }
            use windows::{
                core::{w, HSTRING},
                Win32::UI::WindowsAndMessaging::*,
            };
            unsafe {
                MessageBoxW(
                    None,
                    &HSTRING::from(format!("Could not start Flick. {e}")),
                    w!("Flick by Tithiss"),
                    MB_OK | MB_ICONERROR,
                );
            }
            return Ok(());
        }
    }
    if tray::existing(startup::background()) {
        return Ok(());
    }
    let icon = brand_pixels().to_vec();
    let viewport = ViewportBuilder::default()
        .with_visible(!startup::background())
        .with_active(!startup::background())
        .with_inner_size([1150., 766.])
        .with_min_inner_size([810., 590.])
        .with_icon(IconData {
            rgba: icon,
            width: 128,
            height: 128,
        });
    eframe::run_native(
        "Flick by Tithiss",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, tray::Tray::install(cc))))),
    )?;
    Ok(())
}
struct App {
    design: Design,
    settings_page: bool,
    tab: usize,
    tab_at: std::time::Instant,
    focused: Option<String>,
    filter: Option<String>,
    available: Option<updates::Update>,
    ready: Option<updates::Ready>,
    update_job: Option<Receiver<anyhow::Result<preferences::ResultKind>>>,
    auto_update: bool,
    update_note: String,
    tray: Option<tray::Tray>,
    stored: Option<Config>,
    startup: startup::Startup,
    revision: u64,
    first_run: bool,
    tx: Sender<Cmd>,
    rx: Receiver<Event>,
    thread: Option<thread::JoinHandle<()>>,
    jobs: Sender<PathBuf>,
    images: Receiver<(PathBuf, Option<ColorImage>)>,
    dir: PathBuf,
    clips: Vec<Clip>,
    devices: Devices,
    c: Config,
    encoder: Option<engine::CaptureMode>,
    loaded: bool,
    edited_during_startup: bool,
    active: bool,
    waiting: bool,
    saving: bool,
    registered: [bool; 4],
    rebinding: bool,
    secs: u32,
    picture: bool,
    note: String,
    bad: bool,
    query: String,
}
impl Drop for App {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Exit);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
fn text(s: impl Into<String>, size: f32, c: Color32) -> RichText {
    RichText::new(s).size(size).color(c)
}
fn label(ui: &mut Ui, s: &str) {
    ui.add_space(6.);
    ui.label(text(s, 12., DIM).font(bold(12.)));
}
fn select(ui: &mut Ui, k: &str, list: &Choices, id: &mut String, empty: &str) {
    let title = list
        .iter()
        .find(|x| x.1 == *id)
        .map(|x| x.0.as_str())
        .unwrap_or(empty);
    let width = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 36.;
        ComboBox::from_id_salt(k)
            .width(width)
            .truncate()
            .selected_text(text(title, 14., WHITE))
            .show_ui(ui, |ui| {
                ui.set_width(width - 14.);
                for (n, v) in list {
                    ui.selectable_value(id, v.clone(), n).on_hover_text(n);
                }
            })
            .response
            .on_hover_text(title);
    });
}
fn segments(ui: &mut Ui, name: &str, items: &[&str], mut active: usize) -> usize {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
    let step = (rect.width() - 6.) / items.len() as f32;
    let p = ui.painter().clone();
    p.rect_filled(rect, 11., BG);
    let cell = |i: f32| Rect::from_min_size(rect.min + vec2(3. + i * step, 3.), vec2(step, 34.));
    for (i, _) in items.iter().enumerate() {
        let res = ui
            .interact(cell(i as f32), ui.id().with((name, i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if res.clicked() {
            active = i;
        }
        let hover = ui.ctx().animate_bool_with_time(res.id, res.hovered(), 0.12);
        if hover > 0. {
            p.rect_filled(res.rect, 8., INPUT.gamma_multiply(hover));
        }
    }
    let pos = ui
        .ctx()
        .animate_value_with_time(ui.id().with(name), active as f32, 0.18);
    p.rect_filled(cell(pos), 8., GREEN);
    for (i, title) in items.iter().enumerate() {
        let tint = (1. - (pos - i as f32).abs()).clamp(0., 1.);
        p.text(
            cell(i as f32).center(),
            Align2::CENTER_CENTER,
            *title,
            bold(14.),
            WHITE.lerp_to_gamma(BG, tint),
        );
    }
    active
}
fn btn(ui: &mut Ui, s: &str, w: f32, h: f32, on: bool) -> Response {
    ui.add_sized(
        [w, h],
        Button::new(text(s, 14., if on { BG } else { WHITE }).font(bold(14.)))
            .fill(if on { GREEN } else { INPUT })
            .corner_radius(8),
    )
}
fn open(path: &std::path::Path) {
    use windows::{
        core::HSTRING,
        Win32::{
            Foundation::HWND,
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        },
    };
    unsafe {
        let _ = ShellExecuteW(
            HWND::default(),
            windows::core::w!("open"),
            &HSTRING::from(path.as_os_str()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}
impl App {
    fn new(ctx: &Context, tray: Option<tray::Tray>) -> Self {
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = BG;
        style.visuals.widgets.inactive.bg_fill = INPUT;
        style.visuals.widgets.inactive.weak_bg_fill = INPUT;
        style.visuals.selection.bg_fill = Color32::from_rgb(66, 62, 99);
        style.visuals.override_text_color = Some(WHITE);
        style.spacing.item_spacing = vec2(8., 7.);
        style.spacing.button_padding = vec2(10., 6.);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        design::style(ctx, style);
        if tray.is_none() && startup::background() {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        let dir = install::clips();
        let _ = std::fs::create_dir_all(&dir);
        let (jobs, j) = channel::<PathBuf>();
        let (i, images) = channel();
        let cx = ctx.clone();
        thread::spawn(move || {
            while let Ok(p) = j.recv() {
                let im = thumbnail(&p).ok();
                if i.send((p, im)).is_err() {
                    break;
                }
                cx.request_repaint();
            }
        });
        let prefs = settings::read();
        let valid = prefs.is_ok();
        let stored = prefs.ok().flatten();
        let first_run = valid && stored.is_none();
        let mut c = stored
            .clone()
            .unwrap_or_else(|| settings::first(&Devices::default()));
        if !valid {
            c.id.clear();
        }
        let (tx, rx, t) = spawn(ctx.clone(), dir.clone(), c.clone(), first_run);
        let mut app = Self {
            tray,
            design: Design::new(),
            settings_page: false,
            tab: 0,
            tab_at: std::time::Instant::now(),
            focused: None,
            filter: None,
            available: None,
            ready: None,
            update_job: None,
            auto_update: !install::data("offline.flag").exists(),
            update_note: String::new(),
            stored,
            startup: startup::Startup::load(),
            revision: 1,
            first_run,
            tx,
            rx,
            thread: Some(t),
            jobs,
            images,
            clips: list(&dir),
            dir,
            devices: Devices::default(),
            c,
            encoder: None,
            loaded: false,
            edited_during_startup: false,
            active: false,
            waiting: true,
            saving: false,
            registered: [false; 4],
            rebinding: false,
            secs: 0,
            picture: false,
            note: if std::path::Path::new("Fynroll-ffmpeg-9.1.exe").exists() {
                "Initializing capture devices…"
            } else {
                "Preparing FFmpeg from GitHub (119 MB)…"
            }
            .into(),
            bad: false,
            query: String::new(),
        };
        if app.auto_update {
            app.check_updates(ctx, false);
        }
        app
    }
    fn reload(&mut self) {
        let mut old: std::collections::HashMap<_, _> = self
            .clips
            .drain(..)
            .filter_map(|c| c.thumb.map(|t| ((c.path, c.time), t)))
            .collect();
        self.clips = list(&self.dir);
        for clip in &mut self.clips {
            clip.thumb = old.remove(&(clip.path.clone(), clip.time));
            clip.requested = clip.thumb.is_some();
        }
    }
    fn apply(&mut self) {
        self.revision += 1;
        self.secs = 0;
        self.picture = false;
        self.bad = false;
        let next = if !self.c.id.is_empty() {
            Some(self.c.clone())
        } else {
            None
        };
        self.waiting = true;
        self.note = if next.is_none() && self.c.follows() {
            "Waiting for a game or a selected program."
        } else if next.is_none() {
            "Choose an available source and audio devices."
        } else if self.saving {
            "Finishing clip before changing settings…"
        } else if self.active {
            "Applying changes and restarting the buffer…"
        } else {
            "Starting replay buffer…"
        }
        .into();
        let _ = self.tx.send(Cmd::Apply(self.revision, self.c.clone()));
    }
    fn events(&mut self, ctx: &Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Event::Focus(id, game) => {
                    if id == self.revision {
                        self.focused = game;
                    }
                }
                Event::Devices(d) => {
                    self.devices = d;
                    if !self.loaded {
                        self.loaded = true;
                        if self.first_run && self.c.screen && self.c.id.is_empty() {
                            let primary = settings::first(&self.devices);
                            self.c.id = primary.id;
                            self.c.label = primary.label;
                        }
                        if self.c.id.is_empty() {
                            self.note = "Choose a source to start replay.".into();
                        }
                    }
                }
                Event::Started(id, h, mode) => {
                    if id != self.revision {
                        continue;
                    }
                    self.secs = 0;
                    self.picture = false;
                    self.waiting = false;
                    self.active = true;
                    self.encoder = Some(mode);
                    self.registered = h;
                    self.rebinding = false;
                    self.note = "Replay active.".into();
                    self.bad = false;
                }
                Event::Stopped(id) => {
                    if id != self.revision {
                        continue;
                    }
                    self.waiting = false;
                    self.active = false;
                    self.encoder = None;
                    self.picture = false;
                    self.saving = false;
                    self.secs = 0;
                }
                Event::Status(id, n, p) => {
                    if self.waiting || id != self.revision {
                        continue;
                    }
                    self.secs = n;
                    self.picture = p;
                    if n > 0 && self.note.starts_with("Waiting for the first second") {
                        self.note = "Replay active.".into();
                        self.bad = false;
                    }
                }
                Event::Bindings(id, keys) => {
                    if self.revision == id {
                        self.registered = keys;
                        self.rebinding = false;
                    }
                }
                Event::Busy => {
                    self.note =
                        "Still saving the previous clip. Press again when it finishes.".into();
                    self.bad = true;
                }
                Event::Saving => {
                    self.saving = true;
                    self.note = "Saving MP4…".into();
                    self.bad = false;
                }
                Event::Saved(n) => {
                    self.saving = false;
                    self.design.saved = Some(std::time::Instant::now());
                    self.note = format!("Saved {n}");
                    self.bad = false;
                    self.query.clear();
                    self.reload();
                }
                Event::Error(e) => {
                    self.saving = false;
                    self.note = e;
                    self.bad = true;
                }
            }
        }
        while let Ok((path, img)) = self.images.try_recv() {
            if let Some(c) = self.clips.iter_mut().find(|c| c.path == path) {
                c.thumb = img.map(|v| ctx.load_texture("thumbnail", v, TextureOptions::LINEAR));
            }
        }
    }
    fn controls(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        ui.horizontal(|ui| {
            ui.label(text("Capture source", 20., WHITE).font(bold(20.)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.loaded,
                        Button::new(text("Refresh", 13., PURPLE)).frame(false),
                    )
                    .clicked()
                {
                    let _ = self.tx.send(Cmd::Refresh);
                    self.reload();
                }
            });
        });
        ui.scope(|ui| {
            label(ui, "VIDEO SOURCE");
            ui.horizontal(|ui| {
                for (mode, name) in [(false, "Program"), (true, "Screen")] {
                    if btn(ui, name, (w - 8.) / 2., 34., self.c.screen == mode).clicked()
                        && self.c.screen != mode
                    {
                        self.c.screen = mode;
                        self.c.id.clear();
                        self.c.label.clear();
                        self.c.pc = if mode { "default" } else { "app" }.into();
                    }
                }
            });
            let list = if self.c.screen {
                &self.devices.screens
            } else {
                &self.devices.windows
            };
            select(
                ui,
                "video",
                list,
                &mut self.c.id,
                if self.c.screen {
                    "Select a display"
                } else {
                    "Select an open window"
                },
            );
            if let Some(source) = list.iter().find(|x| x.1 == self.c.id) {
                self.c.label = source.0.clone();
            }
            self.game_controls(ui);
            ui.checkbox(&mut self.c.options.cursor, "Include mouse cursor");
        });
    }
    fn audio_controls(&mut self, ui: &mut Ui) {
        ui.label(text("Recording audio", 20., WHITE).font(bold(20.)));
        label(ui, "PC AUDIO");
        let mut out = self.devices.outputs.clone();
        if !self.c.screen {
            out.insert(0, ("Selected program only".into(), "app".into()));
        }
        select(ui, "out", &out, &mut self.c.pc, "Device unavailable");
        ui.add_enabled_ui(!self.c.pc.is_empty(), |ui| {
            preferences::level(ui, "PC level", &mut self.c.options.levels[0])
        });
        label(ui, "MICROPHONE");
        select(
            ui,
            "mic",
            &self.devices.inputs,
            &mut self.c.mic,
            "Device unavailable",
        );
        ui.add_enabled_ui(!self.c.mic.is_empty(), |ui| {
            preferences::level(ui, "Mic level", &mut self.c.options.levels[1])
        });
        ui.add_space(6.);
        ui.label(text(
            "Desktop audio can include calls and music. Choose Program mode to isolate a game.",
            13.,
            DIM,
        ));
    }
    fn game_controls(&mut self, ui: &mut Ui) {
        if self.c.screen {
            ui.label(text(
                "Screen capture stays on the selected display when a game opens.",
                13.,
                DIM,
            ));
            return;
        }
        ui.add_space(8.);
        ui.checkbox(&mut self.c.options.auto_game, "Follow foreground games");
        if !self.c.follows() {
            return;
        }
        if let Some(game) = &self.focused {
            ui.label(text(
                format!("Following {game}   ·   Alt-Tab keeps the game selected."),
                13.,
                GREEN,
            ));
        } else {
            ui.label(text(
                "Switches to a recognized game when you play. Alt-Tab keeps the game selected.",
                13.,
                DIM,
            ));
        }
        let exe = games::exe(&self.c.id);
        if !exe.is_empty() && games::known(exe).is_none() {
            let extra = &mut self.c.options.extra_games;
            let mut marked = extra.iter().any(|s| s.eq_ignore_ascii_case(exe));
            if ui
                .checkbox(&mut marked, format!("Also recognize {exe} as a game"))
                .changed()
            {
                extra.retain(|s| !s.eq_ignore_ascii_case(exe));
                if marked {
                    extra.push(exe.to_owned());
                }
            }
        }
    }
    fn video_controls(&mut self, ui: &mut Ui) {
        ui.scope(|ui| {
            ui.label(text("Video quality", 20., WHITE).font(bold(20.)));
            label(ui, "RESOLUTION");
            self.c.q = segments(ui, "quality", &["720p", "1080p", "1440p"], self.c.q);
            label(ui, "FRAME RATE   /   FPS");
            let i = RATES.iter().position(|&n| n == self.c.fps).unwrap_or(1);
            self.c.fps = RATES[segments(ui, "fps", &["24", "30", "60", "120"], i)];
            use encoding::Preference::*;
            label(ui, "VIDEO ENCODER");
            let choices = [Automatic, Gpu, Cpu];
            let pref = &mut self.c.options.encoder;
            *pref = choices[segments(
                ui,
                "encoder",
                &["Automatic", "GPU", "CPU"],
                choices.iter().position(|v| v == pref).unwrap_or(0),
            )];
            let current = self
                .encoder
                .filter(|_| self.active && !self.waiting && self.picture);
            let fallback = *pref == Gpu && current == Some(engine::CaptureMode::Software);
            let hint = match *pref {
                Automatic => "Tests hardware support and switches if encoding falls behind.",
                Gpu if fallback => "GPU unavailable. Recording on CPU. Select Automatic to retry.",
                Gpu => "Prefers NVENC, AMD AMF or Intel Quick Sync. CPU is the backup.",
                Cpu => "Uses x264 on the CPU. High frame rates can affect gameplay.",
            };
            ui.label(text(hint, 13., if fallback { PURPLE } else { DIM }));
            ui.add_space(4.);
            ui.label(text(
                format!(
                    "{}   ·   H.264   ·   {} Mbps   ·   MP4",
                    current.map_or("Waiting for video", |m| m.name()),
                    engine::bitrate(self.c.q, self.c.fps) / 1000
                ),
                12.,
                DIM,
            ));
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.events(ctx);
        self.poll_update();
        if tray::check_requested() && self.auto_update {
            self.check_updates(ctx, false);
        }
        let before = self.c.clone();
        self.dashboard(ctx);
        if !self.loaded && self.c != before {
            self.edited_during_startup = true;
        }
        let queued = self.loaded && std::mem::take(&mut self.edited_during_startup);
        if queued {
            self.apply();
        } else if self.loaded && self.c != before {
            if self.c.same_capture(&before) {
                if before.keys != self.c.keys {
                    self.registered = [false; 4];
                    self.rebinding = true;
                }
                let _ = self.tx.send(Cmd::Live(
                    self.c.keys,
                    self.c.seconds,
                    self.c.options.feedback,
                    self.c.options.levels,
                ));
            } else {
                self.apply();
            }
        }
        if self.loaded
            && (queued || self.c != before || !self.c.id.is_empty())
            && self.stored.as_ref() != Some(&self.c)
        {
            if settings::store(&self.c).is_err() {
                self.bad = true;
                self.note = "Unable to save settings.json.".into();
            } else {
                self.stored = Some(self.c.clone());
            }
        }
    }
}
