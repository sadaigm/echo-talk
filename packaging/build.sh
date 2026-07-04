#!/usr/bin/env bash
#
# Build a self-contained EchoTalk artifact for the CURRENT platform and package it for
# a GitHub release. Run on each OS you want to ship (no cross-compiling).
#
#   Linux  -> dist/echotalk-linux-x64.tar.gz   (or -arm64)
#   macOS  -> dist/EchoTalk-arm64.app.tar.gz   (or -x64)
#
set -euo pipefail

# repo root = parent of this script's dir
ROOT="$( cd "$( dirname "${BASH_SOURCE[0]}" )/.." && pwd )"
cd "$ROOT"

PY="${PYTHON:-}"
[ -n "$PY" ] || PY="$ROOT/.venv/bin/python"
[ -x "$PY" ] || PY="$(command -v python3)"
echo "==> Using Python: $PY"

echo "==> Installing build deps"
"$PY" -m pip install --quiet --upgrade pip
"$PY" -m pip install --quiet -r "$ROOT/requirements.txt"
"$PY" -m pip install --quiet "pyinstaller>=6.0"

echo "==> Building with PyInstaller"
"$PY" -m PyInstaller packaging/EchoTalk.spec --noconfirm --clean

OS="$(uname -s)"
case "$(uname -m)" in x86_64|amd64) arch=x64;; arm64|aarch64) arch=arm64;; *) arch="$(uname -m)";; esac

echo "==> Packaging artifact"
if [ "$OS" = "Darwin" ]; then
  out="dist/EchoTalk-${arch}.app.tar.gz"
  tar -C dist -czf "$out" EchoTalk.app
  echo "✅ $ROOT/$out"
else
  out="dist/echotalk-linux-${arch}.tar.gz"
  tar -C dist -czf "$out" echotalk
  echo "✅ $ROOT/$out"
fi
echo
echo "Upload to a GitHub release, then users install with:"
echo "  curl -fsSL <your-host>/install.sh | bash"
