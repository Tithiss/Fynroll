use crate::runtime;
use anyhow::{ensure, Result};
use std::{
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows::{
    core::GUID,
    Win32::{System::Com::CoTaskMemFree, UI::Shell::*},
};
struct Paths {
    data: PathBuf,
    clips: PathBuf,
}
static PATHS: OnceLock<Paths> = OnceLock::new();
fn known(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None)?;
        let path = PathBuf::from(std::ffi::OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(path)
    }
}
pub fn data(name: &str) -> PathBuf {
    PATHS
        .get()
        .map_or_else(|| PathBuf::from(name), |p| p.data.join(name))
}
pub fn clips() -> PathBuf {
    PATHS.get().map_or_else(
        || std::env::current_dir().unwrap().join("Clips"),
        |p| p.clips.clone(),
    )
}
fn copy_new(src: &Path, dest: &Path) -> Result<bool> {
    if !src.try_exists()? || !src.symlink_metadata()?.file_type().is_file() || dest.try_exists()? {
        return Ok(false);
    }
    let mut input = fs::File::open(src)?;
    let mut out = fs::File::create_new(dest)?;
    let ok = std::io::copy(&mut input, &mut out).and_then(|_| out.sync_all());
    drop(out);
    if let Err(err) = ok {
        let _ = fs::remove_file(dest);
        return Err(err.into());
    }
    Ok(true)
}
fn import(src: &Path, paths: &Paths) -> Result<()> {
    ensure!(src.join("Fynroll.exe").is_file(), "Not a Fynroll folder");
    for name in [
        "settings.json",
        "view.json",
        "favorites.json",
        "offline.flag",
    ] {
        copy_new(&src.join(name), &paths.data.join(name))?;
    }
    let folder = src.join("Clips");
    if folder.is_dir() {
        for item in fs::read_dir(folder)? {
            let entry = item?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("mp4") {
                continue;
            }
            let dest = paths.clips.join(entry.file_name());
            if dest.with_extension("txt").exists() {
                continue;
            }
            if copy_new(&path, &dest)? {
                copy_new(&path.with_extension("txt"), &dest.with_extension("txt"))?;
            }
        }
    }
    Ok(())
}
pub fn init() -> Result<bool> {
    let root = std::env::current_exe()?.parent().unwrap().to_owned();
    std::env::set_current_dir(&root)?;
    let mut args = std::env::args_os().skip(1);
    let arg = args.next();
    let prepare = arg.as_deref() == Some(std::ffi::OsStr::new("--prepare-installed"));
    let remove = arg.as_deref() == Some(std::ffi::OsStr::new("--remove-startup"));
    if !root.join("installed.flag").is_file() {
        return Ok(!prepare && !remove);
    }
    if remove {
        crate::startup::remove_owned();
        return Ok(false);
    }
    let paths = Paths {
        data: known(&FOLDERID_LocalAppData)?.join("Fynroll"),
        clips: known(&FOLDERID_Videos)?.join("Fynroll"),
    };
    fs::create_dir_all(&paths.data)?;
    fs::create_dir_all(&paths.clips)?;
    if prepare {
        // Only retire shortcuts after Setup has created replacements to this same app.
        for folder in [&FOLDERID_Programs, &FOLDERID_Desktop] {
            if let Ok(dir) = known(folder) {
                crate::startup::retire_old_link(&dir, &root.join("Fynroll.exe"));
            }
        }
        if let Some(source) = args.next() {
            let source = PathBuf::from(source);
            import(&source, &paths)?;
            let old = source.join(runtime::NAME);
            let target = root.join(runtime::NAME);
            if old.is_file() && !target.exists() && old.metadata()?.len() == 110590976 {
                let tmp = runtime::temp(&root)?;
                let copy = tmp.0.join(runtime::NAME);
                if copy_new(&old, &copy)? && runtime::digest(&fs::read(&copy)?)? == runtime::HASH {
                    fs::rename(copy, target)?;
                }
            }
        }
        if runtime::encoder().is_err() {
            std::process::exit(2)
        }
        return Ok(false);
    }
    let _ = PATHS.set(paths);
    Ok(true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_preserves_originals_and_skips_conflicts() -> Result<()> {
        let dir = runtime::temp(&std::env::temp_dir())?;
        let src = dir.0.join("old");
        let paths = Paths {
            data: dir.0.join("data"),
            clips: dir.0.join("videos"),
        };
        for p in [&paths.data, &paths.clips, &src.join("Clips")] {
            fs::create_dir_all(p)?;
        }
        for n in [
            "Fynroll.exe",
            "settings.json",
            "view.json",
            "Clips/sample.mp4",
            "Clips/sample.txt",
            "Clips/unrelated.txt",
            "Clips/existing.mp4",
        ] {
            fs::write(src.join(n), "original")?;
        }
        fs::write(paths.data.join("settings.json"), "keep")?;
        fs::write(paths.clips.join("existing.mp4"), "keep")?;
        for _ in 0..2 {
            import(&src, &paths)?;
        }
        assert_eq!(fs::read(paths.data.join("settings.json"))?, b"keep");
        assert_eq!(fs::read(paths.clips.join("existing.mp4"))?, b"keep");
        assert_eq!(fs::read(paths.clips.join("sample.mp4"))?, b"original");
        assert_eq!(fs::read(paths.clips.join("sample.txt"))?, b"original");
        assert!(
            src.join("Clips/sample.mp4").exists() && !paths.clips.join("unrelated.txt").exists()
        );
        Ok(())
    }
}
