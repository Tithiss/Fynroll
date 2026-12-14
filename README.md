<img src="docs/icon.png" width="72" alt="">

# Fynroll · Instant replay for Windows

Save the last 30–120 seconds of gameplay with **F8**. Choose a window or monitor, mix in your mic, and browse MP4 clips on your PC. Built in Rust for Windows 11 x64. No account or OBS Studio installation required.

**Preview software.** Check the capture status before playing. Missing devices, protected windows and unsupported drivers can interrupt recording. Performance varies by game and hardware.

[Install for Windows](https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Setup.exe) · [Portable ZIP](https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Windows.zip) · [Website](https://tithiss.github.io/Fynroll/) · [Release notes](https://github.com/Tithiss/Fynroll/releases/latest)

## Get started

1. Run **Fynroll-Setup.exe**. The English/French installer installs for your account under `%LOCALAPPDATA%\Programs\Fynroll`, adds a Start menu entry and offers a desktop shortcut. This preview is unsigned.
2. Setup prepares a verified [FFmpeg build](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) (~119 MB) unless a verified copy is available. If you already use the portable ZIP, disable its launch at sign-in, quit from the tray, and select **Copy clips and preferences** during setup. Choose your old folder. Existing names are skipped. The originals stay intact.
3. Launch Fynroll from Start. Capture starts immediately on your primary screen with PC audio and the mic off. Choose a different source or audio device in Settings. Changing capture options starts a fresh replay.
4. Press **F8**. A sound and notification confirm a save. Only elapsed footage is available while warming up. Open the library to play your clips.
5. Closing the window keeps recording. Choose **Quit** in the system tray to stop. Launch at sign-in is optional.

| Preset | Resolution | FPS | Target video rate |
|---|---|---|---|
| Light | 720p | 30 | 5 Mbps |
| Balanced | 1080p | 30 | 9 Mbps |
| Smooth | 1080p | 60 | 15 Mbps |
| Ultra | 1440p | 60 | 25 Mbps |

NVIDIA NVENC is preferred. When unavailable, x264 uses CPU time. Try Light if gameplay slows down.

Installed copies save clips in **Videos → Fynroll** and preferences in `%LOCALAPPDATA%\Fynroll`. To uninstall, quit from the tray and use Windows Settings → Apps → Installed apps. Clips and preferences are retained.

Portable use is still available. Extract **Fynroll-Windows.zip** into a writable folder and open Fynroll.exe. Portable updates keep this layout. To switch to installed mode, run Setup once.

## Updates

Fynroll checks the [latest stable GitHub release](https://github.com/Tithiss/Fynroll/releases/latest) in the background on launch. A green dot appears on Settings when a newer version is available. You can turn off startup checks or check manually. Choose **Download update**, then **Install and restart** when you are ready. The app verifies the GitHub SHA-256 digest and embedded version. Restart clears unsaved replay history. Clips and preferences stay in place.

Version 0.4.0 requires one manual upgrade. Use a fresh folder and copy your Clips folder. See [migration instructions](START-HERE.txt).

## Build

Install stable Rust for x86_64-pc-windows-msvc, Visual Studio C++ Build Tools and Windows SDK. Run `cargo build --locked --release --bins` or `./scripts/package.ps1` in PowerShell. The packaging script builds with the static MSVC runtime. It downloads a pinned, SHA-256-verified portable Inno Setup compiler into the build directory and produces both packages under dist. See [contributing](CONTRIBUTING.md) and [release guide](RELEASING.md).

## Rights and privacy

Record only what you have permission to capture and share. Check the game publisher’s terms, music rights and voice-chat consent. Screen capture may include messages or private information. See [privacy](PRIVACY.md), [security](SECURITY.md) and [credits](NOTICE.md).

Fynroll is distributed under [GPL-3.0-or-later](LICENSE), without warranty. Third-party components retain their licenses. This independent project is unaffiliated with NVIDIA, Microsoft or any game publisher.


