# Installing EchoTalk

## End users

### One-liner (Linux & macOS)

```bash
curl -fsSL https://raw.githubusercontent.com/sadaigm/echo-talk/main/install.sh | bash
```

Downloads the binary for your OS/arch to `~/.local/bin`, then:

```bash
echotalk --check     # writes ~/.echo-talk/config.json + probes endpoints
echotalk             # daemon — trigger from config to dictate
```

If `~/.local/bin` isn't on your `PATH`, the installer prints the line to add to
your shell rc.

### Configure

Edit `~/.echo-talk/config.json`:

```jsonc
{
  "jetson_ip": "10.0.0.100",          // your Whisper/LLM host
  "inference_url": "",                 // blank => http://<jetson_ip>:8001/inference (or set WHISPER_SERVER_URL)
  "llm_base_url": "",                  // blank => http://<jetson_ip>:11434 (ollama)
  "ai_enabled": true,
  "polish": { "model": "nemotron-3-nano:4b" },
  "trigger_key": "<ctrl>+<space>"      // chord toggle; or "ctrl_r" for double-tap
}
```

Run `echotalk --check` to confirm both endpoints PASS before dictating.

## Platform requirements

### Linux

#### `input` group (required for the trigger) {#linux-input-group}

EchoTalk captures keys at the kernel level via `/dev/input` (works under both X11
and Wayland), which requires your user to be in the **`input`** group. Without
it the daemon starts but **the trigger does nothing** — rdev silently receives no
events, with no error.

One-time fix:

```bash
sudo usermod -aG input $USER
# then log out and back in (or run `newgrp input` to test in the current terminal)
id -Gn   # should now list `input`
```

Confirm with `echotalk --debug` — pressing any key should print
`[key] press ...`. If nothing prints, the group change hasn't taken effect
(relogin fully).

#### Wayland: paste

EchoTalk types the transcript into the focused field with `wtype` (synthetic
Ctrl+V doesn't reach native Wayland apps):

```bash
sudo apt install wtype
```

Keep your editor focused while dictating — `wtype` types into whatever field has
focus, so if the daemon's terminal is on top the text goes there instead.

### macOS

First run prompts for **Microphone** and **Accessibility / Input Monitoring**
(System Settings → Privacy & Security) — grant both. Whisper/LLM endpoints are
reached over the network as on Linux.

> macOS is targeted by the design but **not yet verified** in this beta.

### Windows

Not yet built/tested in this beta. Planned (see `tauri_rust_design.md §8`).

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Daemon runs but the trigger does nothing | Not in `input` group (Linux). `sudo usermod -aG input $USER`, then relogin. Confirm with `echotalk --debug`. |
| `--check` Whisper FAIL | Wrong host/port. Set `jetson_ip` or `WHISPER_SERVER_URL` (default port `8001`). |
| `--check` LLM FAIL | LLM endpoint unreachable. For local ollama: `OLLAMA_HOST=0.0.0.0:11434` + open the firewall. |
| Polish always uses raw transcript | `polish.model` doesn't exist on the server. Pick one from `--check`'s model list. |
| Text doesn't appear at cursor | Wayland: install `wtype` (`sudo apt install wtype`), and keep the editor focused (paste types into the focused field, not the daemon's terminal). |

## Build from source (maintainers)

Requires Rust ([rustup](https://rustup.rs)) and `arecord` (Linux) or
`sox`/`ffmpeg` (macOS).

```bash
cargo run -- --check          # dev build
./build.sh                    # release build + tarball: echotalk-<ver>-<os>-<arch>.tar.gz
```

`build.sh` packages the stripped, LTO'd binary into a tarball for a GitHub
release asset; `install.sh` fetches it for end users. Build on each target OS
(no cross-compile).
