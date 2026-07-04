# EchoTalk

Push-to-talk dictation for your laptop. Click anywhere you want to type, hold a hotkey,
speak, and release — EchoTalk transcribes your speech on your Jetson Nano (whisper.cpp),
optionally polishes it with an OpenAI-compatible LLM (ollama, OpenAI, Grok/xAI, …), and
pastes the result at the cursor.

It is the installable, hold-to-talk version of the repo's `client.py` — but note that
`client.py`'s assumed `/api/flow` endpoint was never implemented on the server. EchoTalk
talks to the **real** endpoint instead: the whisper.cpp native server at
`POST http://<jetson>:18001/inference`, plus an OpenAI-compatible LLM for polish (defaults
to ollama on the Jetson at `http://<jetson>:11434`, but any provider works — see below).

```
 your laptop                              Jetson Nano (existing docker stack)
 ┌────────────────────┐   WAV (multipart)   ┌──────────────────────┐
 │ hold key → record  │ ───────────────────▶│ whisper.cpp :18001   │
 │ release → transcribe│ ◀──── {"text":...} ─│   /inference         │
 │        → polish     │ /v1/chat/completions│ (ollama :11434, or   │
 │        → paste      │ ───────────────────▶│  any OpenAI-compat.  │
 │                    │ ◀── choices[].message│  provider)           │
 └────────────────────┘                     └──────────────────────┘
```

No changes are needed on the server.

---

## Prerequisites

- The Jetson speech stack (in `../echo-script/`, see its `README.md`): whisper.cpp
  reachable at `http://<jetson-ip>:18001/inference`.
- For **polish**, an OpenAI-compatible LLM endpoint. EchoTalk defaults to ollama on the
  Jetson at `http://<jetson-ip>:11434`, but you can point it at OpenAI, Grok/xAI, LM
  Studio, etc. — see [Choosing an LLM provider](#choosing-an-llm-provider). Polish is
  optional: if the LLM is unreachable, or if you set `ai_enabled: false`, EchoTalk pastes
  the raw transcript.
- Python 3.10+.
- Linux: `xclip` (X11) or `wl-clipboard` (Wayland) for clipboard paste. Recording uses
  `arecord`, which ships with the OS — no extra audio packages.

---

## Quick start

```bash
cd echo-talk
./install.sh
```

`install.sh` creates a virtualenv (`.venv`), installs dependencies, writes your config to
`~/.echo-talk/config.json` (prompting for the Jetson IP), and generates a platform
launcher — an `EchoTalk.app` bundle on macOS, a `.desktop` entry on Linux.

Verify the server is reachable before relying on it:

```bash
.venv/bin/python -m echotalk --check
```

Then run a no-paste dry run (record 4s → transcribe → polish → print):

```bash
.venv/bin/python -m echotalk --once 4
```

---

## Configuration — `~/.echo-talk/config.json`

All settings live here (never edit the code). Env vars override the file for quick tests:
`ECHOTALK_JETSON_IP`, `ECHOTALK_INFERENCE_URL`, `ECHOTALK_LLM_BASE_URL`,
`ECHOTALK_LLM_API_KEY`, `ECHOTALK_AI_ENABLED` (also `OPENAI_API_KEY`).

| Key | Default | Meaning |
|-----|---------|---------|
| `jetson_ip` | `10.0.0.100` | Your Jetson Nano's LAN IP. The one value you must set. |
| `inference_url` | *(blank)* | Leave blank to derive `http://<jetson_ip>:18001/inference`. |
| `llm_base_url` | *(blank)* | OpenAI-compatible base URL. Blank → `http://<jetson_ip>:11434` (ollama). |
| `llm_api_key` | *(blank)* | Bearer token for the LLM. Blank for local ollama; required for hosted providers. |
| `trigger_key` | *(blank)* | Blank = `cmd_r` (macOS) / `ctrl_r` (Linux). A chord like `<ctrl>+<space>` switches to press-to-toggle mode. |
| `ai_enabled` | `true` | **Master AI switch.** `false` = transcribe ONLY, paste the raw whisper transcript, **no LLM call at all**. `true` = transcribe + polish. |
| `polish.model` | `qwen3:4b` | Any model the provider exposes (run `--check` to list them). |
| `polish.system_prompt` | *(dictation cleanup)* | System instruction sent with the raw transcript as the user message. Returns only the cleaned-up text. |
| `paste_settle_ms` / `paste_restore_ms` | `80` / `250` | Paste/restore timing; bump up for heavy apps (Slack, Electron editors). |

Available single-key tokens: `cmd_r`, `cmd_l`, `ctrl_r`, `ctrl_l`, `alt_r`, `alt_l`,
`shift_r`, `shift_l`.

---

## Choosing an LLM provider

Polish uses the OpenAI `/v1/chat/completions` contract, so any compatible provider works.
Set `llm_base_url`, `llm_api_key` (if needed), and `polish.model`:

| Provider | `llm_base_url` | `llm_api_key` | example `polish.model` |
|----------|----------------|---------------|------------------------|
| ollama (default, on Jetson) | `http://<jetson_ip>:11434` | *(blank)* | `qwen3:4b` |
| OpenAI | `https://api.openai.com` | `sk-…` | `gpt-4o-mini` |
| xAI / Grok | `https://api.x.ai` | `xai-…` | `grok-2-latest` |
| LM Studio (local) | `http://localhost:1234/v1` | *(blank)* | whatever you loaded |

Prefer `ECHOTALK_LLM_API_KEY` (or `OPENAI_API_KEY`) over the plaintext config file for keys.

**Transcribe only, no AI:** set `"ai_enabled": false`. EchoTalk then skips the LLM entirely
and pastes the raw whisper transcript.

---

## macOS: granting permissions

After running `install.sh`, double-click `EchoTalk.app` once (or `open EchoTalk.app`).
macOS requires the bundle to run under its own identity before prompts appear. Then grant
**all three** in **System Settings → Privacy & Security**:

1. **Microphone** — needed to record. (Triggered automatically on first recording.)
2. **Accessibility** — needed for the synthetic ⌘V paste.
3. **Input Monitoring** — pynput's global key tap on macOS 13+ often routes here;
   without it the hotkey silently does nothing.

The app runs as a background agent (`LSUIElement`) — **no Dock icon**. Quit with
`python -m echotalk --stop` or `killall EchoTalk`. The `CFBundleIdentifier`
(`com.sadai.echotalk`) and the ad-hoc signature must stay stable across reinstalls or
macOS will re-prompt; `install.sh` re-signs on every build.

> **About the Fn/Globe key:** macOS intercepts the Fn/Globe key at a low level, so it
> can't be reliably captured as a hold-to-talk trigger. EchoTalk defaults to **Right-⌘**;
> pick any token above, or a chord for toggle mode.

---

## Linux notes

- Install once (clipboard paste only): `sudo apt install xclip` (X11) or `wl-clipboard`
  (Wayland). Recording uses `arecord`, already present on any Linux with audio.
- The `.desktop` launcher is installed to `~/.local/share/applications/` and auto-start.
- **Wayland caveat:** pynput's backend is X11. On a Wayland session, global hotkey capture
  and synthetic paste will likely silently fail. Use an X11/Xorg session for now.

---

## Usage

| Command | What it does |
|---------|--------------|
| `python -m echotalk` | Start dictation. Hold the trigger key, speak, release to paste. |
| `python -m echotalk --check` | Probe whisper + the LLM; print PASS/FAIL and list available models. |
| `python -m echotalk --once 4` | Record 4s, transcribe + polish, print — **no paste** (dry run). |
| `python -m echotalk --test-hotkey` | Log trigger press/release; confirms key detection + repeat-dedup. |
| `python -m echotalk --stop` | Stop a running background instance. |

---

## How it works

- **Hold-to-talk:** a `pynput.keyboard.Listener` runs the state machine
  `IDLE → RECORDING → PROCESSING → IDLE`. Press starts recording, release stops it and
  submits transcribe→polish→paste to a single-worker thread pool (so the listener never
  blocks on HTTP and at most one paste is in flight). macOS key-down auto-repeat is
  deduped by the state machine.
- **Recording:** the OS's native recorder — `arecord` on Linux (preinstalled), `rec`/sox
  on macOS (or `ffmpeg`) — started on key-down and interrupted on key-up, which writes a
  valid 16 kHz / mono / 16-bit WAV up to the moment of release. No Python audio library,
  no PortAudio, no numpy.
- **Transcribe:** `POST /inference` with multipart field `file`; non-speech tokens
  (`[BLANK_AUDIO]`, `[NO_SPEECH]`, …) are stripped, mirroring the server's own filter.
- **Polish:** `POST {llm_base_url}/v1/chat/completions` (OpenAI-compatible; `stream:
  false`, `temperature: 0`), skipped entirely when `ai_enabled: false`. Any failure falls
  back to the raw transcript. The default system prompt returns only cleaned-up text (not a
  conversational reply), since the result is pasted directly; reasoning-model artifacts
  (`<think>…</think>`, trailing `/think`) are stripped.
- **Paste:** snapshot the clipboard → set the text → simulate ⌘V/Ctrl+V → restore the
  clipboard after a short settle delay.

See `PLAN.md` for the full design and `../echo-script/server/server-socket.py` for the
upstream patterns this mirrors.

---

## Troubleshooting

**Polish never happens / `--check` says the LLM is unreachable.**
For local ollama, it binds to `127.0.0.1:11434` by default, so it's invisible on the LAN.
On the Jetson, restart it bound to all interfaces and open the firewall:

```bash
OLLAMA_HOST=0.0.0.0:11434 ollama serve   # or set in the ollama systemd unit
```

For hosted providers (OpenAI/Grok), check `llm_api_key` and network egress. Until the LLM
is reachable, EchoTalk falls back to the raw whisper transcript. `--check` probes
`/v1/models` and lists the model ids you can use for `polish.model`. (Or just disable AI:
`ai_enabled: false`.)

**`--check` says whisper is unreachable.** Confirm the container is up
(`docker compose ps`) and port 18001 is the one exposed on the host
(`docker-compose.yml` maps host `18001` → container `8001`). Check `jetson_ip` in
`~/.echo-talk/config.json`.

**Hotkey does nothing on macOS.** You're missing **Input Monitoring** and/or
**Accessibility** permission (see above). Confirm detection with `--test-hotkey`.

**Nothing pastes / old clipboard is lost.** Increase `paste_settle_ms` /
`paste_restore_ms` for slow apps. The clipboard restore is plain-text only.

**Accuracy is poor.** The server defaults to the `base.en` whisper model. Switch the
server to `small.en` (`WHISPER_MODEL=small.en` in `docker-compose.yml`, then rebuild) for
better dictation accuracy at a latency cost.

---

## Run from source (no install)

```bash
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python -m echotalk --check
.venv/bin/python -m echotalk
```
