#!/usr/bin/env bash
#
# EchoTalk native installer — the "curl | bash" one-liner.
#
#   curl -fsSL <YOUR_HOST>/install.sh | bash
#
# Detects macOS / Linux / WSL and arch, downloads the right prebuilt artifact from a
# GitHub release, installs it, and prints next steps. No Python or pip needed on the
# target machine.
#
# Configure before publishing by editing REPO below (or have users set ECHOTALK_REPO).
# Pin a version with:   ECHOTALK_VERSION=v0.1.0 curl -fsSL <host>/install.sh | bash
#
set -euo pipefail

# ---- configurable -----------------------------------------------------------
REPO="${ECHOTALK_REPO:-YOUR_GITHUB_USER/echotalk}"   # e.g. sadai/echotalk
VERSION="${ECHOTALK_VERSION:-latest}"
BIN_INSTALL_DIR="${ECHOTALK_INSTALL_DIR:-}"          # Linux: override ~/.local/bin

# ---- helpers ----------------------------------------------------------------
say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
err() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; }
need() { command -v "$1" >/dev/null 2>&1 || { err "this installer requires '$1' (not found in PATH)."; exit 1; }; }

need curl; need tar; need uname; need grep; need sed

case "$REPO" in
  *YOUR_GITHUB_USER*) err "the publisher must set REPO (edit this script's REPO variable,"
                        err "or publish it so users run: ECHOTALK_REPO=user/repo curl ... | bash)."
                        exit 1;;
esac

# ---- detect platform --------------------------------------------------------
OS="$(uname -s)"; ARCH="$(uname -m)"
case "$OS" in
  Darwin) os=macos ;;
  Linux)  os=linux ;;   # WSL reports as Linux
  *) err "unsupported OS: $OS (this installer supports macOS and Linux/WSL)."; exit 1 ;;
esac
case "$ARCH" in
  x86_64|amd64)  arch=x64 ;;
  arm64|aarch64) arch=arm64 ;;
  *) err "unsupported architecture: $ARCH (expected x86_64 or arm64)."; exit 1 ;;
esac

# ---- resolve the release tag ------------------------------------------------
gh_api="https://api.github.com/repos/${REPO}/releases"
if [ "$VERSION" = "latest" ]; then
  say "Resolving latest release of ${REPO}..."
  rel="$(curl -fsSL "$gh_api/latest" 2>/dev/null)" || { err "could not reach $gh_api/latest — check the REPO ('$REPO') and your network."; exit 1; }
else
  rel="$(curl -fsSL "$gh_api/tags/${VERSION}" 2>/dev/null)" || { err "could not reach $gh_api/tags/${VERSION} — check the REPO ('$REPO'), VERSION ('$VERSION'), and your network."; exit 1; }
fi
tag="$(printf '%s' "$rel" | grep -m1 '"tag_name"' | sed -E 's/.*"tag_name"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/')"
[ -n "$tag" ] || { err "could not find a release for ${REPO} @ ${VERSION}."; exit 1; }

# ---- pick the asset + download ---------------------------------------------
if [ "$os" = "macos" ]; then
  asset="EchoTalk-${arch}.app.tar.gz"
else
  asset="echotalk-linux-${arch}.tar.gz"
fi
dl="https://github.com/${REPO}/releases/download/${tag}/${asset}"

say "Installing EchoTalk ${tag} for ${os}/${arch}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
if ! curl -fsSL -o "$tmp/pkg.tar.gz" "$dl" 2>/dev/null; then
  err "download failed: $dl"
  err "release ${tag} may not have an asset for ${os}/${arch}. Published artifacts:"
  printf '%s' "$rel" | grep '"browser_download_url"' | sed 's/.*"browser_download_url": *"//; s/".*//' | sed 's/^/    /' >&2 || true
  exit 1
fi

# ---- install ----------------------------------------------------------------
if [ "$os" = "macos" ]; then
  target="${BIN_INSTALL_DIR:-/Applications}"
  say "Extracting EchoTalk.app -> ${target}"
  if [ -w "$target" ]; then tar -xzf "$tmp/pkg.tar.gz" -C "$target"
  else sudo tar -xzf "$tmp/pkg.tar.gz" -C "$target"; fi
  app="$target/EchoTalk.app"
  xattr -dr com.apple.quarantine "$app" 2>/dev/null || true   # allow the downloaded bundle
  codesign -s - --force --deep "$app" 2>/dev/null || true     # stable TCC identity
  say "Installed: $app"
  echo
  say "Next steps:"
  echo "  1. Open it once:  open -a EchoTalk"
  echo "  2. System Settings -> Privacy & Security -> grant EchoTalk:"
  echo "       Microphone, Accessibility, Input Monitoring"
  echo "  3. Hold Right-Cmd (or set trigger_key in ~/.echo-talk/config.json), speak, release to paste."
else
  target="${BIN_INSTALL_DIR:-$HOME/.local/bin}"
  mkdir -p "$target"
  tar -xzf "$tmp/pkg.tar.gz" -C "$target"
  bin="$target/echotalk"
  chmod +x "$bin"
  say "Installed: $bin"
  case ":$PATH:" in
    *":$target:"*) ;;
    *) say "Add to PATH:  echo 'export PATH=\"$target:\$PATH\"' >> ~/.bashrc  &&  source ~/.bashrc" ;;
  esac
  # pyperclip (clipboard paste) needs a clipboard helper on Linux; arecord ships with the OS.
  if ! command -v xclip >/dev/null 2>&1 && ! command -v xsel >/dev/null 2>&1 && ! command -v wl-copy >/dev/null 2>&1; then
    say "For clipboard paste:  sudo apt install xclip   (or wl-clipboard on Wayland)"
  fi
  echo
  say "Next steps:"
  echo "  1. Run once to create config:  echotalk --check"
  echo "  2. Edit ~/.echo-talk/config.json and set jetson_ip"
  echo "  3. Start dictation:  echotalk"
  echo "  (Hold Right-Ctrl, speak, release to paste. Use an X11 session; Wayland can't grab global keys.)"
fi

say "Done."
