use anyhow::{ensure, Context, Result};
use std::{
    fs,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const META: &str = concat!(
    "Fynroll/1 ",
    env!("CARGO_PKG_VERSION"),
    " ",
    env!("FYNROLL_BUILD"),
    "\0"
);
// Keep the local build identifier in a dedicated PE section so checks read only the headers.
#[used]
#[link_section = ".fynroll"]
static STAMP: [u8; META.len()] = {
    let mut data = [0; META.len()];
    let mut i = 0;
    while i < data.len() {
        data[i] = META.as_bytes()[i];
        i += 1;
    }
    data
};

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub build: u64,
}
fn semver(v: &str) -> Result<[u32; 3]> {
    ensure!(
        v.len() <= 32 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
        "Invalid version"
    );
    let mut parts = v.split('.');
    let mut number = || -> Result<u32> { Ok(parts.next().context("Incomplete version")?.parse()?) };
    let a = [number()?, number()?, number()?];
    ensure!(parts.next().is_none(), "Invalid version");
    Ok(a)
}
fn inspect(f: &mut File) -> Result<Release> {
    let mut dos = [0; 64];
    f.read_exact(&mut dos)?;
    ensure!(&dos[..2] == b"MZ", "Invalid executable");
    let offset = u32::from_le_bytes(dos[60..64].try_into()?) as u64;
    f.seek(SeekFrom::Start(offset))?;
    let mut head = [0; 24];
    f.read_exact(&mut head)?;
    ensure!(
        &head[..6] == b"PE\0\0\x64\x86",
        "Expected a Windows x64 build"
    );
    let count = u16::from_le_bytes([head[6], head[7]]);
    ensure!(count <= 96, "Invalid section count");
    f.seek(SeekFrom::Current(
        u16::from_le_bytes([head[20], head[21]]) as i64
    ))?;
    for _ in 0..count {
        let mut section = [0; 40];
        f.read_exact(&mut section)?;
        if &section[..8] != b".fynroll" {
            continue;
        }
        let pos = u32::from_le_bytes(section[20..24].try_into()?);
        let size = u32::from_le_bytes(section[16..20].try_into()?);
        ensure!(
            size >= 64 && pos as u64 + size as u64 <= f.metadata()?.len(),
            "Incomplete build"
        );
        f.seek(SeekFrom::Start(pos as u64))?;
        let mut data = [0; 64];
        f.read_exact(&mut data)?;
        let raw = std::str::from_utf8(data.split(|b| *b == 0).next().unwrap())?;
        let (v, b) = raw
            .strip_prefix("Fynroll/1 ")
            .and_then(|s| s.split_once(' '))
            .context("Unknown build")?;
        semver(v)?;
        return Ok(Release {
            version: v.into(),
            build: b.parse()?,
        });
    }
    anyhow::bail!("No Fynroll version information")
}

use crate::runtime;
use std::path::Path;
const API: &str = "https://api.github.com/repos/Tithiss/Fynroll/releases/latest";
pub const PAGE: &str = "https://github.com/Tithiss/Fynroll/releases/latest";
#[derive(Clone, Debug)]
pub struct Update {
    pub version: String,
    sha: String,
    size: u64,
}
#[derive(serde::Deserialize)]
struct Entry {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}
fn parse(bytes: &[u8], current: &str) -> Result<Option<Update>> {
    let entry: Entry = serde_json::from_slice(bytes)?;
    let version = entry.tag_name.strip_prefix('v').context("Unexpected tag")?;
    if entry.draft || entry.prerelease || semver(version)? <= semver(current)? {
        return Ok(None);
    }
    let a = entry
        .assets
        .into_iter()
        .find(|a| a.name == "Fynroll-Windows.zip")
        .context("Missing Windows package")?;
    let sha = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .context("Missing GitHub digest")?;
    ensure!(
        sha.len() == 64
            && sha.bytes().all(|b| b.is_ascii_hexdigit())
            && (1..=64_000_000).contains(&a.size),
        "Invalid release metadata"
    );
    Ok(Some(Update {
        version: version.to_owned(),
        sha: sha.into(),
        size: a.size,
    }))
}
pub fn check() -> Result<Option<Update>> {
    std::hint::black_box(&STAMP);
    let r = runtime::tool("curl.exe")?
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "-A",
            "Fynroll-Updater",
            API,
        ])
        .output()?;
    ensure!(r.status.success(), "GitHub unavailable. Retry later.");
    parse(&r.stdout, VERSION)
}
pub struct Ready {
    _stage: runtime::Temp,
    exe: PathBuf,
    hash: String,
    version: String,
}
fn verify(file: &Path, u: &Update) -> Result<()> {
    ensure!(
        fs::metadata(file)?.len() == u.size && runtime::digest(&fs::read(file)?)? == u.sha,
        "Update verification failed"
    );
    Ok(())
}
fn extract(stage: runtime::Temp, u: &Update) -> Result<Ready> {
    let zip = stage.0.join("release.zip");
    verify(&zip, u)?;
    let exe = stage.0.join("Fynroll.exe");
    ensure!(
        runtime::tool("tar.exe")?
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&stage.0)
            .arg("Fynroll.exe")
            .status()?
            .success(),
        "Could not unpack release"
    );
    ensure!(
        exe.symlink_metadata()?.file_type().is_file() && fs::metadata(&exe)?.len() < 128_000_000,
        "Invalid executable"
    );
    let stamp = inspect(&mut File::open(&exe)?)?;
    ensure!(stamp.version == u.version, "Version mismatch");
    let hash = runtime::digest(&fs::read(&exe)?)?;
    Ok(Ready {
        _stage: stage,
        exe,
        hash,
        version: u.version.clone(),
    })
}
pub fn fetch(u: Update) -> Result<Ready> {
    ensure!(semver(&u.version)? > semver(VERSION)?, "Not an upgrade");
    let stage = runtime::temp(&std::env::current_dir()?)?;
    let url = format!(
        "https://github.com/Tithiss/Fynroll/releases/download/v{}/Fynroll-Windows.zip",
        u.version
    );
    runtime::download(&url, &stage.0.join("release.zip"), u.size)?;
    extract(stage, &u)
}
fn swap(target: &Path, ready: &Ready) -> Result<()> {
    ensure!(
        target.symlink_metadata()?.file_type().is_file(),
        "Not a regular app file"
    );
    ensure!(
        runtime::digest(&fs::read(&ready.exe)?)? == ready.hash,
        "Update changed"
    );
    let backup = target.with_extension("exe.previous");
    if backup.exists() {
        ensure!(
            backup.symlink_metadata()?.file_type().is_file()
                && inspect(&mut File::open(&backup)?).is_ok(),
            "Move the existing backup first"
        );
    }
    fs::rename(target, &backup).context("Cannot back up Fynroll.exe")?;
    if let Err(err) = fs::rename(&ready.exe, target) {
        fs::rename(&backup, target).context("Restore Fynroll.exe.previous manually")?;
        return Err(err.into());
    }
    Ok(())
}
// Start the new image before closing the GUI. A failed launch leaves the old app usable.
fn handoff(target: &Path, ready: &Ready, mut launch: std::process::Command) -> Result<()> {
    swap(target, ready)?;
    launch
        .current_dir(target.parent().context("Missing application folder")?)
        .env("FYNROLL_RESTART_AFTER", std::process::id().to_string());
    if let Err(e) = launch.spawn() {
        fs::rename(target.with_extension("exe.previous"), target)
            .context("Could not restore the previous executable. Check Fynroll.exe.previous.")?;
        return Err(e)
            .context("Windows could not start the update. The previous version was restored.");
    }
    Ok(())
}
pub fn prepare(ready: &Ready) -> Result<()> {
    let target = std::env::current_exe()?;
    ensure!(
        semver(&ready.version)? > semver(VERSION)?,
        "Already updated"
    );
    handoff(&target, ready, std::process::Command::new(&target))
}

// Wait before checking the tray window or registering hotkeys. The old process
// may still be flushing a recording when the new executable starts.
pub fn wait_for_restart() -> Result<()> {
    use windows::Win32::{Foundation::*, System::Threading::*};
    let Ok(value) = std::env::var("FYNROLL_RESTART_AFTER") else {
        return Ok(());
    };
    std::env::remove_var("FYNROLL_RESTART_AFTER");
    let pid = value.parse::<u32>()?;
    ensure!(pid != std::process::id(), "Invalid restart request");
    unsafe {
        let handle = match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => h,
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let status = WaitForSingleObject(handle, 60000);
        let _ = CloseHandle(handle);
        ensure!(
            status == WAIT_OBJECT_0,
            "The previous Fynroll session hasn't closed. Quit it from the tray and reopen Fynroll."
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_new_stable() {
        let sample = |tag: &str, pre: bool, sha: &str| {
            serde_json::to_vec(&serde_json::json!({"tag_name":tag,"draft":false,"prerelease":pre,"assets":[{"name":"Fynroll-Windows.zip","size":12,"digest":sha}]})).unwrap()
        };
        let sha = format!("sha256:{}", "a".repeat(64));
        assert!(parse(&sample("v0.10.0", false, &sha), "0.5.0")
            .unwrap()
            .is_some());
        for (v, p) in [("v0.5.0", false), ("v0.4.0", false), ("v1.0.0", true)] {
            assert!(parse(&sample(v, p, &sha), "0.5.0").unwrap().is_none())
        }
        assert!(parse(&sample("v1.1.1", false, ""), VERSION).is_err());
        assert!(semver("2.0.0/path").is_err());
    }
    #[test]
    fn replacement() {
        let stage = runtime::temp(&std::env::temp_dir()).unwrap();
        let target = stage.0.join("Fynroll.exe");
        fs::write(&target, b"old").unwrap();
        let settings = stage.0.join("settings.json");
        fs::write(&settings, b"keep").unwrap();
        let new = stage.0.join("new.exe");
        fs::write(&new, b"new").unwrap();
        let mut ready = Ready {
            exe: new,
            hash: String::new(),
            version: VERSION.into(),
            _stage: stage,
        };
        assert!(swap(&target, &ready).is_err());
        ready.hash = runtime::digest(b"new").unwrap();
        swap(&target, &ready).unwrap();
        assert_eq!(fs::read(&settings).unwrap(), b"keep");
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(
            fs::read(target.with_extension("exe.previous")).unwrap(),
            b"old"
        );
    }
    #[test]
    fn failed_restart_restores_previous() -> Result<()> {
        let stage = runtime::temp(&std::env::temp_dir())?;
        let target = stage.0.join("old.exe");
        let exe = stage.0.join("new.exe");
        fs::write(&target, b"previous")?;
        fs::write(&exe, b"invalid")?;
        let ready = Ready {
            exe,
            hash: runtime::digest(b"invalid")?,
            version: VERSION.into(),
            _stage: stage,
        };
        assert!(handoff(&target, &ready, std::process::Command::new(&target)).is_err());
        assert_eq!(fs::read(target)?, b"previous");
        Ok(())
    }
    #[test]
    fn running_replacement() -> Result<()> {
        if std::env::var_os("FYNROLL_RESTART_AFTER").is_some()
            && std::env::var_os("FYNROLL_SWAP_TEST").is_some()
        {
            wait_for_restart()?;
            ensure!(Path::new("closing").exists(), "Restart raced the old app");
            fs::write("restarted", b"ok")?;
            return Ok(());
        }
        if std::env::var_os("FYNROLL_SWAP_TEST").is_none() {
            let dir = runtime::temp(&std::env::temp_dir())?;
            let copy = dir.0.join("Fynroll.exe");
            fs::copy(std::env::current_exe()?, &copy)?;
            let child = std::process::Command::new(copy)
                .args(["--exact", "updates::tests::running_replacement"])
                .env("FYNROLL_SWAP_TEST", "1")
                .output()?;
            ensure!(
                child.status.success(),
                "{}",
                String::from_utf8_lossy(&child.stdout)
            );
            ensure!(dir.0.join("Fynroll.exe.previous").exists(), "No backup");
            for _ in 0..200 {
                if dir.0.join("restarted").exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            ensure!(
                dir.0.join("restarted").exists(),
                "New process never resumed"
            );
        } else {
            let target = std::env::current_exe()?;
            ensure!(
                target.file_name().unwrap() == "Fynroll.exe"
                    && target
                        .parent()
                        .unwrap()
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(".fynroll-"),
                "Invalid test directory"
            );
            let stage = runtime::temp(target.parent().unwrap())?;
            let exe = stage.0.join("new.exe");
            fs::copy(&target, &exe)?;
            let ready = Ready {
                hash: runtime::digest(&fs::read(&exe)?)?,
                exe,
                version: VERSION.into(),
                _stage: stage,
            };
            let mut launch = std::process::Command::new(&target);
            launch
                .args(["--exact", "updates::tests::running_replacement"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            handoff(&target, &ready, launch)?;
            std::thread::sleep(std::time::Duration::from_millis(350));
            fs::write(target.with_file_name("closing"), b"ok")?;
        }
        Ok(())
    }
    #[test]
    #[ignore]
    fn live_release() -> Result<()> {
        let r = runtime::tool("curl.exe")?
            .args(["-q", "-fsS", API])
            .output()?;
        let u = parse(&r.stdout, "0.0.0")?.unwrap();
        let stage = runtime::temp(&std::env::temp_dir())?;
        let path = stage.0.join("release.zip");
        runtime::download(
            &format!(
                "https://github.com/Tithiss/Fynroll/releases/download/v{}/Fynroll-Windows.zip",
                u.version
            ),
            &path,
            u.size,
        )?;
        let ready = extract(stage, &u)?;
        println!("Verified GitHub package {}", ready.version);
        Ok(())
    }
}
