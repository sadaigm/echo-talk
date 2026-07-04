"""EchoTalk entry point: `python -m echotalk`."""
from __future__ import annotations

import argparse
import logging
import os
import signal
import sys

from .config import CONFIG_PATH, PID_PATH, load_config


def _write_pid() -> None:
    try:
        PID_PATH.write_text(str(os.getpid()), encoding="utf-8")
    except Exception:
        pass


def _stop_running() -> None:
    if not PID_PATH.exists():
        print("no PID file — nothing to stop. Use `killall EchoTalk` or pkill.")
        return
    try:
        pid = int(PID_PATH.read_text(encoding="utf-8").strip())
    except ValueError:
        pid = None
    if pid:
        try:
            os.kill(pid, signal.SIGTERM)
            print(f"sent SIGTERM to pid {pid}")
        except ProcessLookupError:
            print("process not running (stale pidfile)")
        except Exception as e:
            print(f"could not stop: {e}")
    try:
        PID_PATH.unlink()
    except Exception:
        pass


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        prog="echotalk",
        description="EchoTalk push-to-talk dictation.",
    )
    parser.add_argument("--check", action="store_true",
                        help="probe whisper + ollama reachability, then exit")
    parser.add_argument("--once", type=float, metavar="SECONDS",
                        help="record N seconds, transcribe + polish, print (no paste)")
    parser.add_argument("--test-hotkey", action="store_true",
                        help="log trigger press/release, no recording")
    parser.add_argument("--stop", action="store_true",
                        help="stop a running background instance")
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)

    logging.basicConfig(
        level=logging.DEBUG if args.verbose else logging.INFO,
        format="%(asctime)s %(name)s %(levelname)s %(message)s",
    )

    if args.stop:
        _stop_running()
        return 0

    cfg = load_config()

    if args.check:
        from .cli import cmd_check
        cmd_check(cfg)
        return 0
    if args.once is not None:
        from .cli import cmd_once
        cmd_once(cfg, args.once)
        return 0
    if args.test_hotkey:
        from .cli import cmd_test_hotkey
        cmd_test_hotkey(cfg)
        return 0

    # default: run the daemon
    from .hotkey import PushToTalk

    _write_pid()
    print(f"EchoTalk running. Config: {CONFIG_PATH}")
    print(f"Hold '{cfg.trigger_key}' to dictate. Ctrl+C to quit (or: python -m echotalk --stop).")
    ptt = PushToTalk(cfg)
    ptt.start()
    try:
        ptt.join()
    except KeyboardInterrupt:
        print("\nbye")
    finally:
        ptt.stop()
        try:
            PID_PATH.unlink()
        except Exception:
            pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
