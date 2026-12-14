use crate::{runtime, sound};
use anyhow::{ensure, Context, Result};
use std::{
    collections::VecDeque,
    io::{BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering::Relaxed},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::PWSTR,
    Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::*, UI::WindowsAndMessaging::*},
};
pub const MODES: [(&str, u32, u32, u32, u32); 4] = [
    ("Light", 1280, 720, 30, 5000),
    ("Balanced", 1920, 1080, 30, 9000),
    ("Smooth", 1920, 1080, 60, 15000),
    ("Ultra", 2560, 1440, 60, 25000),
];
static CPU: AtomicBool = AtomicBool::new(false);
pub fn encoder_name() -> &'static str {
    if CPU.load(Relaxed) {
        "CPU (x264)"
    } else {
        "NVENC"
    }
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
    let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return TRUE;
    };
    let mut buf = [0u16; 2048];
    let mut len = 2048;
    let ok =
        QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
    let _ = CloseHandle(proc);
    if ok.is_ok() {
        let path = wide(&buf);
        let name = path.rsplit('\\').next().unwrap();
        let label = format!("[{name}]: {}", wide(&title));
        (*(p.0 as *mut Vec<Source>)).push(Source {
            id: label.clone(),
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
fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .stderr(Stdio::null());
    cmd
}
pub struct Engine(PathBuf);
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
    fn snapshot(&self, min: i32) -> Vec<Arc<Vec<u8>>> {
        let mut v: Vec<_> = self
            .parts
            .iter()
            .filter(|(at, _)| *at >= min)
            .map(|p| p.1.clone())
            .collect();
        v.push(Arc::new(self.tail.clone()));
        v
    }
}
pub struct Session {
    pub since: Instant,
    pub fps: u32,
    child: Mutex<Child>,
    count: Arc<AtomicI32>,
    ring: Arc<Mutex<Ring>>,
    limit: i32,
    exe: PathBuf,
    dir: PathBuf,
    done: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    gpu: bool,
}
impl Session {
    pub fn start(
        e: &Engine,
        kind: &str,
        id: &str,
        pc: &str,
        mic: &str,
        q: usize,
        seconds: u32,
        dir: &str,
    ) -> Result<Self> {
        let (_, w, h, fps, rate) = MODES[q];
        let monitor = kind == "monitor_capture";
        let (input, pid) = if cfg!(test) && kind == "pattern" {
            (format!("testsrc2=size={w}x{h}:rate={fps},realtime"), 0)
        } else {
            let source = sources(monitor)
                .into_iter()
                .find(|s| s.id == id)
                .context("Source unavailable")?;
            let key = if monitor { "hmonitor" } else { "hwnd" };
            (format!("gfxcapture={key}={}:width={w}:height={h}:resize_mode=scale_aspect:max_framerate={fps}:output_fmt=bgra",source.handle),source.pid)
        };
        let gpu = !CPU.load(Relaxed);
        let mut cmd = command(&e.0);
        let filter = if kind == "pattern" {
            input
        } else if gpu {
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
        if gpu {
            cmd.args([
                "-c:v",
                "h264_nvenc",
                "-preset",
                "p3",
                "-tune",
                "ll",
                "-rc",
                "cbr",
                "-zerolatency",
                "1",
            ]);
        } else {
            cmd.args([
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-sc_threshold",
                "0",
            ]);
        }
        let rate = format!("{rate}k");
        cmd.args([
            "-b:v",
            &rate,
            "-maxrate",
            &rate,
            "-bufsize",
            &rate,
            "-g",
            &(fps / 2).to_string(),
            "-bf",
            "0",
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
        let limit = (seconds * fps) as i32;
        thread::spawn(move || {
            let mut pkt = [0; 188];
            let mut frames = 0;
            while output.read_exact(&mut pkt).is_ok() && pkt[0] == 0x47 {
                r.lock().unwrap().read(&pkt, frames, limit);
                if pkt[1] & 0x5f == 0x41 && pkt[2] == 0 {
                    frames += 1;
                    n.store(frames, Relaxed);
                }
            }
        });
        Ok(Self {
            child: Mutex::new(child),
            ring,
            count,
            limit,
            fps,
            since: Instant::now(),
            exe: e.0.clone(),
            dir: dir.into(),
            done: Arc::new(AtomicBool::new(false)),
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
    pub fn active(&self) -> bool {
        self.child.lock().unwrap().try_wait().ok() == Some(None) && !self.failed.load(Relaxed)
    }
    pub fn save(&self) -> Result<()> {
        ensure!(self.picture(), "No video yet");
        let bytes = self
            .ring
            .lock()
            .unwrap()
            .snapshot(self.frames() - self.limit);
        let out = self.dir.join("replay.mp4");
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
        let done = self.done.clone();
        let failed = self.failed.clone();
        thread::spawn(move || {
            let mut pipe = child.stdin.take().unwrap();
            let wrote = bytes.iter().all(|b| pipe.write_all(b).is_ok());
            drop(pipe);
            if !child.wait().is_ok_and(|s| s.success()) || !wrote {
                let _ = std::fs::remove_file(out);
                failed.store(true, Relaxed);
            }
            done.store(true, Relaxed);
        });
        Ok(())
    }
    pub fn saved(&self) -> bool {
        self.done.swap(false, Relaxed)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let child = self.child.get_mut().unwrap();
        if self.gpu
            && self.count.load(Relaxed) == 0
            && (child.try_wait().ok().flatten().is_some()
                || self.since.elapsed() > Duration::from_secs(7))
        {
            CPU.store(true, Relaxed);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[test]
#[ignore]
fn replay_media() -> Result<()> {
    let dir = std::env::var("FYNROLL_TEST_RUNTIME")?;
    std::env::set_current_dir(&dir)?;
    CPU.store(std::env::var_os("FYNROLL_CPU").is_some(), Relaxed);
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
            .find(|x| x.pid == pid && x.label.ends_with("]: FynrollSynthetic123"))
            .context("Missing test window")?;
        Session::start(&engine, "window_capture", &win.id, "app", "", 0, 3, &dir)?
    } else {
        Session::start(
            &engine,
            "pattern",
            "",
            "",
            "",
            0,
            if long { 30 } else { 3 },
            &dir,
        )?
    };
    thread::sleep(Duration::from_secs(if long { 33 } else { 5 }));
    println!(
        "{} frames {} parts {}",
        encoder_name(),
        s.frames(),
        s.ring.lock().unwrap().parts.len()
    );
    ensure!(s.frames() > 90, "missing frames");
    s.save()?;
    for _ in 0..100 {
        if s.saved() {
            ensure!(!s.failed.load(Relaxed), "save failed");
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    anyhow::bail!("timeout")
}
