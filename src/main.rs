#![windows_subsystem = "windows"]
mod design;
use design::*;
mod engine;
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
    match install::init() {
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
                    &HSTRING::from(format!("Could not open Fynroll folders. {e}")),
                    w!("Fynroll"),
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
        "Fynroll",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, tray::Tray::install(cc))))),
    )?;
    updates::relaunch();
    Ok(())
}
struct App {
    design: Design,
    settings_page: bool,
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
    loaded: bool,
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
            loaded: false,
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
        self.note = if next.is_none() {
            "Choose an available source and audio devices."
        } else if self.saving {
            "Finishing clip before changing settings…"
        } else if self.active {
            "Applying changes and restarting the buffer…"
        } else {
            "Starting replay buffer…"
        }
        .into();
        let _ = self.tx.send(Cmd::Apply(self.revision, next));
    }
    fn events(&mut self, ctx: &Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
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
                Event::Started(id, h) => {
                    if id != self.revision {
                        continue;
                    }
                    self.secs = 0;
                    self.picture = false;
                    self.waiting = false;
                    self.active = true;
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
                    self.saving = false;
                    self.secs = 0;
                }
                Event::Status(n, p) => {
                    if self.waiting {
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
            ui.label(text("Recording", 20., WHITE).font(bold(20.)));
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
            label(ui, "PC AUDIO");
            let mut out = self.devices.outputs.clone();
            if !self.c.screen {
                out.insert(0, ("Selected program only".into(), "app".into()));
            }
            select(ui, "out", &out, &mut self.c.pc, "Device unavailable");
            label(ui, "MICROPHONE");
            select(
                ui,
                "mic",
                &self.devices.inputs,
                &mut self.c.mic,
                "Device unavailable",
            );
            label(ui, "VIDEO QUALITY");
            self.c.q = segments(ui, "quality", &["720p", "1080p", "1440p"], self.c.q);
            label(ui, "FRAME RATE   /   FPS");
            let i = RATES.iter().position(|&n| n == self.c.fps).unwrap_or(1);
            self.c.fps = RATES[segments(ui, "fps", &["24", "30", "60", "120"], i)];
            ui.add_space(4.);
            ui.label(text(
                format!(
                    "{} H.264   ·   {} Mbps   ·   MP4",
                    engine::encoder_name(),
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
        if self.loaded && self.c != before {
            if self.c.same_capture(&before) {
                if before.keys != self.c.keys {
                    self.registered = [false; 4];
                    self.rebinding = true;
                }
                let _ = self.tx.send(Cmd::Bindings(self.c.keys, self.c.seconds));
            } else {
                self.apply();
            }
        }
        if self.loaded
            && (self.c != before || !self.c.id.is_empty())
            && self.stored.as_ref() != Some(&self.c)
        {
            if settings::store(&self.c).is_err() {
                self.bad = true;
                self.note = "Unable to save settings.json.".into();
            }
            self.stored = Some(self.c.clone());
        }
    }
}
