# EchoTalk

Push-to-talk dictation. Hit your trigger, talk, and the transcribed (and
optionally AI-cleaned) text is typed at your cursor — powered by a Whisper server
on your network.

- **Trigger → record → Whisper → paste**, in one small native binary (no Python,
  no Electron, ~2.4 MB).
- Configurable trigger: a chord like `<ctrl>+<space>` (toggle) or a single key
  like `ctrl_r` (double-tap).
- Optional LLM "polish" pass (any OpenAI-compatible endpoint) with hard fallback
  to the raw transcript.
- Cross-platform Rust codebase (Linux verified this beta; macOS/Windows per
  design — see [tauri_rust_design.md](tauri_rust_design.md)).

> **Status: beta (v0.0.1).** See [INSTALL.md](INSTALL.md) for setup.

## Quick start

```bash
# install (Linux/macOS) — downloads the binary to ~/.local/bin
curl -fsSL https://raw.githubusercontent.com/sadaigm/echo-talk/main/install.sh | bash

# write config + verify your Whisper & LLM endpoints
echotalk --check

# dictate: run the daemon, press your trigger to start/stop
echotalk
```

Edit `~/.echo-talk/config.json` to point at your Whisper server (`jetson_ip` or
the `WHISPER_SERVER_URL` env var) and LLM.

> **Linux caveat:** the daemon needs your user in the **`input`** group to
> capture keys — without it the trigger silently does nothing. See
> [INSTALL.md](INSTALL.md#linux-input-group).

## Modes

| Command | What it does |
|---|---|
| `echotalk --check` | Probe Whisper + LLM, print PASS/FAIL + latency. |
| `echotalk --once 4` | Record 4s, transcribe (+polish), print. No paste. |
| `echotalk --paste "hi"` | Paste text at the cursor (diagnostic). |
| `echotalk` | Daemon: trigger to start/stop dictation → paste. |
| `echotalk --debug` | Daemon + log every key event (diagnose capture). |

## Configuration

`~/.echo-talk/config.json` (created on first run). Key fields:

| Field | Meaning |
|---|---|
| `jetson_ip` | Your Whisper/LLM host (default `10.0.0.100`). |
| `inference_url` | Whisper `/inference` URL. Blank → `http://<jetson_ip>:8001/inference`. Override with `WHISPER_SERVER_URL`. |
| `llm_base_url` | OpenAI-compatible LLM base. Blank → `http://<jetson_ip>:11434` (ollama). |
| `llm_api_key` | Bearer token (blank for local ollama). |
| `ai_enabled` | `true` = transcribe + polish; `false` = raw transcript only. |
| `polish.model` | LLM model name (must exist on your server). |
| `trigger_key` | `<ctrl>+<space>` (chord toggle) or `ctrl_r` (double-tap). Blank = platform default. |

## How it works

```
trigger (chord/double-tap) → arecord/sox → Whisper /inference → [optional LLM polish] → clipboard + Ctrl+V
```

Rust crates: `evdev`/`rdev` (keys), `reqwest` (HTTP), `wtype`/`enigo`+`arboard`
(paste), `clap` (CLI). No runtime Python.
