"""Microphone recording via the OS's native CLI recorder.

Uses the same tools the original client.py used — `arecord` (Linux) and `rec`/sox (macOS),
falling back to `ffmpeg`. No Python audio library, no PortAudio, no numpy: these recorders
ship with (or are trivially added to) the OS, so end users don't install anything extra for
audio. Recording is stopped by interrupting the subprocess, which finalizes a valid WAV up
to the moment of stop (verified: arecord writes the header correctly on SIGINT).

Output is 16kHz / mono / 16-bit PCM WAV — exactly what the whisper /inference endpoint
expects.
"""
from __future__ import annotations

import os
import platform
import signal
import subprocess
import tempfile
import threading
import time
from shutil import which

SAMPLE_RATE = 16000
CHANNELS = 1
_IS_MAC = platform.system() == "Darwin"


def _have(cmd: str) -> bool:
    return which(cmd) is not None


def _build_command(out_path: str) -> list[str]:
    """Build the recorder command for the current platform."""
    if _IS_MAC:
        # sox 'rec' (the original client.py default; `brew install sox`).
        if _have("rec"):
            return ["rec", "-q", "-b", "16", "-r", str(SAMPLE_RATE), "-c", "1",
                    out_path, "trim", "0", "3600"]
        # ffmpeg fallback (records from the default avfoundation audio input).
        if _have("ffmpeg"):
            return ["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "avfoundation",
                    "-i", ":0", "-ar", str(SAMPLE_RATE), "-ac", "1",
                    "-sample_fmt", "s16", out_path]
        raise RuntimeError("macOS needs a recorder: install sox (`brew install sox`) or ffmpeg.")
    # Linux: arecord (alsa-utils) — preinstalled on essentially every desktop with audio.
    if not _have("arecord"):
        raise RuntimeError("Linux needs `arecord` (install alsa-utils).")
    return ["arecord", "-q", "-D", "default", "-f", "S16_LE",
            "-r", str(SAMPLE_RATE), "-c", "1", out_path]


class Recorder:
    """Start a recording; stop it (interrupt) to get back the WAV bytes."""

    def __init__(self, samplerate: int = SAMPLE_RATE, channels: int = CHANNELS):
        self.samplerate = samplerate
        self.channels = channels
        self._proc: subprocess.Popen | None = None
        self._path: str | None = None
        self._lock = threading.Lock()

    def start(self) -> None:
        with self._lock:
            fd, self._path = tempfile.mkstemp(suffix=".wav", prefix="echotalk_")
            os.close(fd)
            cmd = _build_command(self._path)
            self._proc = subprocess.Popen(
                cmd,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )

    def stop(self) -> bytes:
        with self._lock:
            proc, path = self._proc, self._path
            self._proc = None
            self._path = None
        if proc is None:
            return b""
        # Interrupt so the recorder finalizes and writes a valid WAV up to now.
        try:
            proc.send_signal(signal.SIGINT)
            proc.wait(timeout=2)
        except Exception:
            try:
                proc.kill()
                proc.wait(timeout=2)
            except Exception:
                pass
        data = b""
        if path:
            try:
                with open(path, "rb") as f:
                    data = f.read()
            except Exception:
                pass
            try:
                os.unlink(path)
            except Exception:
                pass
        return data

    def record_for(self, seconds: float) -> bytes:
        """Blocking fixed-duration record (used by --once)."""
        self.start()
        time.sleep(seconds)
        return self.stop()
