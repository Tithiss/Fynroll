# Changes

## 0.10.0 · 2026-12-16

- Choose **Automatic**, **GPU** or **CPU** in Settings → Capture → Video encoder. Flick shows the encoder actually in use and remembers your preference.
- Automatic checks hardware with synthetic video, prefers a GPU encoder that meets the FPS target, and tests alternatives after sustained slowdowns. GPU mode prefers hardware with a CPU safety fallback. CPU mode stays on x264.
- Failed MP4 exports no longer stop a healthy recording. Pressing a shortcut while a save is in progress now shows a busy message instead of queuing a delayed clip.
- Ignore outdated replay status after capture changes. Existing settings default to Automatic.

## 0.9.1 · 2026-12-16

- Screen mode now uses DXGI Desktop Duplication with NVENC on compatible NVIDIA displays at native height. A 3440×1440 display at 1440p records the full ultrawide frame. Resized captures and Program mode continue to use Windows Graphics Capture.
- A capture interruption no longer disables NVENC for the rest of the app session. Flick retries the graphics capture path when Desktop Duplication fails to start and rechecks hardware encoding on source changes.
- Added tests for display matching, recovery after interruptions and live frame timing.

## 0.9.0 · 2026-12-16

- Fynroll is now Flick. Look for **Flick by Tithiss** in the Windows installer and Start menu. The app, tray and clip popup now use the new name.
- Existing update links, executable filenames, preferences and recording folders stay the same. In-app upgrades keep existing shortcuts. Run Setup to refresh the Start menu name.
- The new README includes a replay timeline, a first-clip walkthrough and an example with four replay shortcuts.

## 0.8.1 · 2026-12-15

- Install and restart now launches the verified replacement before closing Fynroll. The new session waits for the old one to exit before opening the window and registering hotkeys.
- If Windows refuses to launch the new executable, the updater attempts to restore the previous version and shows an error.
- The build script cleans up temporary packaging files after a successful build.

**Upgrading from 0.8.0 or earlier?** The older updater still handles this first upgrade. If the window closes without returning, open Fynroll from the Start menu once. For an installed copy you can also quit from the tray and run the installer. The restart fix applies to subsequent updates.

## 0.8.0 · 2026-12-15

- **Settings → Capture → Program** can follow a recognized game while you play. Alt-Tab keeps the game selected. Close it to resume your manual source. Screen mode always stays on your display. Switching sources starts a fresh replay. Clips still save only on command.
- **Library → Filter by game** groups clips by friendly name, including older RobloxPlayerBeta clips under Roblox. Existing files keep their names.
- **Settings → Notifications** lets you preview three clip sounds, adjust the volume and choose a popup corner and duration. Use Audio for independent PC and microphone levels. Capture includes a cursor toggle.

## 0.7.0 · 2026-12-15

- Choose 720p, 1080p or 1440p independently of 24, 30, 60 or 120 FPS.
- Assign global shortcuts for 30, 60, 90 and 120 seconds. New profiles start with only F8 for 30 seconds. Upgrades keep the previous F8 duration and recording preset.
- Pick a separate duration for the Save button. All shortcuts share one rolling recording, and changing shortcuts keeps capture running.
- Added shortcut conflict feedback, animated resolution and FPS controls, smoother page and clip transitions, and a pulse when a save completes.

## 0.6.0 · 2026-12-14

- Added Fynroll-Setup.exe with English and French setup, per-user installation, Start menu integration and an optional desktop shortcut.
- Installed copies save recordings under Videos/Fynroll and preferences under Local AppData/Fynroll. Uninstall through Windows Settings without removing either.
- Setup can copy clips, labels, favorites and preferences from an existing portable folder, skip conflicts and reuse a verified FFmpeg executable.
- The portable ZIP and in-app GitHub updates remain available. Running Setup once switches from portable use to an installed copy.

## 0.5.0 · 2026-12-14

- Replaced libobs with Windows Graphics Capture through FFmpeg and Rust WASAPI audio. Removed Setup.exe, OBS downloads and the dependency on VCRUNTIME140.dll.
- Open Fynroll.exe directly. The first launch verifies and prepares a standalone FFmpeg encoder (~119 MB). An offline archive is supported.
- Added background GitHub release checks, a manual check and a Settings notification. Download a verified update and restart when convenient. Startup checks can be disabled.
- The updater verifies SHA-256 and the embedded version, keeps the previous executable and leaves recordings and preferences in place.
- Replay uses an in-memory H.264/AAC stream. Clips start at a keyframe and can be about half a second shorter than the selected duration.

**Upgrading from 0.4.0** requires a final manual download. Follow START-HERE.txt and reselect your sources.

## 0.4.0 · First public preview candidate

- Window or monitor capture with configurable audio, microphone and four quality presets.
- F8 replay saves, animated confirmation, local library and tray operation.
- Optional launch at sign-in, custom icon and CPU fallback when NVIDIA encoding is unavailable.
- Separate setup with verified archive extraction and offline support.

Known limits include unsigned builds, manual updates, variable driver compatibility and loss of unsaved replay history when switching sources.


