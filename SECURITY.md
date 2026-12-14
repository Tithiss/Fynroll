# Security

Use the latest published preview. Download only from the project’s Releases page. Compare the installer or ZIP against SHA256SUMS.txt using Get-FileHash. A matching checksum detects corruption. It cannot authenticate a compromised release. Windows executables are unsigned. The updater trusts the Tithiss/Fynroll GitHub repository and checks the published asset digest over HTTPS. This does not provide a separate publisher signature. Only approve updates you trust.

Keep the app in a directory you control. Do not run it elevated or let other users replace DLLs or executable files there.

For sensitive reports use Security → Report a vulnerability on GitHub when available. Include affected version, impact and minimal reproduction steps. Remove personal data. If private reporting is unavailable, open a public issue asking for a private contact without disclosing details.


