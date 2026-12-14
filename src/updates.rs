use anyhow::{ensure, Context, Result};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    sync::OnceLock,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD: &str = env!("FYNROLL_BUILD");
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
    let mut parts = v.split('.');
    let mut number = || -> Result<u32> { Ok(parts.next().context("Incomplete version")?.parse()?) };
    let a = [number()?, number()?, number()?];
    ensure!(parts.next().is_none(), "Invalid version");
    Ok(a)
}
impl Release {
    fn newer(&self) -> Result<bool> {
        let disk = semver(&self.version)?;
        let current = semver(VERSION)?;
        Ok(disk > current || (disk == current && self.build > BUILD.parse()?))
    }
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
static RESTART: OnceLock<(PathBuf, File)> = OnceLock::new();
fn candidate() -> Result<(PathBuf, File, Release)> {
    let path = std::env::current_dir()?.join("Fynroll.exe");
    ensure!(
        !path.symlink_metadata()?.file_type().is_symlink(),
        "Unexpected shortcut"
    );
    let mut f = OpenOptions::new().read(true).share_mode(1).open(&path)?;
    let r = inspect(&mut f)?;
    Ok((path, f, r))
}
pub fn check() -> Result<Option<Release>> {
    // Reference the section in the running image as well as reading it on disk.
    std::hint::black_box(&STAMP);
    let (_, _, r) = candidate()?;
    Ok(r.newer()?.then_some(r))
}
pub fn prepare(expected: &Release) -> Result<()> {
    let (path, file, actual) = candidate()?;
    ensure!(
        actual == *expected && actual.newer()?,
        "Build changed. Check again."
    );
    RESTART
        .set((path, file))
        .map_err(|_| anyhow::anyhow!("Already restarting"))
}
pub fn relaunch() {
    if let Some((path, _)) = RESTART.get() {
        if std::process::Command::new(path).spawn().is_err() {
            use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
            unsafe {
                MessageBoxW(
                    None,
                    w!("Fynroll could not restart. Open Fynroll.exe again."),
                    w!("Fynroll"),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_and_newer() {
        let mut f = File::open(std::env::current_exe().unwrap()).unwrap();
        std::hint::black_box(&STAMP);
        let mut r = inspect(&mut f).unwrap();
        assert_eq!(r.version, VERSION);
        assert!(!r.newer().unwrap());
        r.build += 1;
        assert!(r.newer().unwrap());
        r.version = "0.1.0".into();
        assert!(!r.newer().unwrap());
        r.version = "0.10.0".into();
        assert!(r.newer().unwrap());
    }
}
