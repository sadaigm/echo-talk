#!/usr/bin/env bash
#
# EchoTalk installer — no sudo. One-liner:
#
#   curl -fsSL https://raw.githubusercontent.com/sadaigm/echo-talk/main/install.sh | bash
#
# Downloads the prebuilt binary for your OS/arch from the GitHub release and
# installs it to ~/.local/bin. Then run `echotalk --check`.

set -eu

REPO="sadaigm/echo-talk"
INSTALL_DIR="${ECHOTALK_INSTALL_DIR:-${HOME}/.local/bin}"
VERSION="${ECHOTALK_VERSION:-latest}"

# --- detect platform (must match build.sh naming) ---
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$OS" in
  darwin) OS="macos" ;;
  linux)  OS="linux" ;;
  *) echo "install.sh: unsupported OS '$OS'"; exit 1 ;;
esac
case "$ARCH" in
  x86_64|amd64)  ARCH="x64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *) echo "install.sh: unsupported arch '$ARCH'"; exit 1 ;;
esac

# --- resolve version (default: latest release tag) ---
if [ "$VERSION" = "latest" ]; then
  VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | grep -m1 '"tag_name"' | sed -E 's/.*"([^"]+)".*/\1/')"
  VERSION="${VERSION#v}"   # strip leading 'v'
fi
[ -n "$VERSION" ] || { echo "install.sh: could not resolve version"; exit 1; }

TAR="echotalk-${VERSION}-${OS}-${ARCH}.tar.gz"
URL="https://github.com/${REPO}/releases/download/v${VERSION}/${TAR}"

echo "==> downloading ${URL}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -fsSL "$URL" -o "${TMP}/${TAR}"

echo "==> installing echotalk to ${INSTALL_DIR}"
mkdir -p "$INSTALL_DIR"
tar -xzf "${TMP}/${TAR}" -C "$INSTALL_DIR"
chmod +x "${INSTALL_DIR}/echotalk"

# --- PATH hint ---
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo
    echo "NOTE: ${INSTALL_DIR} is not on your PATH. Add it, e.g.:"
    echo "  echo 'export PATH=\"${INSTALL_DIR}:\$PATH\"' >> ~/.bashrc && source ~/.bashrc"
    ;;
esac

# --- platform first-run notes ---
echo
if [ "$OS" = "linux" ] && [ -n "${WAYLAND_DISPLAY:-}" ]; then
  echo "NOTE: Wayland session detected. Global key capture needs your user in the 'input' group:"
  echo "  sudo usermod -aG input \$USER   (then log out/in — one-time)"
fi

echo
echo "==> done. Next:"
echo "  echotalk --check     # writes ~/.echo-talk/config.json + probes endpoints"
echo "  echotalk             # daemon: trigger from config to dictate"
