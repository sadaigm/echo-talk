#!/usr/bin/env bash
#
# Build the EchoTalk release binary and package it as a tarball for a GitHub
# release asset. Run on each target OS (no cross-compile):
#
#   ./build.sh
#
# Produces: echotalk-<version>-<os>-<arch>.tar.gz  (contains the `echotalk` binary)
#
# install.sh downloads this tarball and installs the binary for end users.

set -eu
cd "$(dirname "$0")"

# --- version from Cargo.toml ---
VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
[ -n "$VERSION" ] || { echo "build.sh: could not read version from Cargo.toml"; exit 1; }

# --- platform tag (must match install.sh naming) ---
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$OS" in
  darwin) OS="macos" ;;
  linux)  OS="linux" ;;
  *) echo "build.sh: unsupported OS '$OS' (build on Linux or macOS)"; exit 1 ;;
esac
case "$ARCH" in
  x86_64|amd64)  ARCH="x64" ;;
  aarch64|arm64) ARCH="arm64" ;;
  *) echo "build.sh: unsupported arch '$ARCH'"; exit 1 ;;
esac

NAME="echotalk-${VERSION}-${OS}-${ARCH}"
TAR="${NAME}.tar.gz"

echo "==> cargo build --release  (this uses LTO; first build is slow)"
cargo build --release

echo "==> packaging ${TAR}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp "target/release/echotalk" "${STAGE}/echotalk"
chmod +x "${STAGE}/echotalk"
tar -C "${STAGE}" -czf "$TAR" echotalk

echo "==> created ${TAR}"
ls -lh "$TAR"
echo
echo "Upload ${TAR} to a GitHub release tagged v${VERSION}."
echo "Users install with:"
echo "  curl -fsSL https://raw.githubusercontent.com/sadaigm/echo-talk/main/install.sh | bash"
