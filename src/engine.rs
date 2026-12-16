use crate::{runtime, sound};
use anyhow::{ensure, Context, Result};
use std::{
    collections::VecDeque,
    io::{BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering, Ordering::Relaxed},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::PWSTR,
    Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*},
};
pub const RESOLUTIONS: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];
pub const RATES: [u32; 4] = [24, 30, 60, 120];
pub fn bitrate(q: usize, fps: u32) -> u32 {
    let row = RATES.iter().position(|&n| n == fps).unwrap();
    [[4, 5, 8, 14], [8, 9, 15, 26], [13, 15, 25, 42]][q][row] * 1000
}
// Use the exact DXGI output for the selected HMONITOR. Display numbers in
// Settings are not DXGI indices, especially on multi-adapter systems.
fn native_size(width: i32, height: i32, target: u32, rotation: i32) -> bool {
    rotation == 1 && height == target as i32 && (2..=4096).contains(&width) && width % 2 == 0
}
fn desktop_output(handle: usize, id: &str, target: u32) -> Option<(u32, u32)> {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        for a in 0..32 {
            let Ok(adapter) = factory.EnumAdapters1(a) else {
                break;
            };
            if adapter.GetDesc1().ok()?.VendorId != 0x10de {
                continue;
            }
            for o in 0..32 {
                let Ok(output) = adapter.EnumOutputs(o) else {
                    break;
                };
                let Ok(desc) = output.GetDesc() else { continue };
                let r = desc.DesktopCoordinates;
                if desc.AttachedToDesktop.as_bool()
                    && desc.Monitor.0 as usize == handle
                    && wide(&desc.DeviceName) == id
                    && native_size(r.right - r.left, r.bottom - r.top, target, desc.Rotation.0)
                {
                    return Some((a, o));
                }
            }
        }
        None
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum CaptureMode {
    #[default]
    Auto,
    Graphics,
    Amd,
    Intel,
    Software,
}
impl CaptureMode {
    pub fn after_failure(
        used_desktop: bool,
        gpu: bool,
        frames: i32,
        fps: u32,
        exited: bool,
    ) -> Self {
        if frames >= fps as i32 * 5 {
            return Self::Auto;
        }
        if used_desktop {
            return Self::Graphics;
        }
        if gpu && exited {
            Self::Software
        } else {
            Self::Auto
        }
    }
}
#[test]
fn native_capture_limits() {
    assert!(native_size(3440, 1440, 1440, 1));
    assert!(native_size(1920, 1080, 1080, 1));
    assert!(!native_size(3440, 1440, 1080, 1));
    assert!(!native_size(1920, 1080, 1080, 2));
    assert!(!native_size(5120, 1440, 1440, 1));
}
#[test]
fn transient_loss_does_not_disable_nvenc() {
    use CaptureMode::*;
    let retry = CaptureMode::after_failure;
    assert_eq!(retry(true, true, 0, 60, true), Graphics);
    assert_eq!(retry(false, true, 0, 60, false), Auto);
    assert_eq!(retry(false, true, 0, 60, true), Software);
    assert_eq!(retry(false, false, 0, 60, true), Auto);
    assert_eq!(retry(false, true, 900, 60, true), Auto);
}
struct Source {
    label: String,
    id: String,
    handle: usize,
    pid: u32,
}
fn wide(b: &[u16]) -> String {
    String::from_utf16_lossy(b.split(|x| *x == 0).next().unwrap())
}
unsafe extern "system" fn screen(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(m, &mut info.monitorInfo).as_bool() {
        let r = info.monitorInfo.rcMonitor;
        let label = format!(
            "{}x{} @ {},{} {}",
            r.right - r.left,
            r.bottom - r.top,
            r.left,
            r.top,
            if info.monitorInfo.dwFlags & 1 != 0 {
                "Primary"
            } else {
                ""
            }
        );
        (*(p.0 as *mut Vec<Source>)).push(Source {
            label,
            id: wide(&info.szDevice),
            handle: m.0 as usize,
            pid: 0,
        });
    }
    TRUE
}
pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 2048];
        let mut len = 2048;
        let ok =
            QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(proc);
        ok.ok()?;
        Some(wide(&buf))
    }
}
unsafe extern "system" fn window(h: HWND, p: LPARAM) -> BOOL {
    if !IsWindowVisible(h).as_bool()
        || GetWindowTextLengthW(h) == 0
        || GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as i32 != 0
    {
        return TRUE;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == std::process::id() {
        return TRUE;
    }
    let mut title = [0u16; 1024];
    if GetWindowTextW(h, &mut title) == 0 {
        return TRUE;
    }
    if let Some(path) = process_path(pid) {
        let file = path.rsplit('\\').next().unwrap();
        let title = wide(&title);
        let (name, _) = crate::games::describe(&path, &title);
        let label = if name.eq_ignore_ascii_case(&title) {
            name
        } else {
            format!("{name}  ·  {title}")
        };
        (*(p.0 as *mut Vec<Source>)).push(Source {
            id: format!("[{file}]: {title}"),
            label,
            handle: h.0 as usize,
            pid,
        });
    }
    TRUE
}
fn sources(monitor: bool) -> Vec<Source> {
    let mut out = Vec::new();
    let p = LPARAM(&mut out as *mut Vec<Source> as isize);
    unsafe {
        if monitor {
            let _ = EnumDisplayMonitors(HDC::default(), None, Some(screen), p);
        } else {
            let _ = EnumWindows(Some(window), p);
        }
    }
    out
}
pub(crate) fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .stderr(Stdio::null());
    cmd
}
pub struct Engine(pub(crate) PathBuf);
impl Engine {
    pub fn init() -> Result<Self> {
        let _ = wasapi::initialize_mta();
        Ok(Self(runtime::encoder()?))
    }
    pub fn choices(&self, kind: &str, _: &str) -> Vec<(String, String)> {
        match kind {
            "wasapi_input_capture" => sound::devices(true),
            "wasapi_output_capture" => sound::devices(false),
            _ => sources(kind == "monitor_capture")
                .into_iter()
                .map(|s| (s.label, s.id))
                .collect(),
        }
    }
}
pub fn idle() {}
#[derive(Default)]
struct Ring {
    parts: VecDeque<(i32, Arc<Vec<u8>>)>,
    tail: Vec<u8>,
    start: i32,
}
impl Ring {
    fn read(&mut self, packet: &[u8; 188], frame: i32, limit: i32) {
        let pid = u16::from_be_bytes([packet[1] & 31, packet[2]]);
        // The muxer emits PAT/PMT immediately before each closed GOP.
        if pid == 0 && !self.tail.is_empty() && frame > self.start {
            self.parts
                .push_back((self.start, Arc::new(std::mem::take(&mut self.tail))));
            self.start = frame;
            while self.parts.len() > 1 && self.parts[1].0 <= frame - limit {
                self.parts.pop_front();
            }
        }
        self.tail.extend_from_slice(packet);
    }
    fn oldest(&self) -> i32 {
        self.parts.front().map_or(self.start, |p| p.0)
    }
    fn snapshot(&self, min: i32) -> (i32, Vec<Arc<Vec<u8>>>) {
        let mut v: Vec<_> = self
            .parts
            .iter()
            .filter(|(at, _)| *at >= min)
            .map(|p| p.1.clone())
            .collect();
        v.push(Arc::new(self.tail.clone()));
        (
            self.parts
                .iter()
                .find(|p| p.0 >= min)
                .map_or(self.start, |p| p.0),
            v,
        )
    }
}
pub struct Session {
    pub source: (usize, u32),
    pub since: Instant,
    pub fps: u32,
    child: Mutex<Child>,
    count: Arc<AtomicI32>,
    ring: Arc<Mutex<Ring>>,
    limit: Arc<AtomicI32>,
    exe: PathBuf,
    dir: PathBuf,
    export: Arc<std::sync::atomic::AtomicU8>,
    pub mode: CaptureMode,
    failed: Arc<AtomicBool>,
    gpu: bool,
    desktop: bool,
}
impl Session {
    pub fn start(
        e: &Engine,
        kind: &str,
        id: &str,
        pc: &str,
        mic: &str,
        q: usize,
        fps: u32,
        seconds: u32,
        dir: &str,
        cursor: bool,
        game: Option<&crate::games::Game>,
        mode: CaptureMode,
    ) -> Result<Self> {
        let (w, h) = RESOLUTIONS[q];
        let monitor = kind == "monitor_capture";
        let (input, pid, handle) = if cfg!(test) && kind == "pattern" {
            (format!("testsrc2=size={w}x{h}:rate={fps},realtime"), 0, 0)
        } else {
            let source = if let Some(g) = game {
                ensure!(!monitor && g.alive(), "Game closed");
                Source {
                    handle: g.handle,
                    pid: g.pid,
                    id: g.id.clone(),
                    label: g.name.clone(),
                }
            } else {
                sources(monitor)
                    .into_iter()
                    .find(|s| s.id == id)
                    .context("Source unavailable")?
            };
            let cursor = u8::from(cursor);
            let key = if monitor { "hmonitor" } else { "hwnd" };
            (format!("gfxcapture={key}={}:capture_cursor={cursor}:width={w}:height={h}:resize_mode=scale_aspect:max_framerate={fps}:output_fmt=bgra",source.handle),source.pid,source.handle)
        };
        let gpu = mode != CaptureMode::Software;
        let desktop = if monitor && gpu && mode == CaptureMode::Auto {
            desktop_output(handle, id, h)
        } else {
            None
        };
        let mut cmd = command(&e.0);
        let filter = if let Some((adapter, output)) = desktop {
            cmd.args([
                "-init_hw_device",
                &format!("d3d11va=cap:{adapter}"),
                "-filter_hw_device",
                "cap",
            ]);
            format!(
                "ddagrab=output_idx={output}:draw_mouse={}:framerate={fps}:output_fmt=bgra",
                u8::from(cursor)
            )
        } else if mode == CaptureMode::Intel {
            if kind == "pattern" {
                format!("{input},format=nv12")
            } else {
                format!("{input},hwdownload,format=bgra,format=nv12")
            }
        } else if gpu || kind == "pattern" {
            input
        } else {
            format!("{input},hwdownload,format=bgra,format=yuv420p")
        };
        cmd.args([
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-probesize",
            "32",
            "-analyzeduration",
            "1",
            "-i",
            "pipe:0",
            "-filter_complex",
            &format!("{filter}[v]"),
            "-map",
            "[v]",
            "-map",
            "0:a",
            "-r",
            &fps.to_string(),
            "-fps_mode",
            "cfr",
        ]);
        mode.configure(&mut cmd, q, fps);
        cmd.args([
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-f",
            "mpegts",
            "-pat_period",
            "3600",
            "-muxdelay",
            "0",
            "-flush_packets",
            "1",
            "pipe:1",
        ]);
        #[cfg(test)]
        cmd.stderr(Stdio::inherit());
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let pipe = child.stdin.take().unwrap();
        let (tx, rx) = mpsc::sync_channel(1);
        let (pc, mic) = (pc.to_string(), mic.to_string());
        let failed = Arc::new(AtomicBool::new(false));
        let err = failed.clone();
        thread::spawn(move || {
            if let Err(e) = sound::feed(pipe, pc, mic, pid, tx.clone()) {
                let _ = tx.try_send(Err(e));
                err.store(true, Relaxed);
            }
        });
        let status = rx
            .recv_timeout(Duration::from_secs(8))
            .context("Audio startup timed out")
            .and_then(|r| r);
        if let Err(e) = status {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.context("Audio capture unavailable. Check your devices."));
        }
        let mut output = BufReader::with_capacity(65536, child.stdout.take().unwrap());
        let ring = Arc::new(Mutex::new(Ring::default()));
        let r = ring.clone();
        let count = Arc::new(AtomicI32::new(0));
        let n = count.clone();
        let limit = Arc::new(AtomicI32::new((seconds * fps) as i32));
        let size = limit.clone();
        thread::spawn(move || {
            let mut pkt = [0; 188];
            #[cfg(test)]
            let discard = std::env::var_os("FLICK_TIMING_ONLY").is_some();
            #[cfg(not(test))]
            let discard = false;
            let mut frames = 0;
            while output.read_exact(&mut pkt).is_ok() && pkt[0] == 0x47 {
                if !discard {
                    r.lock().unwrap().read(&pkt, frames, size.load(Relaxed));
                }
                if pkt[1] & 0x5f == 0x41 && pkt[2] == 0 {
                    frames += 1;
                    n.store(frames, Relaxed);
                }
            }
        });
        Ok(Self {
            desktop: desktop.is_some(),
            source: (handle, pid),
            child: Mutex::new(child),
            ring,
            count,
            limit,
            fps,
            since: Instant::now(),
            exe: e.0.clone(),
            dir: dir.into(),
            export: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            mode,
            failed,
            gpu,
        })
    }
    pub fn frames(&self) -> i32 {
        self.count.load(Relaxed)
    }
    pub fn picture(&self) -> bool {
        self.frames() > 0
    }
    pub fn retry_mode(&self) -> CaptureMode {
        let exited = self
            .child
            .lock()
            .unwrap()
            .try_wait()
            .ok()
            .flatten()
            .is_some();
        let next =
            CaptureMode::after_failure(self.desktop, self.gpu, self.frames(), self.fps, exited);
        if next == CaptureMode::Auto && matches!(self.mode, CaptureMode::Intel | CaptureMode::Amd) {
            self.mode
        } else {
            next
        }
    }
    pub fn active(&self) -> bool {
        self.child.lock().unwrap().try_wait().ok() == Some(None) && !self.failed.load(Relaxed)
    }
    pub fn resize(&self, seconds: u32) {
        self.limit.store((seconds * self.fps) as i32, Relaxed);
    }
    pub fn available(&self) -> u32 {
        let oldest = self.ring.lock().unwrap().oldest();
        (self.frames() - oldest).clamp(0, self.limit.load(Relaxed)) as u32 / self.fps
    }
    pub fn save(&self, seconds: u32) -> Result<u32> {
        let (bytes, length) = {
            let ring = self.ring.lock().unwrap();
            let now = self.frames();
            ensure!(now > ring.oldest(), "No video yet");
            let (start, bytes) = ring.snapshot(now - (seconds * self.fps) as i32);
            let length = (((now - start) as u32 + self.fps / 2) / self.fps).clamp(1, seconds);
            (bytes, length)
        };
        self.export_mp4(bytes)?;
        Ok(length)
    }
    fn export_mp4(&self, bytes: Vec<Arc<Vec<u8>>>) -> Result<()> {
        let out = self.dir.join("replay.mp4");
        ensure!(!out.try_exists()?, "An earlier clip still needs recovery.");
        let mut child = command(&self.exe)
            .args([
                "-n",
                "-f",
                "mpegts",
                "-i",
                "pipe:0",
                "-map",
                "0:v",
                "-map",
                "0:a",
                "-c",
                "copy",
                "-bsf:a",
                "aac_adtstoasc",
                "-movflags",
                "+faststart",
            ])
            .arg(&out)
            .stdin(Stdio::piped())
            .spawn()?;
        let export = self.export.clone();
        let mut pipe = child.stdin.take().unwrap();
        thread::spawn(move || {
            let writer = thread::spawn(move || bytes.iter().all(|b| pipe.write_all(b).is_ok()));
            let start = Instant::now();
            let success = loop {
                match child.try_wait() {
                    Ok(Some(exit)) => break exit.success(),
                    Ok(None) if start.elapsed() < Duration::from_secs(20) => {
                        thread::sleep(Duration::from_millis(25))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break false;
                    }
                }
            };
            let ok = writer.join().unwrap_or(false) && success;
            if !ok {
                let _ = std::fs::remove_file(out);
            }
            export.store(if ok { 1 } else { 2 }, Ordering::Release);
        });
        Ok(())
    }
    pub fn saved(&self) -> Option<bool> {
        match self.export.swap(0, Ordering::Acquire) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let child = self.child.get_mut().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[test]
#[ignore]
fn desktop_timing() -> Result<()> {
    ensure!(
        std::env::var_os("FLICK_TIMING_ONLY").is_some(),
        "Timing test requires explicit opt-in"
    );
    let id = std::env::var("FLICK_TEST_DISPLAY")?;
    let engine = Engine(PathBuf::from(
        std::env::var_os("FLICK_TEST_ENCODER").context("Missing encoder")?,
    ));
    let s = Session::start(
        &engine,
        "monitor_capture",
        &id,
        "",
        "",
        2,
        60,
        1,
        ".",
        true,
        None,
        CaptureMode::Auto,
    )?;
    ensure!(s.desktop, "Native monitor route unavailable");
    thread::sleep(Duration::from_secs(2));
    let mut before = s.frames();
    for _ in 0..3 {
        thread::sleep(Duration::from_secs(4));
        let now = s.frames();
        println!("Frames in four seconds: {}", now - before);
        ensure!(s.active() && now - before >= 224, "Capture slowed");
        before = now;
    }
    ensure!(s.ring.lock().unwrap().tail.is_empty(), "Unexpected buffer");
    Ok(())
}
#[test]
#[ignore]
fn replay_media() -> Result<()> {
    let dir = std::env::var("FYNROLL_TEST_RUNTIME")?;
    std::env::set_current_dir(&dir)?;
    let mode = if std::env::var_os("FYNROLL_CPU").is_some() {
        CaptureMode::Software
    } else {
        CaptureMode::Auto
    };
    let engine = Engine::init()?;
    let long = std::env::var_os("FYNROLL_LONG_TEST").is_some();
    let s = if std::env::var_os("FYNROLL_WINDOW_TEST").is_some() {
        let mut player = Command::new(std::env::var("TEST_PLAYER")?)
            .creation_flags(0x08000000)
            .args([
                "-nostats",
                "-loglevel",
                "error",
                "-window_title",
                "FynrollSynthetic123",
                "-x",
                "400",
                "-y",
                "240",
                "-volume",
                "1",
                "-autoexit",
                "-loop",
                "3",
            ])
            .arg(std::env::var("TEST_MEDIA")?)
            .spawn()?;
        let pid = player.id();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(8));
            let _ = player.kill();
            let _ = player.wait();
        });
        thread::sleep(Duration::from_secs(1));
        let win = sources(false)
            .into_iter()
            .find(|x| x.pid == pid && x.id.ends_with("]: FynrollSynthetic123"))
            .context("Missing test window")?;
        let game = crate::games::identify(HWND(win.handle as _), &["ffplay.exe".into()])
            .context("Test game not recognized")?;
        ensure!(
            game.pid == pid && game.id == win.id && game.alive(),
            "Wrong game window"
        );
        Session::start(
            &engine,
            "window_capture",
            &win.id,
            "app",
            "",
            0,
            30,
            3,
            &dir,
            false,
            Some(&game),
            mode,
        )?
    } else {
        Session::start(
            &engine,
            "pattern",
            "",
            "",
            "",
            0,
            if long { 60 } else { 30 },
            if long { 60 } else { 3 },
            &dir,
            true,
            None,
            mode,
        )?
    };
    thread::sleep(Duration::from_secs(if long { 63 } else { 5 }));
    println!(
        "{} frames {} parts {}",
        s.mode.name(),
        s.frames(),
        s.ring.lock().unwrap().parts.len()
    );
    ensure!(s.frames() > 90, "missing frames");
    if std::env::var_os("FLICK_TEST_BAD_EXPORT").is_some() {
        let before = s.frames();
        s.export_mp4(vec![Arc::new(vec![0; 1880])])?;
        let limit = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(ok) = s.saved() {
                ensure!(
                    !ok && !Path::new("replay.mp4").exists(),
                    "Invalid export kept"
                );
                break;
            }
            ensure!(Instant::now() < limit, "Failed export timed out");
            thread::sleep(Duration::from_millis(25));
        }
        thread::sleep(Duration::from_millis(250));
        ensure!(
            s.active() && s.frames() > before,
            "Bad export stopped capture"
        );
        println!("Failed export isolated. Retrying on same capture session.");
    }
    for &seconds in if long { &[30, 60][..] } else { &[3][..] } {
        let length = s.save(seconds)?;
        ensure!(length == seconds, "wrong duration {length}");
        for _ in 0..200 {
            if let Some(ok) = s.saved() {
                ensure!(ok, "Export failed");
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        ensure!(!s.failed.load(Relaxed), "save failed");
        std::fs::rename("replay.mp4", format!("replay-{seconds}.mp4"))?;
    }
    Ok(())
}

#[test]
fn shared_history_resize() {
    let mut ring = Ring::default();
    let packet = [0u8; 188];
    for frame in (0..=180).step_by(15) {
        ring.read(&packet, frame, 90);
    }
    assert_eq!(ring.oldest(), 90);
    let shared = ring.snapshot(90).1;
    for frame in (195..=240).step_by(15) {
        ring.read(&packet, frame, 180);
    }
    assert_eq!(ring.oldest(), 90);
    let (start, long) = ring.snapshot(60);
    assert_eq!(start, 90);
    assert!(Arc::ptr_eq(&shared[0], &long[0]));
    assert_eq!(ring.snapshot(150).0, 150);
    ring.read(&packet, 255, 90);
    assert_eq!(ring.oldest(), 165);
    assert_eq!(shared[0].len(), 188);
}
