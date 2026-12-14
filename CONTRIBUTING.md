# Contributing

Open a small issue first for large changes. Submit only material you can license under GPL-3.0-or-later. Preserve upstream notices and explain dependency changes. No personal recordings, accounts or machine-specific files.

On Windows run cargo fmt --check and cargo test --locked --release --bin fynroll. For the ignored replay_media test set FYNROLL_TEST_RUNTIME to a fresh absolute folder. This downloads FFmpeg unless the pinned ZIP is already there. Set FYNROLL_CPU=1 to test x264. For isolated window capture also set FYNROLL_WINDOW_TEST=1, TEST_PLAYER to ffplay.exe and TEST_MEDIA to a synthetic video with audio. The live_release test contacts the official repository and verifies its latest release. Avoid personal recordings.

For changes to packaging regenerate notices with scripts/notices.ps1. Explain tests and remaining limitations in the pull request.

