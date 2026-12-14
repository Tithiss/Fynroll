# Publishing Fynroll

## Repository

- Suggested slug **fynroll**. Title **Fynroll · Instant replay for Windows**.
- About text **Press F8 to save the last 30–120 seconds. Local Windows replay recorder built in Rust with window capture, microphone mixing and NVIDIA NVENC.**
- Topics **windows**, **rust**, **instant-replay**, **screen-recorder**, **nvenc**, **game-clips**.

Before publishing, confirm the owner, project name, rights to all included material and intended license. Check relevant trademark registries, dependencies, font terms, codec and distribution obligations. Have qualified counsel assess unresolved issues, especially for commercial distribution. Review the pinned runtime and any upstream security advisories. Never upload an initialized runtime or a used app folder.

Use only this repository root. Enable private security reporting, restrict release permissions, protect tags and require account two-factor authentication. Under Settings → Pages select Deploy from a branch, main and /docs. Use the resulting project URL as the repository website. The page derives the repository from the standard github.io project address. For a custom domain update the links first.

## Release process

1. Update Cargo.toml and Cargo.lock together, update CHANGELOG.md and check current notices. Test first launch and the updater on a clean Windows PC. Confirm permissions and review the source and build outputs.
2. Push a matching tag such as `v0.6.0` on the reviewed commit. The workflow builds the installer and portable ZIP, tests setup and removal and produces checksums and a draft release. Manual workflow runs on a branch produce artifacts only.
3. Review the draft, test both downloads and verify the checksum. For signed builds sign both executables before packaging and regenerate the checksum. Keep keys outside the repository. Publish the release as latest when ready. Keep matching source available with every release.
4. Share the repository URL followed by `/releases/latest/download/Fynroll-Setup.exe`. Subscribers can watch releases. Starting with 0.5.0, startup checks read the latest stable release from Tithiss/Fynroll. Preserve the vMAJOR.MINOR.PATCH tag format, exact Fynroll-Windows.zip name, root Fynroll.exe and .fynroll version section. The updater replaces only the executable. Keep future releases compatible with this layout. Forks must change the update URLs before distribution.

The app never needs a developer-operated server. GitHub hosts the page, releases and optional subscription notifications.


