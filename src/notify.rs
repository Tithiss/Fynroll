use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u8, module: usize, flags: u32) -> i32;
}
#[cfg(test)]
static TEST_HWND: AtomicU64 = AtomicU64::new(0);
#[cfg(test)]
static PLAYED: AtomicU64 = AtomicU64::new(0);
#[derive(Copy, Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Feedback {
    pub enabled: bool,
    pub volume: u8,
    pub tone: usize,
    pub banner: bool,
    pub corner: usize,
    pub duration: usize,
}
impl Default for Feedback {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 70,
            tone: 0,
            banner: true,
            corner: 0,
            duration: 1,
        }
    }
}
impl Feedback {
    pub fn normalize(&mut self) {
        self.volume = self.volume.min(100);
        self.tone = self.tone.min(2);
        self.corner = self.corner.min(3);
        self.duration = self.duration.min(2);
    }
}
static SERIAL: AtomicU64 = AtomicU64::new(0);

fn chime(opts: Feedback) -> Vec<u8> {
    let rate = 44100u32;
    let n = rate * 37 / 100;
    let mut data = b"RIFF".to_vec();
    data.extend((36 + n * 2).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16u32.to_le_bytes());
    data.extend([1, 0, 1, 0]);
    data.extend(rate.to_le_bytes());
    data.extend((rate * 2).to_le_bytes());
    data.extend([2, 0, 16, 0]);
    data.extend(b"data");
    data.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let note = |start: f32, hz: f32| {
            let u = (t - start).max(0.0);
            (u * hz * std::f32::consts::TAU).sin() * (u * 220.).min(1.) * (-15. * u).exp()
        };
        let v = match opts.tone {
            1 => note(0., 523.25) + 0.4 * note(0.05, 784.),
            2 => note(0., 1174.66) * (-12. * t).exp(),
            _ => note(0., 659.25) + note(0.092, 987.77),
        } * (50. * (0.37 - t)).min(1.);
        data.extend(((v * 70. * opts.volume as f32) as i16).to_le_bytes());
    }
    data
}
fn monitor(label: &str, screen: bool) -> RECT {
    unsafe {
        let mut m = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        if screen {
            if let Some((x, y)) = label
                .rsplit_once("@ ")
                .and_then(|(_, s)| s.split_whitespace().next())
                .and_then(|s| s.split_once(','))
            {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
                }
            }
        } else if let Some((_, title)) = label.split_once("]: ") {
            if let Ok(hwnd) = FindWindowW(None, &HSTRING::from(title)) {
                m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            }
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(m, &mut info);
        info.rcWork
    }
}
fn play(opts: Feedback) {
    if !opts.enabled || opts.volume == 0 {
        return;
    }
    thread::spawn(move || {
        let sound = chime(opts);
        // Synchronous playback on a dedicated thread keeps each sample buffer alive.
        let _result = unsafe { PlaySoundW(sound.as_ptr(), 0, 6) };
        #[cfg(test)]
        PLAYED.store(_result as u64, Ordering::SeqCst);
    });
}
pub fn show(seconds: u32, label: &str, screen: bool, opts: Feedback) {
    play(opts);
    if !opts.banner {
        return;
    }
    let rect = monitor(label, screen);
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed) + 1;
    thread::spawn(move || unsafe {
        let _ = popup(seconds, rect, serial, opts);
    });
}
unsafe fn popup(seconds: u32, r: RECT, serial: u64, opts: Feedback) -> windows::core::Result<()> {
    let duration = [1600u128, 2800, 5000][opts.duration];
    let (width, height) = (300, 80);
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
        w!("STATIC"),
        None,
        WS_POPUP | WINDOW_STYLE(14),
        if opts.corner % 2 == 0 {
            r.right - width - 22
        } else {
            r.left + 22
        },
        if opts.corner < 2 {
            r.top + 22
        } else {
            r.bottom - height - 22
        },
        width,
        height,
        None,
        None,
        None,
        None,
    )?;
    let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, 26, 26);
    if SetWindowRgn(hwnd, region, false) == 0 {
        let _ = DeleteObject(region);
    }
    let screen = GetDC(HWND::default());
    let dc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, width, height);
    ReleaseDC(HWND::default(), screen);
    let old = SelectObject(dc, bitmap);
    let green = COLORREF(0x7af7ab);
    let fill = |rect: RECT, color: COLORREF| {
        let brush = CreateSolidBrush(color);
        FillRect(dc, &rect, brush);
        let _ = DeleteObject(brush);
    };
    fill(
        RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        },
        COLORREF(0x241b18),
    );
    fill(
        RECT {
            left: 0,
            top: 0,
            right: 5,
            bottom: height,
        },
        green,
    );
    SetBkMode(dc, TRANSPARENT);
    let line = |s: &str, x: i32, y: i32, size: i32, color: COLORREF| {
        let font = CreateFontW(-size, 0, 0, 0, 650, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
        let orig = SelectObject(dc, font);
        SetTextColor(dc, color);
        let mut area = RECT {
            left: x,
            top: y,
            right: width - 6,
            bottom: height,
        };
        DrawTextW(
            dc,
            &mut s.encode_utf16().collect::<Vec<_>>(),
            &mut area,
            DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, orig);
        let _ = DeleteObject(font);
    };

    SelectObject(dc, old);
    let redraw = |t: u128| {
        let prev = SelectObject(dc, bitmap);
        fill(
            RECT {
                left: 6,
                top: 0,
                right: width,
                bottom: height,
            },
            COLORREF(0x241b18),
        );
        let ease = |delay: u128| (1. - (t.saturating_sub(delay) as f32 / 240.).min(1.)).powi(3);
        line("✓", 22, 17 + (10. * ease(0)) as i32, 34, green);
        line(
            "FYNROLL   /   CLIP SAVED",
            70 + (20. * ease(0)) as i32,
            13,
            14,
            green,
        );
        if t >= 70 {
            let u = ease(70);
            let tint = |from: f32, to: f32| (from * u + to * (1. - u)) as u32;
            line(
                &if seconds == 0 {
                    "Preview notification".into()
                } else {
                    format!("Clipped {seconds} seconds")
                },
                69,
                34 + (12. * u) as i32,
                22,
                COLORREF(tint(24., 243.) | (tint(27., 245.) << 8) | (tint(36., 251.) << 16)),
            );
        }
        SelectObject(dc, prev);
        let _ = InvalidateRect(hwnd, None, false);
    };
    redraw(0);
    SendMessageW(hwnd, STM_SETIMAGE, WPARAM(0), LPARAM(bitmap.0 as isize));
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
    let mut animating = true;
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    #[cfg(test)]
    TEST_HWND.store(hwnd.0 as u64, Ordering::SeqCst);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(duration as u64)
        && serial == SERIAL.load(Ordering::Relaxed)
    {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
        let t = start.elapsed().as_millis();
        if animating {
            redraw(t);
            let _ = SetLayeredWindowAttributes(
                hwnd,
                COLORREF(0),
                ((t * 255 / 160).min(255)) as u8,
                LWA_ALPHA,
            );
            animating = t < 310;
        }
        if t > duration - 250 {
            let _ = SetLayeredWindowAttributes(
                hwnd,
                COLORREF(0),
                duration.saturating_sub(t) as u8,
                LWA_ALPHA,
            );
        }
        thread::sleep(Duration::from_millis(if !animating && t < duration - 300 {
            60
        } else {
            16
        }));
    }
    let _ = DeleteDC(dc);
    let used = SendMessageW(hwnd, STM_SETIMAGE, WPARAM(0), LPARAM(0));
    let _ = DestroyWindow(hwnd);
    if used.0 != 0 && used.0 != bitmap.0 as isize {
        let _ = DeleteObject(HBITMAP(used.0 as _));
    }
    let _ = DeleteObject(bitmap);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sound_data() {
        let sound = chime(Feedback::default());
        let silent = chime(Feedback {
            volume: 0,
            ..Default::default()
        });
        assert!(silent[44..].iter().all(|v| *v == 0));
        assert_ne!(
            sound,
            chime(Feedback {
                tone: 1,
                ..Default::default()
            })
        );
        assert_eq!(&sound[..4], b"RIFF");
        assert_eq!(sound.len(), 44 + 2 * 44100 * 37 / 100);
        assert!(sound[44..].iter().any(|b| *b != 0));
    }
    #[test]
    #[ignore]
    fn preview() {
        let hwnd = unsafe { GetForegroundWindow() };
        show(60, "", false, Feedback::default());
        thread::sleep(Duration::from_millis(500));
        assert_eq!(unsafe { GetForegroundWindow() }, hwnd);
        let win = HWND(TEST_HWND.load(Ordering::SeqCst) as _);
        assert!(unsafe { IsWindowVisible(win) }.as_bool());
        assert_eq!(PLAYED.load(Ordering::SeqCst), 1);
        let mut r = RECT::default();
        unsafe {
            GetWindowRect(win, &mut r).unwrap();
        }
        assert_eq!(r.right - r.left, 300);
        assert_eq!(r.top, monitor("", false).top + 22);
        thread::sleep(Duration::from_secs(3));
        assert!(!unsafe { IsWindow(win) }.as_bool());
    }
}
