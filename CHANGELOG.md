# Changes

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

