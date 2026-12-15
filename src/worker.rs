use crate::{
    engine::*,
    library,
    shortcuts::{self, Keys, Registered},
};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::mpsc::*,
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::PWSTR,
    Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*},
};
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
    }
}
pub enum Cmd {
    Bindings(Keys, u32),
    Refresh,
    Apply(u64, Option<Config>),
    Save,
    Exit,
}
pub enum Event {
    Devices(Devices),
    Started(u64, [bool; 4]),
    Status(u32, bool),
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
            || !label.contains(&format!("@ {},{}", info.rcMonitor.left, info.rcMonitor.top))
        {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = 1024;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        Some(
            String::from_utf16_lossy(&buf[..len as usize])
                .rsplit('\\')
                .next()?
                .to_owned(),
        )
    }
}
fn identity(c: &Config) -> (String, String) {
    let program = if c.screen {
        foreground(&c.label).unwrap_or_else(|| c.label.split("  ·").next().unwrap().into())
    } else {
        c.label
            .trim_start_matches('[')
            .split("]: ")
            .next()
            .unwrap()
            .to_string()
    };
    let stem = program.strip_suffix(".exe").unwrap_or(&program);
    let title = if !c.screen {
        c.label
            .split_once("]: ")
            .map(|x| x.1)
            .filter(|s| !s.is_empty())
            .unwrap_or(stem)
    } else {
        stem
    };
    let (_, h) = RESOLUTIONS[c.q];
    let f = c.fps;
    let src = if c.screen {
        format!("  /  {}", c.label.split("  ·").next().unwrap())
    } else {
        String::new()
    };
    (
        title.to_string(),
        format!("{program}{src}  /  {h}p {f} fps"),
    )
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
                Event::Started(_, _) => crate::tray::status(true),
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
        let mut config = Config::default();
        let mut hk = Registered::default();
        let mut last_frame = (0, Instant::now());
        let mut retry_key = Instant::now();
        let mut pending: Option<(Instant, String, String, u32)> = None;
        let mut last = None;
        let mut quitting = false;
        let mut revision = 1;
        let mut change = Some((Instant::now(), (!initial.id.is_empty()).then_some(initial)));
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
            let cmd = match rx.recv_timeout(Duration::from_millis(wait)) {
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
                    let delay = if id == 1 || next.is_none() { 0 } else { 320 };
                    change = Some((Instant::now() + Duration::from_millis(delay), next));
                }
                Some(Cmd::Save) => save = Some(config.seconds),
                Some(Cmd::Bindings(keys, seconds)) => {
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
                    if !crate::settings::ready(&mut c, &devices) {
                        emit(Event::Stopped(revision));
                        emit(Event::Error(
                            "Waiting for your source or audio device. Retrying automatically."
                                .into(),
                        ));
                        change = Some((Instant::now() + Duration::from_secs(3), Some(c)));
                        continue;
                    }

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
                        if !c.screen {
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
                        )
                    };
                    match start() {
                        Ok(s) => {
                            session = Some(s);
                            config = c;
                            last_frame = (0, Instant::now());
                            retry_key = Instant::now() + Duration::from_secs(5);
                            emit(Event::Devices(devices));
                            last = None;
                            hk.register(&config.keys);
                            emit(Event::Started(revision, hk.active));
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
                if save.is_none() && pending.is_none() && change.is_none() && !quitting {
                    save = hk.poll();
                }
                let frames = s.frames();
                if frames != last_frame.0 {
                    last_frame = (frames, Instant::now());
                }
                let seconds = s.available();
                let state = (seconds, s.picture());
                if last != Some(state) {
                    emit(Event::Status(seconds, state.1));
                    last = Some(state);
                }
                if !s.active()
                    || last_frame.1.elapsed().as_secs() > 8
                    || (!state.1 && s.since.elapsed().as_secs() > 8 && pending.is_none())
                {
                    stop = true;
                    emit(Event::Error(
                        "Capture interrupted. Reconnecting automatically…".into(),
                    ));
                }
                if pending.is_some() && s.saved() {
                    let (_, name, detail, length) = pending.take().unwrap();
                    match library::finish(&dir, &stage, &name, &detail) {
                        Ok(n) => {
                            crate::notify::show(length, &config.label, config.screen);
                            emit(Event::Saved(n))
                        }
                        Err(e) => emit(Event::Error(e.to_string())),
                    }
                }
                if pending
                    .as_ref()
                    .is_some_and(|p| p.0.elapsed().as_secs() > 20)
                {
                    pending = None;
                    stop = true;
                    emit(Event::Error(
                        "Save timed out. Check free disk space and the buffer folder.".into(),
                    ));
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

                                pending = Some((
                                    Instant::now(),
                                    n,
                                    format!("{d}\nseconds={length}"),
                                    length,
                                ));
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
