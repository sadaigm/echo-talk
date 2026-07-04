"""Optional LLM polish via the OpenAI-compatible /v1/chat/completions API.

Using the OpenAI Chat Completions contract (not ollama's /api/generate) means the same
code works against any compatible provider — ollama, OpenAI, xAI/Grok, LM Studio, vLLM —
just by changing `llm_base_url` (+ `llm_api_key`). Any failure (unreachable, auth, model
missing, timeout) returns the raw transcript unchanged.
"""
from __future__ import annotations

import logging
import re

import requests

log = logging.getLogger("echotalk.polisher")

# Some models (e.g. qwen3) emit reasoning artifacts in the content; strip them so the
# pasted text is clean regardless of provider/model.
_THINK_BLOCK = re.compile(r"<think>.*?</think>", re.DOTALL | re.IGNORECASE)
_THINK_TAG = re.compile(r"\s*/?(?:no_)?think\s*$", re.IGNORECASE)


def _clean(text: str) -> str:
    text = _THINK_BLOCK.sub("", text)
    text = _THINK_TAG.sub("", text)
    return text.strip()


def polish(
    raw: str,
    base_url: str,
    *,
    model: str,
    system_prompt: str,
    api_key: str = "",
    timeout: float = 60,
) -> str:
    if not raw.strip():
        return raw
    url = base_url.rstrip("/") + "/v1/chat/completions"
    headers = {"Content-Type": "application/json"}
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"
    body = {
        "model": model,
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": raw},
        ],
        "stream": False,
        "temperature": 0,
    }
    try:
        r = requests.post(url, headers=headers, json=body, timeout=timeout)
        r.raise_for_status()
        out = _clean(r.json()["choices"][0]["message"]["content"])
        if out:
            return out
        log.warning("LLM returned empty response; using raw transcript")
        return raw
    except Exception as e:
        log.warning("polish failed (%s); using raw transcript", e)
        return raw
