# Contributing

Open a small issue first for large changes. Submit only material you can license under GPL-3.0-or-later. Preserve upstream notices and explain dependency changes. No personal recordings, accounts or machine-specific files.

On Windows run cargo fmt --check and cargo test --locked --release --bin setup. For main tests add a prepared runtime folder to PATH and run cargo test --locked --release --bin fynroll. To test replay use a synthetic MP4, set FYNROLL_TEST_MEDIA to its absolute path and FYNROLL_TEST_RUNTIME to an isolated prepared folder. Copy the compiled test executable beside obs.dll and run it with replay_media --ignored --nocapture. Verify both audio and video. Avoid recording real users in tests.

For changes to packaging regenerate notices with scripts/notices.ps1. Explain tests and remaining limitations in the pull request.
