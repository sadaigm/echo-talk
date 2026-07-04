"""Configuration: load ~/.echo-talk/config.json with env-var overrides.

The config file is created from built-in defaults on first run, so `python -m echotalk`
works with zero setup (the user just edits the jetson_ip afterwards).
"""
from __future__ import annotations

import json
import os
import platform
from dataclasses import dataclass, field, asdict
from pathlib import Path

CONFIG_DIR = Path.home() / ".echo-talk"
CONFIG_PATH = CONFIG_DIR / "config.json"
PID_PATH = CONFIG_DIR / "echotalk.pid"

DEFAULT_SYSTEM_PROMPT = (
    "You are a dictation cleanup assistant. The user message is a speech-to-text "
    "transcript that may contain recognition errors, filler words (um, uh), false "
    "starts, and missing punctuation. Fix transcription mistakes using context, remove "
    "fillers and false starts, add correct punctuation and capitalization, and preserve "
    "the speaker's meaning and tone. Output ONLY the cleaned-up text — no preamble, no "
    "quotation marks, no 'Here is...', no commentary."
)


@dataclass
class PolishConfig:
    model: str = "qwen3:4b"
    system_prompt: str = DEFAULT_SYSTEM_PROMPT


@dataclass
class Config:
    jetson_ip: str = "10.0.0.100"
    inference_url: str = ""
    llm_base_url: str = ""
    llm_api_key: str = ""
    trigger_key: str = ""
    ai_enabled: bool = True
    polish: PolishConfig = field(default_factory=PolishConfig)
    paste_settle_ms: int = 80
    paste_restore_ms: int = 250


def default_doc() -> dict:
    """The on-disk shape written when no config exists yet."""
    return {
        "_comment": (
            "EchoTalk config. Set jetson_ip to your Jetson Nano. The LLM uses the "
            "OpenAI-compatible /v1/chat/completions API — point llm_base_url at ollama, "
            "OpenAI, xAI/Grok, LM Studio, etc. Env vars (see notes) override these."
        ),
        "jetson_ip": "10.0.0.100",
        "_inference_url_note": "Blank => http://<jetson_ip>:18001/inference",
        "inference_url": "",
        "_llm_base_url_note": "Blank => http://<jetson_ip>:11434 (ollama). OpenAI: https://api.openai.com ; xAI/Grok: https://api.x.ai",
        "llm_base_url": "",
        "_llm_api_key_note": "Bearer token for the LLM. Blank for local ollama. Env: ECHOTALK_LLM_API_KEY (or OPENAI_API_KEY).",
        "llm_api_key": "",
        "_trigger_key_note": "Blank = cmd_r (macOS) / ctrl_r (Linux). Chord e.g. '<ctrl>+<space>' = toggle mode.",
        "trigger_key": "",
        "_ai_enabled_note": "Master AI switch. false = transcribe only, paste raw transcript (no LLM call). true = transcribe + polish.",
        "ai_enabled": True,
        "polish": asdict(PolishConfig()),
        "paste_settle_ms": 80,
        "paste_restore_ms": 250,
    }


def ensure_config() -> None:
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)
    if not CONFIG_PATH.exists():
        CONFIG_PATH.write_text(json.dumps(default_doc(), indent=2), encoding="utf-8")


def _platform_default_trigger() -> str:
    return "cmd_r" if platform.system() == "Darwin" else "ctrl_r"


def load_config() -> Config:
    ensure_config()
    try:
        data = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        raise SystemExit(f"{CONFIG_PATH} is not valid JSON: {e}")

    polish_data = data.get("polish") or {}
    polish = PolishConfig(
        model=polish_data.get("model", "qwen3:4b"),
        # back-compat: older configs used "prompt" with a {text} placeholder
        system_prompt=(polish_data.get("system_prompt") or polish_data.get("prompt") or DEFAULT_SYSTEM_PROMPT),
    )

    # Master AI switch (with back-compat for older configs that used polish.enabled / paste_field).
    if "ai_enabled" in data:
        ai_enabled = bool(data["ai_enabled"])
    elif "enabled" in polish_data:
        ai_enabled = bool(polish_data["enabled"]) and data.get("paste_field", "polished") != "transcript"
    else:
        ai_enabled = True
    ai_env = os.environ.get("ECHOTALK_AI_ENABLED")
    if ai_env is not None:
        ai_enabled = ai_env.strip().lower() in ("1", "true", "yes", "on")

    jetson_ip = os.environ.get("ECHOTALK_JETSON_IP") or data.get("jetson_ip") or "10.0.0.100"
    inference_url = (
        os.environ.get("ECHOTALK_INFERENCE_URL")
        or (data.get("inference_url") or "").strip()
        or f"http://{jetson_ip}:18001/inference"
    )
    # back-compat: honor a legacy "ollama_url" key if present
    llm_base_url = (
        os.environ.get("ECHOTALK_LLM_BASE_URL")
        or (data.get("llm_base_url") or "").strip()
        or (data.get("ollama_url") or "").strip()
        or f"http://{jetson_ip}:11434"
    )
    llm_api_key = (
        os.environ.get("ECHOTALK_LLM_API_KEY")
        or (data.get("llm_api_key") or "").strip()
        or os.environ.get("OPENAI_API_KEY", "")
    )
    trigger = (data.get("trigger_key") or "").strip() or _platform_default_trigger()

    return Config(
        jetson_ip=jetson_ip,
        inference_url=inference_url,
        llm_base_url=llm_base_url,
        llm_api_key=llm_api_key,
        trigger_key=trigger,
        ai_enabled=ai_enabled,
        polish=polish,
        paste_settle_ms=int(data.get("paste_settle_ms", 80)),
        paste_restore_ms=int(data.get("paste_restore_ms", 250)),
    )
