# EchoTalk — Requirement

Install the app. Open any app, place the cursor in an input field. Double-tap Right-Ctrl (desktop) / tap the mic button (mobile). Talk. The transcribed text appears at the cursor. That's the whole thing.

## Platforms

- **Linux** (X11 and Wayland)
- **macOS**
- **Windows**

> Android/iOS deferred — different app model (IME/foreground), out of scope for now.

## Install

One-liner where the platform allows:
- macOS / Linux / WSL: `curl -fsSL https://.../install.sh | bash`
- Windows: one-click installer (`.msi`/`.exe`) or `winget install echotalk`
- Android: APK / Play Store install
- No sudo. No "download X / log out / read logs." Native permission prompts only (mic, accessibility) on first run, like any normal app.
