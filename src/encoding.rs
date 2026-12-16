use crate::engine::{bitrate, command, CaptureMode, RESOLUTIONS};
use std::{
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use CaptureMode::*;

#[derive(Clone, Copy, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub enum Preference {
    #[default]
    Automatic,
    Gpu,
    Cpu,
}

impl CaptureMode {
    pub fn name(self) -> &'static str {
        match self {
            Auto | Graphics => "NVIDIA NVENC",
            Amd => "AMD AMF",
            Intel => "Intel Quick Sync",
            Software => "CPU (x264)",
        }
    }
    pub fn configure(self, cmd: &mut Command, quality: usize, fps: u32) {
        let settings: &[&str] = match self {
            Auto | Graphics => &[
                "h264_nvenc",
                "-preset",
                "p3",
                "-tune",
                "ll",
                "-rc",
                "cbr",
                "-zerolatency",
                "1",
            ],
            Amd => &[
                "h264_amf",
                "-usage",
                "lowlatency",
                "-quality",
                "speed",
                "-rc",
                "cbr",
            ],
            Intel => &[
                "h264_qsv",
                "-preset",
                "veryfast",
                "-async_depth",
                "2",
                "-look_ahead",
                "0",
            ],
            Software => &[
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-sc_threshold",
                "0",
            ],
        };
        let rate = format!("{}k", bitrate(quality, fps));
        cmd.arg("-c:v").args(settings).args([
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
        ]);
    }
}

fn candidates() -> Vec<CaptureMode> {
    use windows::Win32::Graphics::Dxgi::*;
    let mut ids = Vec::new();
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            for i in 0..32 {
                let Ok(adapter) = factory.EnumAdapters1(i) else {
                    break;
                };
                if let Ok(desc) = adapter.GetDesc1() {
                    ids.push(desc.VendorId);
                }
            }
        }
    }
    [(0x10de, Auto), (0x1002, Amd), (0x8086, Intel)]
        .into_iter()
        .filter_map(|(id, mode)| ids.contains(&id).then_some(mode))
        .collect()
}

// Bound startup cost even if a driver hangs. Probes use synthetic video only.
fn probe(path: &Path, mode: CaptureMode, q: usize, fps: u32) -> Option<f64> {
    let (w, h) = RESOLUTIONS[q];
    let format = if mode == Intel { "nv12" } else { "yuv420p" };
    let frames = fps.max(60);
    let mut cmd = command(path);
    cmd.args([
        "-f",
        "lavfi",
        "-i",
        &format!("testsrc2=s={w}x{h}:r={fps},format={format}"),
        "-frames:v",
        &frames.to_string(),
    ]);
    mode.configure(&mut cmd, q, fps);
    let start = Instant::now();
    let mut child = cmd
        .args(["-f", "null", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .ok()?;
    loop {
        match child.try_wait() {
            Ok(Some(exit)) => {
                return exit
                    .success()
                    .then(|| f64::from(frames) / start.elapsed().as_secs_f64())
            }
            Ok(None) if start.elapsed() < Duration::from_secs(2) => {
                thread::sleep(Duration::from_millis(12))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn choose(
    pref: Preference,
    fps: u32,
    hardware: &[(CaptureMode, f64)],
    cpu: Option<f64>,
) -> CaptureMode {
    if pref == Preference::Cpu {
        return Software;
    }
    let Some(&(best, rate)) = hardware.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return Software;
    };
    // Prefer a dedicated video engine when it meets the target. Faster-than-real-time
    // CPU throughput alone isn't a reason to take cores away from a game.
    if pref == Preference::Automatic
        && rate < fps as f64
        && cpu.is_some_and(|speed| speed > rate * 1.15)
    {
        Software
    } else {
        best
    }
}

#[derive(Default)]
pub struct Selector {
    cached: Option<(usize, u32, Preference, CaptureMode, Instant)>,
}
impl Selector {
    pub fn select(&mut self, path: &Path, q: usize, fps: u32, pref: Preference) -> CaptureMode {
        if pref == Preference::Cpu {
            return Software;
        }
        if let Some((quality, rate, choice, mode, at)) = self.cached {
            if (quality, rate, choice) == (q, fps, pref) && at.elapsed() < Duration::from_secs(300)
            {
                return mode;
            }
        }
        let mut hardware = Vec::new();
        for m in candidates() {
            if let Some(rate) = probe(path, m, q, fps) {
                hardware.push((m, rate));
                if rate >= fps as f64 {
                    break;
                }
            }
        }
        let cpu = if pref == Preference::Automatic
            && !hardware.is_empty()
            && hardware.iter().all(|(_, r)| *r < fps as f64)
        {
            probe(path, Software, q, fps)
        } else {
            None
        };
        let selected = choose(pref, fps, &hardware, cpu);
        self.cached = Some((q, fps, pref, selected, Instant::now()));
        selected
    }
    pub fn invalidate(&mut self) {
        self.cached = None;
    }
}

// Require three consecutive slow windows. A source change drops the pending check.
pub struct Monitor {
    start: Instant,
    frames: i32,
    slow: u8,
    next: Instant,
    retry_gpu: bool,
    checking: Option<std::sync::mpsc::Receiver<Option<CaptureMode>>>,
}
impl Monitor {
    pub fn new(retry_gpu: bool) -> Self {
        let now = Instant::now();
        Self {
            start: now,
            frames: 0,
            slow: 0,
            next: now + Duration::from_secs(if retry_gpu { 90 } else { 12 }),
            retry_gpu,
            checking: None,
        }
    }
    fn sample(&mut self, rate: f64, target: u32) {
        if rate < target as f64 * 0.78 {
            self.slow = self.slow.saturating_add(1)
        } else {
            self.slow = 0
        }
    }
    pub fn tick(
        &mut self,
        path: &Path,
        mode: CaptureMode,
        q: usize,
        fps: u32,
        frames: i32,
    ) -> Option<CaptureMode> {
        if let Some(rx) = &self.checking {
            match rx.try_recv() {
                Ok(next) => {
                    self.checking = None;
                    return next;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.checking = None,
                Err(_) => return None,
            }
        }
        let elapsed = self.start.elapsed();
        if elapsed < Duration::from_secs(4) {
            return None;
        }
        let rate = f64::from(frames - self.frames) / elapsed.as_secs_f64();
        self.frames = frames;
        self.start = Instant::now();
        self.sample(rate, fps);
        if self.start < self.next || (self.slow < 3 && !self.retry_gpu) {
            return None;
        }
        self.next = self.start + Duration::from_secs(120);
        self.slow = 0;
        let path = path.to_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        self.checking = Some(rx);
        thread::spawn(move || {
            let alternatives = if mode == Software {
                candidates()
            } else {
                vec![Software]
            };
            let better = alternatives
                .into_iter()
                .find(|&m| probe(&path, m, q, fps).is_some_and(|n| n >= fps as f64));
            let _ = tx.send(better);
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection() {
        use Preference::*;
        assert_eq!(choose(Automatic, 60, &[], Some(70.)), Software);
        assert_eq!(choose(Automatic, 60, &[(Auto, 68.)], Some(220.)), Auto);
        assert_eq!(
            choose(Automatic, 60, &[(Amd, 30.), (Intel, 64.)], Some(90.)),
            Intel
        );
        assert_eq!(choose(Automatic, 60, &[(Auto, 31.)], Some(75.)), Software);
        assert_eq!(choose(Gpu, 60, &[(Amd, 40.)], Some(90.)), Amd);
        assert_eq!(choose(Cpu, 60, &[(Auto, 150.)], None), Software);
    }
    #[test]
    fn temporary_slowdown() {
        let mut m = Monitor::new(false);
        for rate in [20., 25., 60., 20.] {
            m.sample(rate, 60)
        }
        assert_eq!(m.slow, 1);
        m.sample(30., 60);
        m.sample(42., 60);
        assert_eq!(m.slow, 3);
    }
    #[test]
    fn slow_path_checks_and_recovers() {
        let mut m = Monitor::new(false);
        m.next = Instant::now();
        m.slow = 2;
        m.start = Instant::now() - Duration::from_secs(4);
        assert!(m
            .tick(Path::new("missing-encoder.exe"), Auto, 1, 60, 30)
            .is_none());
        assert!(m.checking.is_some());
        let (tx, rx) = std::sync::mpsc::channel();
        m.checking = Some(rx);
        tx.send(Some(Software)).unwrap();
        assert_eq!(m.tick(Path::new(""), Auto, 1, 60, 31), Some(Software));
        assert!(m.checking.is_none());
        assert!(m.next > Instant::now());
    }
    #[test]
    #[ignore]
    fn check_hardware() {
        let path = std::env::var("FLICK_TEST_ENCODER").unwrap();
        let mut s = Selector::default();
        for m in candidates().into_iter().chain([Software]) {
            println!(
                "{} synthetic fps {:?}",
                m.name(),
                probe(Path::new(&path), m, 2, 60)
            );
        }
        println!(
            "Automatic chose {}",
            s.select(Path::new(&path), 2, 60, Preference::Automatic)
                .name()
        );
    }
}
