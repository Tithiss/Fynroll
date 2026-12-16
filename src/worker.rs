use crate::{
    encoding::{Monitor, Preference, Selector},
    engine::*,
    games, library,
    notify::Feedback,
    shortcuts::{self, Keys, Registered},
};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::*,
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
pub type Choices = Vec<(String, String)>;
#[derive(Default)]
pub struct Devices {
    pub windows: Choices,
    pub screens: Choices,
    pub outputs: Choices,
    pub inputs: Choices,
}
impl Devices {
    fn scan(e: &Engine) -> Self {
        let mut screens = e.choices("monitor_capture", "monitor_id");
        for (i, (n, _)) in screens.iter_mut().enumerate() {
            *n = format!(
                "Screen {}  ·  {}",
                i + 1,
                n.replace("PrimaryMonitor", "Primary")
            );
        }
        let mut windows = e.choices("window_capture", "window");
        windows.retain(|(n, _)| !n.to_lowercase().starts_with("[fynroll.exe]"));
        windows.sort();
        let mut outputs = vec![
            ("Off".into(), "".into()),
            ("Default playback device".into(), "default".into()),
        ];
        outputs.extend(e.choices("wasapi_output_capture", "device_id"));
        let mut inputs = vec![
            ("Off".into(), "".into()),
            ("Default microphone".into(), "default".into()),
        ];
        inputs.extend(e.choices("wasapi_input_capture", "device_id"));
        Self {
            screens,
            windows,
            outputs,
            inputs,
        }
    }
}
#[derive(Clone, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub screen: bool,
    pub id: String,
    pub label: String,
    pub pc: String,
    pub mic: String,
    pub q: usize,
    #[serde(default)]
    pub fps: u32,
    #[serde(default)]
    pub keys: Keys,
    pub seconds: u32,
    #[serde(default)]
    pub options: Options,
}
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub encoder: Preference,
    pub auto_game: bool,
    pub cursor: bool,
    pub extra_games: Vec<String>,
    pub feedback: Feedback,
    pub levels: [u8; 2],
}
impl Default for Options {
    fn default() -> Self {
        Self {
            encoder: Preference::Automatic,
            auto_game: true,
            cursor: true,
            extra_games: vec![],
            feedback: Feedback::default(),
            levels: [100, 100],
        }
    }
}
impl Config {
    pub fn follows(&self) -> bool {
        !self.screen && self.options.auto_game
    }
    fn target(&self, follow: &games::Follow) -> Option<Self> {
        let mut c = self.clone();
        if self.follows() {
            if let Some(g) = &follow.active {
                c.id = g.id.clone();
                c.label = g.name.clone();
            }
        }
        (!c.id.is_empty()).then_some(c)
    }
}
impl Config {
    pub fn capacity(&self) -> u32 {
        shortcuts::capacity(&self.keys, self.seconds)
    }
    pub fn same_capture(&self, other: &Self) -> bool {
        self.screen == other.screen
            && self.id == other.id
            && self.pc == other.pc
            && self.mic == other.mic
            && self.q == other.q
            && self.fps == other.fps
            && self.options.encoder == other.options.encoder
            && self.options.cursor == other.options.cursor
            && self.follows() == other.follows()
            && self.options.extra_games == other.options.extra_games
    }
}
pub enum Cmd {
    Live(Keys, u32, Feedback, [u8; 2]),
    Refresh,
    Apply(u64, Config),
    Save,
    Exit,
}
pub enum Event {
    Devices(Devices),
    Focus(u64, Option<String>),
    Started(u64, [bool; 4], CaptureMode),
    Busy,
    Status(u64, u32, bool),
    Saving,
    Bindings(u64, [bool; 4]),
    Saved(String),
    Error(String),
    Stopped(u64),
}
fn foreground(label: &str) -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut info).as_bool()
            || label
                .rsplit_once("@ ")
                .and_then(|(_, s)| s.split_whitespace().next())
                != Some(format!("{},{}", info.rcMonitor.left, info.rcMonitor.top).as_str())
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let path = process_path(pid)?;
        let mut buf = [0u16; 1024];
        let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        Some(games::describe(&path, &String::from_utf16_lossy(&buf[..n])).0)
    }
}
fn identity(c: &Config) -> (String, String) {
    let program = if c.screen {
        foreground(&c.label).unwrap_or_else(|| c.label.split("  ·").next().unwrap().into())
    } else {
        c.label.split("  ·  ").next().unwrap_or(&c.label).to_owned()
    };
    let program = program.replace(['\n', '\r'], " ");
    let title = crate::library::clean(&program);
    let (_, h) = RESOLUTIONS[c.q];
    let f = c.fps;
    let src = if c.screen {
        format!("  /  {}", c.label.split("  ·").next().unwrap())
    } else {
        String::new()
    };
    (title, format!("{program}{src}  /  {h}p {f} fps"))
}
pub fn spawn(
    ctx: egui::Context,
    dir: PathBuf,
    mut initial: Config,
    first_run: bool,
) -> (Sender<Cmd>, Receiver<Event>, thread::JoinHandle<()>) {
    let (tx, rx) = channel();
    let (send, events) = channel();
    let handle = thread::spawn(move || {
        let emit = |ev| {
            match &ev {
                Event::Started(..) => crate::tray::status(true),
                Event::Stopped(_) => crate::tray::status(false),
                _ => {}
            }
            let _ = send.send(ev);
            ctx.request_repaint();
        };

        let engine = loop {
            match Engine::init() {
                Ok(e) => break e,
                Err(e) => {
                    emit(Event::Error(format!("Encoder unavailable. {e} Retrying…")));
                    if matches!(
                        rx.recv_timeout(Duration::from_secs(30)),
                        Ok(Cmd::Exit) | Err(RecvTimeoutError::Disconnected)
                    ) {
                        return;
                    }
                }
            }
        };
        // A hidden window may not receive its first UI frame until restored.
        let devices = Devices::scan(&engine);
        if first_run {
            initial = crate::settings::first(&devices);
        }
        emit(Event::Devices(devices));
        let mut session: Option<Session> = None;
        let mut selector = Selector::default();
        let mut monitor = Monitor::new(false);
        let mut mode = None;
        let mut last_switch = None::<Instant>;
        let mut config = Config::default();
        let mut hk = Registered::default();
        let mut last_frame = (0, Instant::now());
        let mut retry_key = Instant::now();
        let mut pending: Option<(String, String, u32)> = None;
        let mut last = None;
        let mut quitting = false;
        let mut revision = 1;
        let mut manual = initial;
        crate::sound::set_levels(manual.options.levels);
        let mut follow = games::Follow::default();
        let mut next_scan = Instant::now();
        let mut change = Some((Instant::now(), manual.target(&follow)));
        let stage = dir.join(format!(".buffer-{}", std::process::id()));
        loop {
            let wait = if session.is_some() {
                80
            } else if let Some((at, _)) = &change {
                at.saturating_duration_since(Instant::now())
                    .as_millis()
                    .clamp(1, 3000) as u64
            } else {
                3000
            };
            let cmd = match rx.recv_timeout(Duration::from_millis(if manual.follows() {
                wait.min(600)
            } else {
                wait
            })) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Disconnected) => Some(Cmd::Exit),
                _ => None,
            };
            let mut save = None;
            let mut stop = false;
            match cmd {
                Some(Cmd::Refresh) => {
                    emit(Event::Devices(Devices::scan(&engine)));
                    if let Some((at, _)) = &mut change {
                        *at = Instant::now();
                    }
                }
                Some(Cmd::Apply(id, next)) => {
                    revision = id;
                    if next.options.encoder != manual.options.encoder {
                        selector.invalidate();
                    }
                    mode = None;
                    last_switch = None;
                    if next.id != manual.id
                        || !next.follows()
                        || next.options.extra_games != manual.options.extra_games
                    {
                        follow = games::Follow::default();
                        next_scan = Instant::now();
                    }
                    manual = next;
                    crate::sound::set_levels(manual.options.levels);
                    emit(Event::Focus(
                        revision,
                        follow.active.as_ref().map(|g| g.name.clone()),
                    ));
                    let next = manual.target(&follow);
                    let delay = if id == 1 || next.is_none() { 0 } else { 320 };
                    change = Some((Instant::now() + Duration::from_millis(delay), next));
                }
                Some(Cmd::Save) => save = Some(config.seconds),
                Some(Cmd::Live(keys, seconds, feedback, levels)) => {
                    manual.options.levels = levels;
                    crate::sound::set_levels(levels);
                    manual.keys = keys;
                    manual.seconds = seconds;
                    manual.options.feedback = feedback;
                    if let Some((_, Some(c))) = &mut change {
                        c.keys = keys;
                        c.seconds = seconds;
                    }
                    if let Some(s) = &session {
                        if config.keys != keys {
                            hk.release();
                            hk.register(&keys);
                            config.keys = keys;
                        }
                        config.seconds = seconds;
                        s.resize(config.capacity());
                        emit(Event::Bindings(revision, hk.active));
                        last = None;
                    }
                }
                Some(Cmd::Exit) => {
                    quitting = true;
                    change = None;
                }
                None => {}
            }
            if !quitting && manual.follows() && Instant::now() >= next_scan {
                next_scan = Instant::now() + Duration::from_millis(650);
                let alive = follow.active.as_ref().is_some_and(|g| g.alive());
                let front = games::foreground(&manual.options.extra_games);
                if follow.update(front, alive) {
                    mode = None;
                    last_switch = None;
                    let next = manual.target(&follow);
                    emit(Event::Focus(
                        revision,
                        follow.active.as_ref().map(|g| g.name.clone()),
                    ));
                    let matches = match (&follow.active, &session) {
                        (Some(g), Some(s)) => s.source == (g.handle, g.pid),
                        _ => false,
                    };
                    if change.is_some() || !matches {
                        change = Some((Instant::now(), next));
                    }
                }
            }
            // Finish the old file before replacing the output. Only the newest request is applied.
            if !quitting
                && pending.is_none()
                && change.as_ref().is_some_and(|(at, _)| Instant::now() >= *at)
            {
                let (_, next) = change.take().unwrap();
                hk.release();
                if session.is_some() {
                    drop(session.take());
                    idle();
                }
                if let Some(mut c) = next {
                    let kind = if c.screen {
                        "monitor_capture"
                    } else {
                        "window_capture"
                    };
                    let devices = Devices::scan(&engine);
                    let missing = if follow.active.is_some() {
                        !crate::settings::audio_ready(&c, &devices)
                    } else {
                        !crate::settings::ready(&mut c, &devices)
                    };
                    if missing {
                        emit(Event::Stopped(revision));
                        emit(Event::Error(
                            "Waiting for your source or audio device. Retrying automatically."
                                .into(),
                        ));
                        change = Some((Instant::now() + Duration::from_secs(3), Some(c)));
                        continue;
                    }

                    let selected = mode.take().unwrap_or_else(|| {
                        selector.select(&engine.0, c.q, c.fps, c.options.encoder)
                    });
                    let start = || -> anyhow::Result<Session> {
                        std::fs::create_dir_all(&stage)?;
                        anyhow::ensure!(
                            library::list(&stage).is_empty(),
                            "Recover the previous file in the buffer folder first."
                        );
                        let sources = if c.screen {
                            &devices.screens
                        } else {
                            &devices.windows
                        };
                        if !c.screen && follow.active.is_none() {
                            anyhow::ensure!(
                                sources.iter().filter(|x| x.1 == c.id).count() == 1,
                                "Multiple windows have this title. Choose a screen instead."
                            )
                        }
                        Session::start(
                            &engine,
                            kind,
                            &c.id,
                            &c.pc,
                            &c.mic,
                            c.q,
                            c.fps,
                            c.capacity(),
                            &stage.to_string_lossy(),
                            c.options.cursor,
                            follow.active.as_ref(),
                            selected,
                        )
                    };
                    match start() {
                        Ok(s) => {
                            monitor = Monitor::new(
                                selected == CaptureMode::Software && last_switch.is_none(),
                            );
                            session = Some(s);
                            config = c;
                            last_frame = (0, Instant::now());
                            retry_key = Instant::now() + Duration::from_secs(5);
                            emit(Event::Devices(devices));
                            last = None;
                            hk.register(&config.keys);
                            emit(Event::Started(revision, hk.active, selected));
                        }
                        Err(e) => {
                            idle();
                            emit(Event::Stopped(revision));
                            emit(Event::Error(format!("{e} Retrying automatically.")));
                            change = Some((Instant::now() + Duration::from_secs(5), Some(c)));
                        }
                    }
                } else {
                    emit(Event::Stopped(revision));
                    let _ = std::fs::remove_dir(&stage);
                }
            }
            if let Some(s) = session.as_ref() {
                if Instant::now() >= retry_key {
                    retry_key = Instant::now() + Duration::from_secs(5);
                    let old = hk.active;
                    hk.register(&config.keys);
                    if old != hk.active {
                        emit(Event::Bindings(revision, hk.active));
                    }
                }
                if !quitting {
                    let mut pressed = false;
                    while let Some(duration) = hk.poll() {
                        if pending.is_some() {
                            pressed = true;
                        } else if change.is_none() && save.is_none() {
                            save = Some(duration);
                        }
                    }
                    if pending.is_some() && (pressed || save.is_some()) {
                        save = None;
                        emit(Event::Busy);
                    }
                }
                let frames = s.frames();
                if frames != last_frame.0 {
                    last_frame = (frames, Instant::now());
                }
                let seconds = s.available();
                let state = (seconds, s.picture());
                if last != Some(state) {
                    emit(Event::Status(revision, seconds, state.1));
                    last = Some(state);
                }
                if !s.active()
                    || last_frame.1.elapsed().as_secs() > 8
                    || (!state.1 && s.since.elapsed().as_secs() > 8 && pending.is_none())
                {
                    if change.is_none() {
                        selector.invalidate();
                        let retry = s.retry_mode();
                        mode = if config.options.encoder == Preference::Cpu {
                            Some(CaptureMode::Software)
                        } else if retry == CaptureMode::Auto {
                            None
                        } else {
                            Some(retry)
                        };
                    }
                    stop = true;
                    emit(Event::Error(
                        "Capture interrupted. Reconnecting automatically…".into(),
                    ));
                }
                if let Some((ok, (name, detail, length))) =
                    s.saved().and_then(|ok| pending.take().map(|p| (ok, p)))
                {
                    let result = if ok {
                        library::finish(&dir, &stage, &name, &detail)
                    } else {
                        Err(anyhow::anyhow!(
                            "Could not export MP4. Check free disk space. Replay continues."
                        ))
                    };
                    match result {
                        Ok(n) => {
                            crate::notify::show(
                                length,
                                if config.screen {
                                    &config.label
                                } else {
                                    &config.id
                                },
                                config.screen,
                                manual.options.feedback,
                            );
                            emit(Event::Saved(n))
                        }
                        Err(e) => emit(Event::Error(e.to_string())),
                    }
                }
                if !stop
                    && !quitting
                    && save.is_none()
                    && change.is_none()
                    && pending.is_none()
                    && config.options.encoder == Preference::Automatic
                    && last_switch.is_none_or(|t| t.elapsed() >= Duration::from_secs(120))
                {
                    if let Some(next) =
                        monitor.tick(&engine.0, s.mode, config.q, config.fps, frames)
                    {
                        selector.invalidate();
                        mode = Some(next);
                        last_switch = Some(Instant::now());
                        change = Some((Instant::now(), Some(config.clone())));
                    }
                }
                if save.is_some() && change.is_none() && pending.is_none() && !stop && !quitting {
                    if seconds == 0 {
                        emit(Event::Error(
                            "Waiting for the first second of video.".into(),
                        ));
                    } else {
                        match s.save(save.unwrap()) {
                            Ok(length) => {
                                let (n, d) = identity(&config);

                                pending = Some((n, format!("{d}\nseconds={length}"), length));
                                emit(Event::Saving)
                            }
                            Err(e) => emit(Event::Error(e.to_string())),
                        }
                    }
                }
            }
            if (stop || quitting) && pending.is_none() {
                hk.release();
                drop(session.take());
                idle();
                let _ = std::fs::remove_dir(&stage);
                if change.is_none() {
                    emit(Event::Stopped(revision));
                    if !quitting {
                        change = Some((
                            Instant::now() + Duration::from_secs(2),
                            Some(config.clone()),
                        ));
                    }
                }
                if quitting {
                    break;
                }
            }
        }
        drop(engine);
    });
    (tx, events, handle)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encoder_preferences() {
        let c = crate::settings::first(&Devices::default());
        let mut old = serde_json::to_value(&c).unwrap();
        old["options"].as_object_mut().unwrap().remove("encoder");
        assert_eq!(
            serde_json::from_value::<Config>(old)
                .unwrap()
                .options
                .encoder,
            Preference::Automatic
        );
        for pref in [Preference::Cpu, Preference::Gpu] {
            let mut next = c.clone();
            next.options.encoder = pref;
            assert!(!next.same_capture(&c));
            assert_eq!(
                serde_json::from_slice::<Config>(&serde_json::to_vec(&next).unwrap()).unwrap(),
                next
            );
        }
    }
    #[test]
    fn screen_is_pinned_and_program_resumes() {
        let mut c = crate::settings::first(&Devices::default());
        c.id = "display".into();
        c.label = "Screen 1".into();
        let mut f = games::Follow::default();
        f.active = Some(games::Game {
            handle: 4,
            pid: 1,
            id: "[RobloxPlayerBeta.exe]: Roblox".into(),
            name: "Roblox".into(),
        });
        assert!(!c.follows());
        assert_eq!(c.target(&f).unwrap(), c);
        c.screen = false;
        c.id = "manual".into();
        c.label = "Manual".into();
        let selected = c.target(&f).unwrap();
        assert_eq!(identity(&selected).0, "Roblox");
        assert_eq!(c.target(&games::Follow::default()).unwrap().id, "manual");
        c.options.auto_game = false;
        assert_eq!(c.target(&f).unwrap().id, "manual");
    }
}
