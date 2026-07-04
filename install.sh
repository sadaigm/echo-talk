#!/usr/bin/env bash
#
# EchoTalk installer.
#   - creates a Python virtualenv and installs dependencies
#   - writes ~/.echo-talk/config.json (prompts for the Jetson IP)
#   - macOS:   builds + ad-hoc signs an EchoTalk.app bundle
#   - Linux:   installs a .desktop launcher (+ autostart)
#
set -euo pipefail

SCRIPT_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
cd "$SCRIPT_DIR"

VENV="$SCRIPT_DIR/.venv"
PY="${PYTHON:-python3}"

echo "==> Creating virtualenv at $VENV"
"$PY" -m venv "$VENV"
"$VENV/bin/python" -m pip install --upgrade pip >/dev/null
echo "==> Installing dependencies"
"$VENV/bin/python" -m pip install -r "$SCRIPT_DIR/requirements.txt"

# ---- user config (~/.echo-talk/config.json) ----
mkdir -p "$HOME/.echo-talk"
if [ ! -f "$HOME/.echo-talk/config.json" ]; then
  cp "$SCRIPT_DIR/config.example.json" "$HOME/.echo-talk/config.json"
  DEFAULT_IP="10.0.0.100"
  IP=""
  if [ -t 0 ]; then
    read -r -p "Jetson Nano IP [$DEFAULT_IP]: " IP </dev/tty
  fi
  IP="${IP:-$DEFAULT_IP}"
  "$VENV/bin/python" - "$HOME/.echo-talk/config.json" "$IP" <<'PY'
import json, sys
path, ip = sys.argv[1], sys.argv[2]
with open(path) as f:
    d = json.load(f)
d["jetson_ip"] = ip
with open(path, "w") as f:
    json.dump(d, f, indent=2)
PY
  echo "==> Wrote $HOME/.echo-talk/config.json (jetson_ip=$IP)"
else
  echo "==> Keeping existing $HOME/.echo-talk/config.json"
fi

# ---- platform-specific launcher ----
OS="$(uname -s)"
case "$OS" in
  Darwin)
    echo "==> Building EchoTalk.app"
    APP="$SCRIPT_DIR/EchoTalk.app"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

    sed -e "s|__VENV_PYTHON__|$VENV/bin/python|g" \
        -e "s|__SCRIPT_DIR__|$SCRIPT_DIR|g" \
        "$SCRIPT_DIR/macos/echo-talk-launcher.sh.tmpl" > "$APP/Contents/MacOS/echo-talk"
    chmod +x "$APP/Contents/MacOS/echo-talk"

    sed -e "s|__VERSION__|0.1.0|g" \
        "$SCRIPT_DIR/macos/Info.plist.tmpl" > "$APP/Contents/Info.plist"

    # Ad-hoc signing gives TCC a stable identity to attach grants to.
    if command -v codesign >/dev/null 2>&1; then
      codesign -s - --force --deep "$APP" 2>/dev/null || echo "   (codesign skipped)"
    fi

    echo ""
    echo "✅ Built $APP"
    echo ""
    echo "Next steps on macOS:"
    echo "  1. Double-click EchoTalk.app  (or:  open \"$APP\")"
    echo "  2. System Settings → Privacy & Security → grant EchoTalk:"
    echo "       • Microphone"
    echo "       • Accessibility"
    echo "       • Input Monitoring"
    echo "  3. Hold Right-Cmd (⌘), speak, release to paste."
    echo "  Quit: python -m echotalk --stop   (or killall EchoTalk)"
    ;;
  Linux)
    echo "==> Installing .desktop launcher"
    APPS="$HOME/.local/share/applications"
    AUTOSTART="$HOME/.config/autostart"
    mkdir -p "$APPS" "$AUTOSTART"
    sed -e "s|__VENV_PYTHON__|$VENV/bin/python|g" \
        -e "s|__SCRIPT_DIR__|$SCRIPT_DIR|g" \
        "$SCRIPT_DIR/linux/echotalk.desktop.tmpl" > "$APPS/echotalk.desktop"
    cp "$APPS/echotalk.desktop" "$AUTOSTART/echotalk.desktop"

    echo ""
    echo "✅ Installed $APPS/echotalk.desktop (+ autostart)"
    echo ""
    echo "System dependencies (run once):"
    echo "  sudo apt install libportaudio2 xclip      # X11"
    echo "  # or: sudo apt install libportaudio2 wl-clipboard   # Wayland"
    echo ""
    echo "Run now:"
    echo "  $VENV/bin/python -m echotalk --check     # verify the server is reachable"
    echo "  $VENV/bin/python -m echotalk             # start dictation"
    echo ""
    echo "Note: global hotkeys + synthetic paste need an X11/Xorg session (pynput is X11-only)."
    ;;
  *)
    echo "Unsupported OS: $OS (no launcher generated)."
    echo "Run directly:  $VENV/bin/python -m echotalk"
    ;;
esac
