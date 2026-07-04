# -*- mode: python ; coding: utf-8 -*-
# PyInstaller spec for EchoTalk.
#   Linux:  one-file executable -> dist/echotalk
#   macOS:  .app bundle          -> dist/EchoTalk.app   (own TCC identity for permissions)
#
# Build with:  bash packaging/build.sh
import os
import sys

from PyInstaller.utils.hooks import collect_submodules

# repo root = parent of the directory holding this spec
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(SPEC)), ".."))

block_cipher = None

# Audio recording uses the OS's native recorder (arecord/sox), so there is no PortAudio to
# bundle and no numpy. The binary only needs requests + pynput + pyperclip at runtime.
a = Analysis(
    [os.path.join(ROOT, "run.py")],
    pathex=[ROOT],
    binaries=[],
    datas=[],
    hiddenimports=[
        # our own submodules (some are imported lazily) — bundle them all
        *collect_submodules("echotalk"),
        # pynput selects its backend at runtime, so the platform backends aren't auto-detected
        "pynput.keyboard._darwin", "pynput.keyboard._xorg", "pynput.keyboard._win32",
        "pynput.mouse._darwin", "pynput.mouse._xorg", "pynput.mouse._win32",
        "pynput._util.xorg_keysyms",
    ],
    hookspath=[],
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
    cipher=block_cipher,
)
pyz = PYZ(a.pure, cipher=block_cipher)

is_mac = sys.platform == "darwin"

if is_mac:
    # --- macOS: onedir + .app bundle (needed for proper TCC permissions) ---
    exe = EXE(
        pyz, a.scripts, [],
        exclude_binaries=True,
        name="echo-talk",
        console=False,
        strip=False,
        upx=False,
    )
    coll = COLLECT(exe, a.binaries, a.datas, name="EchoTalk")
    app = BUNDLE(
        coll,
        name="EchoTalk.app",
        bundle_identifier="com.sadai.echotalk",
        info_plist={
            "CFBundleName": "EchoTalk",
            "CFBundleDisplayName": "EchoTalk",
            "CFBundleExecutable": "echo-talk",
            "CFBundleIdentifier": "com.sadai.echotalk",
            "CFBundleShortVersionString": "0.0.1",
            "CFBundleVersion": "1",
            "LSMinimumSystemVersion": "12.0",
            "LSUIElement": True,  # background agent, no Dock icon
            "NSMicrophoneUsageDescription":
                "EchoTalk records your voice to transcribe dictation when you hold the trigger key.",
        },
    )
else:
    # --- Linux: single self-contained executable ---
    exe = EXE(
        pyz, a.scripts, a.binaries, a.datas, [],
        name="echotalk",
        console=True,
        strip=False,
        upx=False,
        runtime_tmpdir=None,
    )
