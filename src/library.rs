use anyhow::{ensure, Context, Result};
use eframe::egui;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use windows::{
    core::HSTRING,
    Win32::{Foundation::*, Graphics::Gdi::*, System::Com::*, UI::Shell::*},
};
pub struct Clip {
    pub path: PathBuf,
    pub title: String,
    pub game: String,
    pub seconds: u32,
    pub bytes: u64,
    pub detail: String,
    pub time: SystemTime,
    pub thumb: Option<egui::TextureHandle>,
    pub requested: bool,
}
pub fn list(dir: &Path) -> Vec<Clip> {
    let mut clips = vec![];
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = f.path();
        if path.extension().and_then(|v| v.to_str()) != Some("mp4") {
            continue;
        }
        let mut title = path.file_stem().unwrap().to_string_lossy().to_string();
        let time = f
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let detail =
            fs::read_to_string(path.with_extension("txt")).unwrap_or_else(|_| "Local clip".into());
        let seconds = detail
            .lines()
            .nth(1)
            .and_then(|s| s.strip_prefix("seconds="))
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);
        let first = detail.lines().next().unwrap_or("Local clip");
        let (raw, tail) = first.split_once("  /").unwrap_or((first, ""));
        let game = crate::games::friendly(raw);
        if game != raw {
            let base = if raw.to_ascii_lowercase().ends_with(".exe") {
                &raw[..raw.len() - 4]
            } else {
                raw
            };
            if let Some(prefix) = title.get(..base.len()) {
                if prefix.eq_ignore_ascii_case(base) {
                    let rest = &title[base.len()..];
                    if rest.is_empty()
                        || rest
                            .strip_prefix(' ')
                            .is_some_and(|s| s.parse::<u32>().is_ok())
                    {
                        title = format!("{game}{rest}");
                    }
                }
            }
        }
        let detail = if tail.is_empty() {
            game.clone()
        } else {
            format!("{game}  /{tail}")
        };
        clips.push(Clip {
            bytes: f.metadata().map(|m| m.len()).unwrap_or_default(),
            seconds,
            path,
            title,
            game,
            detail,
            time,
            thumb: None,
            requested: false,
        });
    }
    clips.sort_by_key(|c| std::cmp::Reverse(c.time));
    clips
}
pub fn clean(s: &str) -> String {
    let n: String = s
        .chars()
        .take(64)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let n = n.trim_matches([' ', '.']);
    if n.is_empty() {
        "Clip".into()
    } else if matches!(
        n.to_ascii_uppercase().split('.').next().unwrap(),
        "CON" | "PRN" | "AUX" | "NUL"
    ) || ["com", "lpt"]
        .iter()
        .any(|a| n.to_lowercase().starts_with(a) && n.len() == 4)
    {
        format!("_{n}")
    } else {
        n.to_owned()
    }
}
pub fn finish(dir: &Path, stage: &Path, name: &str, detail: &str) -> Result<String> {
    let file = list(stage)
        .into_iter()
        .next()
        .context("No finished recording found")?
        .path;
    ensure!(file.metadata()?.len() > 1024, "Empty recording");
    let base = clean(name);
    // Reserve display names of older clips without reading sidecars on every save.
    let mut legacy = std::collections::HashSet::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_none_or(|ext| !ext.eq_ignore_ascii_case("mp4"))
        {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let (raw, suffix) = stem
            .rsplit_once(' ')
            .filter(|(_, n)| n.parse::<u32>().is_ok())
            .map_or((stem, ""), |(prefix, _)| (prefix, &stem[prefix.len()..]));
        if let Some(game) = crate::games::known(raw) {
            if game.eq_ignore_ascii_case(&base) {
                legacy.insert(format!("{base}{suffix}"));
            }
        }
    }
    for i in 1..100000 {
        let n = if i == 1 {
            base.clone()
        } else {
            format!("{base} {i}")
        };
        let target = dir.join(format!("{n}.mp4"));
        if legacy.contains(&n) || target.exists() || target.with_extension("txt").exists() {
            continue;
        }
        fs::rename(&file, &target)?;
        fs::write(target.with_extension("txt"), detail)?;
        return Ok(n);
    }
    anyhow::bail!("Clip name limit reached")
}
pub fn thumbnail(path: &Path) -> Result<egui::ColorImage> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        struct Com;
        impl Drop for Com {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        let _guard = Com;
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let b = factory.GetImage(SIZE { cx: 400, cy: 225 }, SIIGBF_THUMBNAILONLY)?;
        struct Bitmap(HBITMAP);
        impl Drop for Bitmap {
            fn drop(&mut self) {
                unsafe {
                    let _ = DeleteObject(self.0);
                }
            }
        }
        let _b = Bitmap(b);
        let mut bm = BITMAP::default();
        ensure!(
            GetObjectW(
                b,
                std::mem::size_of::<BITMAP>() as _,
                Some((&mut bm as *mut BITMAP).cast())
            ) != 0
        );
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        ensure!(w > 0 && h > 0 && w <= 2048 && h <= 2048);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(HWND::default());
        let rows = GetDIBits(
            dc,
            b,
            0,
            h as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(HWND::default(), dc);
        ensure!(rows == h);
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok(egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            &pixels,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_names() {
        assert_eq!(clean("..A:B*.."), "A B");
        assert_eq!(clean("CON"), "_CON");
        assert_eq!(clean("..."), "Clip");
    }
    #[test]
    fn old_games() {
        let tmp = crate::runtime::temp(&std::env::temp_dir()).unwrap();
        std::fs::write(tmp.0.join("RobloxPlayerBeta 2.mp4"), []).unwrap();
        std::fs::write(
            tmp.0.join("RobloxPlayerBeta 2.txt"),
            "RobloxPlayerBeta.exe  /  1080p 60 fps\nseconds=60",
        )
        .unwrap();
        let v = list(&tmp.0);
        assert_eq!(v[0].title, "Roblox 2");
        assert_eq!(v[0].game, "Roblox");
        assert_eq!(v[0].seconds, 60);
        assert!(v[0].path.ends_with("RobloxPlayerBeta 2.mp4"));
        fs::write(tmp.0.join("RobloxPlayerBeta.mp4"), []).unwrap();
        let stage = tmp.0.join("stage");
        fs::create_dir(&stage).unwrap();
        fs::write(stage.join("test.mp4"), [0; 2048]).unwrap();
        assert_eq!(
            finish(&tmp.0, &stage, "Roblox", "Roblox").unwrap(),
            "Roblox 3"
        );
    }
    #[test]
    fn numbering() {
        let d = std::env::temp_dir().join(format!("fynroll-test-{}", std::process::id()));
        let s = d.join("stage");
        fs::create_dir_all(&s).unwrap();
        for name in ["Game", "Game 2", "Game 3"] {
            fs::write(s.join("t.mp4"), [0; 2048]).unwrap();
            assert_eq!(finish(&d, &s, "Game", "Game.exe").unwrap(), name)
        }
        assert_eq!(list(&d).len(), 3);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn synthetic_thumbnail() {
        if let Ok(p) = std::env::var("FYNROLL_TEST_VIDEO") {
            let img = thumbnail(Path::new(&p)).unwrap();
            assert!(img.pixels.iter().any(|p| p.r() > 100));
        }
    }
}
