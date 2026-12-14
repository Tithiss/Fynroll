<img src="docs/icon.png" width="72" alt="">

# Fynroll · Instant replay for Windows

Save the last 30–120 seconds of gameplay with **F8**. Choose a window or monitor, mix in your mic, and browse MP4 clips on your PC. Built in Rust for Windows 11 x64. No account or OBS Studio installation required.

**Preview software.** Check the capture status before playing. Missing devices, protected windows and unsupported drivers can interrupt recording. Performance varies by game and hardware.

[Download for Windows](https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Windows.zip) · [Website](https://tithiss.github.io/Fynroll/) · [Release notes](https://github.com/Tithiss/Fynroll/releases/latest)

## Get started

1. Open **Releases** and download **Fynroll-Windows.zip**. Extract it into a private, writable folder outside cloud sync. GitHub’s automatic source archives contain code only.
2. Run **Setup.exe**. Approve the verified download of the [official OBS Studio 32.1.0 Windows x64 archive](https://github.com/obsproject/obs-studio/releases/tag/32.1.0) or supply that ZIP locally. See [offline setup](START-HERE.txt). The included programs are unsigned.
3. Launch **Fynroll.exe**. Capture starts immediately on your primary screen with PC audio and the mic off. Choose a different source or audio device in Settings. Changing capture options starts a fresh replay.
4. Press **F8**. A sound and notification confirm a save. Only elapsed footage is available while warming up. Open the library to play your clips.
5. Closing the window keeps recording. Choose **Quit** in the system tray to stop. Launch at sign-in is optional.

| Preset | Resolution | FPS | Target video rate |
|---|---|---|---|
| Light | 720p | 30 | 5 Mbps |
| Balanced | 1080p | 30 | 9 Mbps |
| Smooth | 1080p | 60 | 15 Mbps |
| Ultra | 1440p | 60 | 25 Mbps |

NVIDIA NVENC is preferred. When unavailable, x264 uses CPU time. Try Light if gameplay slows down.

## Updates

Choose **Watch → Custom → Releases** on GitHub for notifications. Builds made by this repository’s workflow include a GitHub releases button. **Check for updates** checks only the local executable. Follow [upgrade instructions](START-HERE.txt). No automatic downloads during gameplay.

## Build

Install stable Rust for x86_64-pc-windows-msvc, Visual Studio C++ Build Tools and Windows SDK. Run `cargo build --locked --release --bins` or `./scripts/package.ps1` in PowerShell. Copy target/release/fynroll.exe and setup.exe together into an empty folder and run Setup. See [contributing](CONTRIBUTING.md) and [release guide](RELEASING.md).

## Rights and privacy

Record only what you have permission to capture and share. Check the game publisher’s terms, music rights and voice-chat consent. Screen capture may include messages or private information. See [privacy](PRIVACY.md), [security](SECURITY.md) and [credits](NOTICE.md).

Fynroll is distributed under [GPL-3.0-or-later](LICENSE), without warranty. Third-party components retain their licenses. This independent project is unaffiliated with OBS Project, NVIDIA, Microsoft or any game publisher.
