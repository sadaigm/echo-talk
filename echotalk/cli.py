"""Non-daemon CLI modes for validating each layer independently (no Mac/TCC needed).

  --check        probe whisper /inference + ollama /api/tags, print PASS/FAIL + latency
  --once N       record N seconds, transcribe + polish, print (no paste)
  --test-hotkey  start only the pynput Listener; log trigger press/release
"""
from __future__ import annotations

import io
import time
import wave

import requests

from . import keys as keymod


def _ok(cond) -> str:
    return "PASS" if cond else "FAIL"


def cmd_check(cfg) -> None:
    print(f"Config : inference={cfg.inference_url}")
    print(f"         llm      ={cfg.llm_base_url}  (api key {'set' if cfg.llm_api_key else 'none'})")
    print(f"         trigger  ={cfg.trigger_key}  ai={cfg.ai_enabled} ({cfg.polish.model})")
    print("-" * 60)

    # 1. whisper /inference — send 0.1s of silence so it returns quickly.
    try:
        buf = io.BytesIO()
        with wave.open(buf, "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(16000)
            w.writeframes(b"\x00\x00" * 1600)  # 0.1s of silence
        t0 = time.time()
        r = requests.post(
            cfg.inference_url,
            files={"file": ("t.wav", io.BytesIO(buf.getvalue()), "audio/wav")},
            data={"language": "en"},
            timeout=15,
        )
        dt = time.time() - t0
        print(f"  whisper /inference ...... {_ok(r.status_code == 200)}  "
              f"(HTTP {r.status_code}, {dt:.2f}s)")
    except Exception as e:
        print(f"  whisper /inference ...... FAIL  ({e})")

    # 2. LLM /v1/models (OpenAI-compatible) — list available models so the configured model is valid.
    headers = {"Authorization": f"Bearer {cfg.llm_api_key}"} if cfg.llm_api_key else {}
    try:
        t0 = time.time()
        r = requests.get(cfg.llm_base_url.rstrip("/") + "/v1/models", headers=headers, timeout=10)
        dt = time.time() - t0
        if r.status_code == 200:
            names = [m.get("id") for m in r.json().get("data", [])]
            shown = names[:12]
            more = f" (+{len(names) - 12} more)" if len(names) > 12 else ""
            print(f"  LLM /v1/models .......... PASS  ({dt:.2f}s)  models: {shown}{more}")
            base = cfg.polish.model.split(":")[0]
            if names and not any(n == cfg.polish.model or n.startswith(base) for n in names):
                print(f"    ⚠️  configured polish model '{cfg.polish.model}' not in the list above")
        else:
            print(f"  LLM /v1/models .......... FAIL  (HTTP {r.status_code})")
    except Exception as e:
        print(f"  LLM /v1/models .......... FAIL  ({e})")
        print("    ℹ️  The LLM endpoint isn't reachable. For local ollama on the Jetson, run it with")
        print("       OLLAMA_HOST=0.0.0.0:11434 and open the firewall. Polish will fall back to raw.")


def cmd_once(cfg, seconds: float) -> None:
    from .polisher import polish
    from .recorder import Recorder
    from .transcriber import transcribe

    print(f"🎤 Recording {seconds:.1f}s — speak now!")
    rec = Recorder()
    try:
        wav = rec.record_for(seconds)
    except Exception as e:
        print(f"❌ recording failed: {e}")
        print("   (Linux: install libportaudio2; macOS: grant microphone permission)")
        return
    print("🛑 stopped")
    try:
        raw = transcribe(wav, cfg.inference_url)
    except Exception as e:
        print(f"❌ transcription failed: {e}")
        return
    print(f"🎙️  transcript : {raw!r}")
    if cfg.ai_enabled:
        final = polish(
            raw, cfg.llm_base_url,
            model=cfg.polish.model, system_prompt=cfg.polish.system_prompt,
            api_key=cfg.llm_api_key,
        )
        print(f"✨ polished  : {final!r}")
    else:
        print("ℹ️  AI disabled (ai_enabled=false) — transcript only")
    print("(not pasted — --once is a dry run)")


def cmd_test_hotkey(cfg) -> None:
    from pynput.keyboard import Listener

    trigger = cfg.trigger_key
    if keymod.is_chord(trigger):
        print(f"trigger '{trigger}' is a chord (toggle mode) — use the full app to test it.")
        return
    if not keymod.known_token(trigger):
        print(f"trigger '{trigger}' is not a known single key token {sorted(keymod._MOD_MAP)}.")
        return
    print(f"Listening for trigger '{trigger}'. Press Ctrl+C to quit.")
    print("(If you hold the key, you should see one PRESS then repeated PRESS lines —")
    print(" the app dedupes those in the state machine.)")

    def on_press(key):
        if keymod.key_matches(key, trigger):
            print(f"  → PRESS   {key!r}")

    def on_release(key):
        if keymod.key_matches(key, trigger):
            print(f"  → RELEASE {key!r}")

    with Listener(on_press=on_press, on_release=on_release) as l:
        try:
            l.join()
        except KeyboardInterrupt:
            print("\nbye")
