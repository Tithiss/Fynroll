# What stays on your PC

Fynroll starts a rolling replay when opened, including optional background launch. First launch selects your main display and default playback device. The microphone defaults to off. A selected microphone stays selected across launches. Closing the window leaves capture running. Quit from the tray to stop.

The app enumerates monitors, window titles, processes and audio devices. It can use the foreground program to name a screen clip. Program mode defaults to following recognized foreground games, including while minimized to the tray. Detection checks local process paths, product information and game files. Custom game executable names are stored in preferences. When following is enabled, capture can switch to a different window and its app audio. Disable Follow foreground games in Capture to keep a fixed program. Screen mode never changes displays for a game. Desktop audio may include calls, notifications and music. Check the actual recording before sharing.

The installer places the application in the current user's local Programs folder. It can copy clips and preferences from a portable folder you select. Original files stay in place. Installed copies store clips under Videos/Fynroll and settings in %LOCALAPPDATA%/Fynroll. Windows uninstall keeps those files. Portable copies store them beside the application. Check whether Windows redirects Videos to a synced location.

Replay history is held in memory. Saving uses temporary files under Clips. Local files include MP4 video, text labels, device identifiers, window selections, preferences, library state and cache. Interrupted saves may leave temporary files. Optional sign-in launch creates a Windows Startup shortcut. Files are not encrypted by Fynroll. Keep the folder private. Backup and sync tools may copy it elsewhere.

There is no app account, analytics service or built-in clip upload. During setup or first launch Fynroll downloads a pinned FFmpeg ZIP from GitHub unless the ZIP or verified encoder is already present. Fynroll checks GitHub for stable releases on startup by default. You can disable this under Settings or create offline.flag in the preferences folder (beside the executable for portable use) before launch. Manual checks and downloads contact GitHub. Only the executable is replaced during an update. A previous executable is kept as a backup. Opening a release link or visiting the website contacts GitHub and its delivery providers, which can receive connection details such as IP addresses. See [GitHub privacy](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

Disable sign-in launch and quit before removing local data. Back up recordings you want to keep. Avoid posting private recordings, paths, logs or settings in public issues.


