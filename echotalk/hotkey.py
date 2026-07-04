"""Push-to-talk engine: global hotkey listener + state machine + single worker.

Hold-to-talk (default): press the trigger to start recording, release to stop and run
transcribe -> polish -> paste. A chord trigger (e.g. '<ctrl>+<space>') switches to
toggle mode via GlobalHotKeys.

A single ThreadPoolExecutor(max_workers=1) serializes the post-release work so the
pynput listener thread never blocks on HTTP, and at most one paste is ever in flight.
"""
from __future__ import annotations

import logging
import threading
from concurrent.futures import ThreadPoolExecutor

from pynput import keyboard
from pynput.keyboard import Listener

from . import keys as keymod
from .paster import paste_text
from .polisher import polish
from .recorder import Recorder
from .transcriber import transcribe

log = logging.getLogger("echotalk.hotkey")

IDLE, RECORDING, PROCESSING = "IDLE", "RECORDING", "PROCESSING"


class PushToTalk:
    def __init__(self, cfg):
        self.cfg = cfg
        self.state = IDLE
        self.lock = threading.RLock()
        self.recorder: Recorder | None = None
        self.pool = ThreadPoolExecutor(max_workers=1)
        self.trigger = cfg.trigger_key
        self._listener = None
        self._ghk = None

    # ---------- hold-to-talk handlers ----------
    def on_press(self, key):
        if not keymod.key_matches(key, self.trigger):
            return
        with self.lock:
            if self.state == IDLE:
                self._start_recording()
            # RECORDING/PROCESSING + press: ignore (macOS key-down auto-repeat, or
            # the user re-pressed mid-processing — don't interrupt an in-flight paste).

    def on_release(self, key):
        if not keymod.key_matches(key, self.trigger):
            return
        with self.lock:
            if self.state == RECORDING and self.recorder is not None:
                wav = self.recorder.stop()
                self.state = PROCESSING
                self.pool.submit(self._process, wav)

    # ---------- shared internals ----------
    def _start_recording(self) -> None:
        try:
            self.recorder = Recorder()
            self.recorder.start()
            self.state = RECORDING
            log.info("recording started")
        except Exception as e:
            log.error("failed to start recording: %s", e)
            self.state = IDLE

    def _process(self, wav: bytes) -> None:
        try:
            raw = transcribe(wav, self.cfg.inference_url)
            if not raw:
                log.warning("empty transcript; nothing to paste")
                return
            log.info("transcript: %s", raw)
            final = raw
            if self.cfg.ai_enabled:
                final = polish(
                    raw,
                    self.cfg.llm_base_url,
                    model=self.cfg.polish.model,
                    system_prompt=self.cfg.polish.system_prompt,
                    api_key=self.cfg.llm_api_key,
                )
                if final != raw:
                    log.info("polished: %s", final)
            else:
                log.debug("AI disabled (ai_enabled=false) — pasting raw transcript")
            paste_text(
                final,
                settle_ms=self.cfg.paste_settle_ms,
                restore_ms=self.cfg.paste_restore_ms,
            )
        except Exception as e:
            log.error("processing failed: %s", e)
        finally:
            with self.lock:
                self.state = IDLE

    # ---------- toggle mode (chord trigger) ----------
    def _toggle(self):
        with self.lock:
            if self.state == IDLE:
                self._start_recording()
            elif self.state == RECORDING and self.recorder is not None:
                wav = self.recorder.stop()
                self.state = PROCESSING
                self.pool.submit(self._process, wav)

    # ---------- lifecycle ----------
    def start(self) -> None:
        if keymod.is_chord(self.trigger):
            self._ghk = keyboard.GlobalHotKeys({self.trigger: self._toggle})
            self._ghk.start()
            log.info("EchoTalk ready (toggle). Press %s to start/stop.", self.trigger)
        else:
            self._listener = Listener(on_press=self.on_press, on_release=self.on_release)
            self._listener.start()
            log.info("EchoTalk ready. Hold %s to dictate.", self.trigger)

    def join(self) -> None:
        if self._listener is not None:
            self._listener.join()
        elif self._ghk is not None:
            self._ghk.join()

    def stop(self) -> None:
        for h in (self._listener, self._ghk):
            if h is not None:
                h.stop()
