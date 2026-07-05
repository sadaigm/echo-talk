# EchoTalk — Tauri + Rust Design

> Requirement (from REQ.md): Install the app. Open any app, place cursor in an input field. Double-tap Right-Ctrl. Talk. Transcribed text appears at the cursor. Platforms: Linux (X11 + Wayland), macOS, Windows. Install is one-liner / one-click per platform, no sudo, no "download X / log out / read logs." Native permission prompts only on first run.
>
> Android/iOS are **out of scope** (deferred) — they need a different app model (IME / foreground tap-to-talk), not a port of this desktop design.

## Why Tauri + Rust

- Small binary (~10–20 MB vs Electron's ~150 MB). Single compiled artifact → clean install.
- No Node runtime, no GC pauses during key capture.
- Direct native API access for input, clipboard, shortcuts via crates (`rdev`, `enigo`, `tao`, `arboard`), not through a JS bridge.
- Cross-platform from one codebase: Linux, macOS, Windows are all first-class Tauri targets.

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│  Main process (Rust binary, runs as user, no root)           │
│                                                              │
│  ┌──────────────┐   ┌──────────────┐   ┌─────────────────┐  │
│  │ Key watcher  │→ │  Recorder     │→ │  Transcribe     │  │
│  │ (rdev/evdev) │   │ (arecord/sox)│   │  (HTTP→Whisper) │  │
│  └──────────────┘   └──────────────┘   └─────────────────┘  │
│         │                                       │            │
│         ▼                                       ▼            │
│   double-tap                              ┌──────────────┐   │
│   Right-Ctrl detect                       │ Paste        │   │
│                                           │ (enigo/arboard)│  │
│                                           └──────────────┘   │
│                                                              │
│  Optional: WebView UI (settings, status) via Tauri frontend │
└─────────────────────────────────────────────────────────────┘
```

Backend is pure Rust daemons; the Tauri webview is optional (settings/status). The core dictation loop runs with **no UI**.

## Components

### 1. Key watcher — double-tap Right-Ctrl detection

**Crate:** `rdev` (cross-platform raw input) as primary; Linux fallback to `evdev` crate (reads `/dev/input` directly, kernel level).

Logic:
- Track Right-Ctrl key-down events with timestamps.
- Double-tap = two Right-Ctrl presses within ~300ms, with release between them, no other key in between.
- Single tap or held → ignore (don't trigger on normal Ctrl usage).

**Per-platform behavior (no sudo anywhere):**
- **macOS:** `rdev` uses CGEventTap. First run prompts for Accessibility/Input Monitoring (native dialog). Double-tap Right-Ctrl works globally.
- **Windows:** `rdev` uses Win32 raw input. No permission needed to read keys. Double-tap Right-Ctrl works globally.
- **Linux X11:** `rdev` uses XRecord. No extra permission. Double-tap Right-Ctrl works globally.
- **Linux Wayland:** no raw key access without a permission step the user rejects. Falls back to a **Tauri `globalShortcut`** (desktop-registered combo) instead of double-tap modifier. The app auto-detects the session and uses whichever works, failing loud if neither does.

> Known tradeoff: true "double-tap Right-Ctrl anywhere" works on X11, macOS, and Windows with no special permission. On Wayland it is not possible without a permission step the user rejects — there the trigger degrades to a configured shortcut key. This is an OS limit, not a code choice.

### 2. Recorder

Shell out to the OS recorder (proven, already works in the Python POC):
- Linux: `arecord` (alsa-utils, ships with OS) → 16kHz/mono/16-bit WAV.
- macOS: `rec` (sox) or `ffmpeg`.
- Start on trigger → stop on release/second-tap → returns WAV bytes.

### 3. Transcribe

HTTP POST WAV to Whisper `/inference` (Jetson `:8001`, multipart `file`) → `{"text": ...}`. Default URL `http://10.0.0.100:8001/inference`; override the whole URL with the `WHISPER_SERVER_URL` env var (mirrors the original `client.py`: `WHISPER_SERVER_URL = os.getenv("WHISPER_SERVER_URL", "http://10.0.0.100:8001/inference")`). Strip non-speech tokens. Crate: `reqwest` (blocking). Same contract as the Python `transcriber.py`.

### 4. Polish (optional)

OpenAI-compatible `/v1/chat/completions` → cleaned text. Gated by `ai_enabled`. Hard fallback to raw transcript on any error. Config-driven (`config.json`), reuses the Python POC's defaults.

### 5. Paste at cursor

**Crate:** `enigo` (synthetic input) + `arboard` (clipboard).
Flow: save clipboard → set text → simulate Ctrl+V / Cmd+V → restore clipboard.

**Wayland caveat:** synthetic input on Wayland needs the portal (`wl-clipboard` + `wtype`) or the app must be focused. Auto-detect; fail loud with a one-line message if paste is unavailable.

### 6. Config

`~/.echo-talk/config.json` (same schema as the Python POC): `jetson_ip`, `inference_url`, `llm_base_url`, `ai_enabled`, `polish.model`, trigger settings. Created from defaults on first run. No code edits to configure. `WHISPER_SERVER_URL` overrides the inference endpoint at runtime.

### 7. Installer (`install.sh`)

One-liner compatible: `curl -fsSL https://.../install.sh | bash`.
- Downloads the prebuilt single binary for the detected OS/arch into `~/.local/bin` (Linux) or `/Applications` (macOS).
- Writes default `~/.echo-talk/config.json` if missing.
- **No sudo.** On macOS the OS prompts for Mic/Accessibility on first run (native dialog, expected). On Linux X11 it just works; on Wayland it prints the one-line shortcut the user may set if they want a non-X11 trigger.
- Installs a `.desktop` launcher + autostart entry (Linux) / `.app` bundle (macOS).

### 8. Build / release

- `cargo tauri build` → per-platform binary (build on each OS; no cross-compile).
- GitHub release assets:
  - Linux: `echotalk-linux-x64`, `echotalk-linux-arm64`
  - macOS: `EchoTalk.app` (x64 + arm64)
  - Windows: `EchoTalk-setup.exe` / `.msi`
- `install.sh` (macOS/Linux/WSL) and a Windows installer fetch the right one by OS/arch.

## Crate list (minimal)

| Crate | Job |
|-------|-----|
| `rdev` | global key events (X11 primary) |
| `evdev` | Linux `/dev/input` fallback |
| `tauri` | app shell, optional UI, `globalShortcut` for Wayland fallback |
| `reqwest` | HTTP to Whisper + LLM |
| `enigo` | synthetic paste keystrokes |
| `arboard` | clipboard get/set/restore |
| `serde` / `serde_json` | config |
| `cpal` (optional) | if we ever drop the `arecord` shell-out for in-process audio |

No Python, no pynput, no pyperclip at runtime.

## What this design does NOT do (honest gaps)

1. **Wayland + double-tap bare modifier without permission** — not possible on Linux; degrades to a configured shortcut there. X11, macOS, and Windows meet the full requirement.
2. **Android/iOS** — out of scope (deferred). Different app model.

## Verification plan

1. `echotalk --check` — probe Whisper `/inference` + LLM, print PASS/FAIL + latency.
2. `echotalk --once 4` — record 4s, transcribe, print (no paste). Proves engine.
3. `echotalk` — full daemon: double-tap Right-Ctrl → record → paste.
4. Logs every trigger event + each pipeline stage to the terminal (loud, never silent).
