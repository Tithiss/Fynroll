<p align="center"><img src="docs/icon.png" width="80" alt=""></p>

<h1 align="center">Flick</h1>

<p align="center"><strong>Press <kbd>F8</kbd> and the last 30 seconds are yours.</strong><br>
Instant replay for Windows 11 x64 · Built in Rust by Tithiss</p>

<p align="center">
  <a href="https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Setup.exe"><strong>Download Flick for Windows</strong></a>
  &nbsp; · &nbsp; <a href="https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Windows.zip">Portable ZIP</a>
  &nbsp; · &nbsp; <a href="https://github.com/Tithiss/Fynroll/releases/latest">Release notes</a>
  &nbsp; · &nbsp; <a href="https://tithiss.github.io/Fynroll/">Website</a>
</p>

![Replay timeline showing the last 30 seconds and the F8 save key](docs/replay.svg)

Flick keeps a rolling replay in memory while you play. When something happens, press your shortcut to save an MP4 on your PC. You can keep playing while Flick finishes the file.

**No account, subscription or OBS installation required.** Recording works offline after setup. Flick never uploads your clips.

> **Coming from Fynroll?** You're in the right place. Flick is the new name for this project. The download filenames, update address and storage folders still use `Fynroll` so existing installations keep working.

## Save your first clip

1. **Install** [Fynroll-Setup.exe](https://github.com/Tithiss/Fynroll/releases/latest/download/Fynroll-Setup.exe) and open **Flick by Tithiss** from Start. Setup prepares [FFmpeg](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) once, a download of about 119 MB. This preview is unsigned.
2. **Check the source.** Flick starts on your primary display with PC audio on and your microphone off. Open **Settings → Capture** to choose a game window or another display.
3. **Play for 30 seconds**, then press <kbd>F8</kbd>. A sound and a popup confirm the save. Pressing earlier saves the history available so far.
4. **Open Library** and click a thumbnail to watch. Installed copies save to **Videos → Fynroll**.

Closing the window keeps replay running in the system tray. To stop recording, right-click the tray icon and choose **Quit Flick**.

## Pick what goes into the replay

| If you want to… | Choose |
| --- | --- |
| Keep everything on one monitor | **Capture → Screen** and select the display. Launching a game leaves that choice alone. |
| Follow the game you're playing | **Capture → Program → Follow foreground games**. Flick stays with the game through Alt-Tab and returns to your selected window when the game closes. |
| Keep one window selected | **Program** with game following off. If a game goes unrecognized, you can also mark it with **Also recognize** while following is on. |
| Leave calls and music out | **Audio → Selected program only** in Program mode. Adjust PC and mic levels independently. |
| Find a clip from last night | **Library → Filter by game**, then search or check your favorites. Older RobloxPlayerBeta clips appear under Roblox. |
| Change the save confirmation | **Notifications** lets you preview three sounds, set the volume and choose the popup corner and duration. |

Switching sources starts a fresh replay. Save anything you want to keep before switching.

## One shortcut for a quick play, another for a whole round

Open **Settings → Shortcuts**. Assign <kbd>F9</kbd> to **60 seconds** and leave <kbd>F8</kbd> on **30 seconds**. Both keys use the same recording.

| Replay | Default | Example setup |
| --- | --- | --- |
| 30 seconds | <kbd>F8</kbd> | <kbd>F8</kbd> |
| 60 seconds | Unassigned | <kbd>F9</kbd> |
| 90 seconds | Unassigned | <kbd>Ctrl</kbd> + <kbd>F8</kbd> |
| 120 seconds | Unassigned | <kbd>Ctrl</kbd> + <kbd>F9</kbd> |

Click a duration to set the **Save clip** button. New longer replays need time to fill. If a shortcut is busy, try another function key or a letter with Ctrl or Alt.

## Quality and performance

Choose **720p, 1080p or 1440p** independently of **24, 30, 60 or 120 FPS**. If the game slows down, try 720p at 30 FPS first. Actual frame rates depend on the source, hardware and GPU load.

Under **Settings → Capture → Video encoder**, you can see which encoder is active and choose how Flick starts each replay.

| Mode | Behavior |
| --- | --- |
| **Automatic** (default) | Tests available hardware with a local synthetic video. Prefers a GPU that can sustain your target FPS to leave CPU time for the game. If the hardware falls short, it checks x264 and favors it when materially faster. |
| **GPU** | Prefers a working NVIDIA NVENC, AMD AMF or Intel Quick Sync encoder. Falls back to CPU if hardware encoding is unavailable. |
| **CPU** | Keeps encoding on x264. Screen capture itself still uses Windows graphics APIs. |

Automatic checks encoded output over three consecutive four-second intervals. If throughput stays below 78% of your target, Flick tests an alternative before switching. It can also retry hardware after a fallback. It waits for active exports and uses a two-minute cooldown after a switch. **An encoder change starts a fresh replay.** Output frame counts include repeated frames and cannot measure the game's own FPS. Synthetic tests use no screen or audio input.

On compatible NVIDIA displays, Screen mode uses Desktop Duplication when the selected height matches the monitor. This keeps the native width up to 4096 pixels, including 3440×1440 ultrawide at 1440p. Program mode and scaled captures use Windows Graphics Capture.

<details>
<summary>Target video bitrates in Mbps</summary>

| Resolution | 24 FPS | 30 FPS | 60 FPS | 120 FPS |
| --- | ---: | ---: | ---: | ---: |
| 720p | 4 | 5 | 8 | 14 |
| 1080p | 8 | 9 | 15 | 26 |
| 1440p | 13 | 15 | 25 | 42 |

</details>

## Installation and updates

**Installed** · Settings live in `%LOCALAPPDATA%\Fynroll`. Uninstalling through Windows keeps your clips and preferences.

**Portable** · Extract the entire ZIP into a writable folder and run `Fynroll.exe`. Clips and settings stay beside it. To switch to the installer, disable portable startup, quit from the tray and choose **Copy clips and preferences** during setup. See [offline setup and older versions](START-HERE.txt).

**Updates** · Open **Settings → Updates → Check for updates**, then choose **Download update → Install and restart**. Flick verifies the package digest and version. Startup checks are optional. Save your replay before restarting. In-app upgrades can leave the old Start menu shortcut labeled Fynroll. Run the new installer to refresh it.

## Help and development

Protected windows, missing devices or drivers can interrupt capture. Check the replay status before playing. [Report an issue](https://github.com/Tithiss/Fynroll/issues/new) with your Windows version, GPU, source mode and steps to reproduce it. Keep private recordings and personal paths out of public reports.

<details>
<summary>Build from source</summary>

Install stable Rust for `x86_64-pc-windows-msvc`, Visual Studio C++ Build Tools and the Windows SDK. From PowerShell, run `cargo build --locked --release --bins`. To test and package both downloads, run `./scripts/package.ps1`. The script uses the static MSVC runtime and verifies a pinned Inno Setup compiler. Packages appear under `dist`.

[Contributing](CONTRIBUTING.md) · [Release guide](RELEASING.md) · [Changelog](CHANGELOG.md)

</details>

Record and share only with permission. Screen capture can include messages, notifications and voice chat. Review the file before sharing.

Flick by Tithiss is an independent project, unaffiliated with [ZeeEmn/FLICK](https://github.com/ZeeEmn/FLICK), hardware vendors or game publishers. Distributed without warranty under [GPL-3.0-or-later](LICENSE).

[Privacy](PRIVACY.md) · [Security](SECURITY.md) · [Third-party credits](NOTICE.md)
