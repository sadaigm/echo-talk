# Packaging & distribution

Ship EchoTalk as a one-line install — the same model Claude Code uses:

```bash
curl -fsSL <your-host>/install.sh | bash
```

This folder holds the machinery for that: a PyInstaller build that produces self-contained
binaries (no Python needed on the target) and a fetcher script that downloads the right one
for the user's OS/arch.

## Files

| File | Purpose |
|------|---------|
| `install.sh` | **The end-user fetcher.** Detects macOS/Linux/WSL + arch, downloads the matching artifact from a GitHub release, installs it. Host this (raw) at the URL users curl. |
| `EchoTalk.spec` | PyInstaller config. Linux → single `echotalk` executable; macOS → `EchoTalk.app` bundle with `NSMicrophoneUsageDescription` + `LSUIElement`. |
| `build.sh` | Builds the artifact for the *current* OS/arch and packages it as `dist/echotalk-linux-<arch>.tar.gz` (or `dist/EchoTalk-<arch>.app.tar.gz`). |

## Cutting a release

1. **Build on each platform** (PyInstaller can't cross-compile — build Linux on Linux, macOS on a Mac):
   ```bash
   # on a Linux box:
   bash packaging/build.sh        # -> dist/echotalk-linux-x64.tar.gz
   # on a Mac:
   bash packaging/build.sh        # -> dist/EchoTalk-arm64.app.tar.gz
   ```
2. **Publish**: create a GitHub release (e.g. tag `v0.1.0`) and upload the `dist/*.tar.gz`
   files as release assets. Their names must match what `install.sh` expects:
   - `echotalk-linux-x64.tar.gz`, `echotalk-linux-arm64.tar.gz`
   - `EchoTalk-arm64.app.tar.gz`, `EchoTalk-x64.app.tar.gz`
3. **Point the fetcher at your repo**: edit `REPO` at the top of `install.sh`
   (`YOUR_GITHUB_USER/echotalk` → `youruser/echotalk`), then host the edited `install.sh`
   raw (GitHub raw URL, a gist, or a static site). Done.

Users then install with:
```bash
curl -fsSL https://your.host/install.sh | bash
# or pin a version:
ECHOTALK_VERSION=v0.1.0 curl -fsSL https://your.host/install.sh | bash
```

## Notes & constraints

- **Audio on Linux**: recording uses `arecord` (alsa-utils), which ships with the OS — no
  PortAudio, no extra audio packages. (macOS uses sox `rec` or `ffmpeg`.) The only Linux
  system dep is a clipboard helper (`xclip`/`wl-clipboard`) for paste; the installer prints
  that if it's missing.
- **macOS Gatekeeper**: the installer runs `xattr -dr com.apple.quarantine` + ad-hoc
  `codesign` so a downloaded `.app` isn't blocked. For public distribution, properly
  codesign + notarize the bundle before uploading.
- **WSL**: reports as Linux, so the Linux binary installs — but global hotkeys/paste need an
  X server (WSLg provides one); it may be unreliable.
- The repo-root `install.sh` is the **dev/source** installer (venv + pip). This `packaging/install.sh`
  is the **distribution** fetcher. Keep them separate.
