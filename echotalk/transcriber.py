"""Send WAV bytes to the whisper.cpp /inference endpoint and clean up the result.

Mirrors the contract the repo's own servers use when calling whisper: multipart field
name `file`, MIME `audio/wav`, response JSON `{"text": "..."}`, plus client-side stripping
of whisper non-speech tokens (server-socket.py:220).
"""
from __future__ import annotations

import io
import re

import requests

# Whisper.cpp emits these bracketed tokens for non-speech segments; strip them.
_NON_SPEECH = re.compile(
    r"\[(?:BLANK_AUDIO|NO_SPEECH|MUSIC|SILENCE|NOISE|LAUGHTER|APPLAUSE)\]",
    re.IGNORECASE,
)


def transcribe(wav_bytes: bytes, inference_url: str, *, language: str = "en", timeout: float = 45) -> str:
    files = {"file": ("dictation.wav", io.BytesIO(wav_bytes), "audio/wav")}
    data = {"language": language}
    r = requests.post(inference_url, files=files, data=data, timeout=timeout)
    r.raise_for_status()
    text = (r.json().get("text") or "").strip()
    text = _NON_SPEECH.sub("", text).strip()
    return text
