"""Map a config trigger string to pynput keys and decide hold-vs-toggle mode.

A single token (e.g. "cmd_r") means hold-to-talk: press = start recording, release = stop.
A chord string (e.g. "<ctrl>+<space>") means toggle mode: press once to start, again to stop.
"""
from __future__ import annotations

from pynput.keyboard import Key

# token -> (pynput Key enum, optional macOS virtual-key code for ambiguous detection)
_MOD_MAP = {
    "cmd_r":   (Key.cmd_r,   0x36),
    "cmd_l":   (Key.cmd_l,   0x37),
    "ctrl_r":  (Key.ctrl_r,  None),
    "ctrl_l":  (Key.ctrl_l,  None),
    "alt_r":   (Key.alt_r,   None),
    "alt_l":   (Key.alt_l,   None),
    "shift_r": (Key.shift_r, None),
    "shift_l": (Key.shift_l, None),
}


def is_chord(trigger: str) -> bool:
    """Chords are pynput accelerator strings like '<ctrl>+<space>'."""
    return bool(trigger) and trigger.startswith("<")


def known_token(trigger: str) -> bool:
    return (not is_chord(trigger)) and trigger in _MOD_MAP


def key_matches(key, token: str) -> bool:
    """True if a pynput key event matches a single-token trigger (e.g. 'cmd_r')."""
    entry = _MOD_MAP.get(token)
    if entry is None:
        return False
    enum_expected, vk_expected = entry
    if key == enum_expected:
        return True
    # Some macOS/Qt setups deliver both cmd keys ambiguously; fall back to the vk code.
    vk = getattr(key, "vk", None)
    return vk_expected is not None and vk == vk_expected
