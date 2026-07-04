"""Paste text at the cursor: snapshot clipboard, set it, simulate Cmd/Ctrl+V, restore.

pyperclip handles the clipboard (pynput has none); pynput's Controller synthesizes the
paste keystroke. Runs on the worker thread so the sleeps never block hotkey detection.
macOS synthetic keystrokes require Accessibility permission.
"""
from __future__ import annotations

import logging
import platform
import time

from pynput.keyboard import Controller, Key

log = logging.getLogger("echotalk.paster")

_IS_MAC = platform.system() == "Darwin"


def _read_clipboard():
    try:
        import pyperclip
        return pyperclip.paste()
    except Exception as e:
        log.warning("clipboard read failed: %s", e)
        return None


def _write_clipboard(text):
    try:
        import pyperclip
        pyperclip.copy(text)
    except Exception as e:
        log.warning("clipboard write failed: %s", e)


def paste_text(text: str, *, settle_ms: int = 80, restore_ms: int = 250) -> None:
    if not text:
        return
    kb = Controller()
    old = _read_clipboard()
    try:
        _write_clipboard(text)
        time.sleep(settle_ms / 1000.0)
        mod = Key.cmd if _IS_MAC else Key.ctrl
        with kb.pressed(mod):
            kb.press("v")
            kb.release("v")
        time.sleep(restore_ms / 1000.0)
        log.info("pasted %d char(s)", len(text))
    except Exception as e:
        log.error("paste failed: %s", e)
    finally:
        if old is not None:
            _write_clipboard(old)
