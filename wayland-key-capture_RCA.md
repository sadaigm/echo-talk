# RCA: Wayland key capture — daemon trigger did nothing

**Issue:** Running `echotalk` (daemon) on a Linux **Wayland** session, the trigger
(`<ctrl>+<space>`) did nothing — the daemon printed `ready` and then sat silent.
No error, no `[trigger]` log, no recording. Paste also failed to land (related —
see end).

**Status:** Fixed in beta v0.0.1 (Linux capture switched from `rdev` to `evdev`;
paste switched to `libei`/portal on Wayland).

---

## Symptom
```
$ ./echotalk
EchoTalk daemon ready. Trigger: Ctrl+Space. (Ctrl+C to quit)
^@^@^@^@^@        ← Ctrl+Space reached the terminal as NUL bytes, but NO [trigger] fired
```
With `--debug`, pressing keys produced **zero** `[key] press ...` lines — the
listener callback was never invoked.

## Investigation (ruled-out false leads)
1. **`input` group** — added the user to `input` (the design's evdev permission).
   Did **not** fix it. This was based on a wrong assumption that `rdev` read
   `/dev/input` (it does not — see root cause). The group is still required, but
   only for the *evdev* path, not for rdev.
2. **Stale terminal** — `usermod` only takes effect in new sessions; confirmed a
   fresh shell had `input`. Real, but not the cause of deafness.
3. **Old binary** — the extracted tarball predated the `--debug` diagnostics.
   Rebuilt; `--debug` then confirmed the listener itself was deaf.

## Root cause
**`rdev` 0.5.3 captures keys on Linux via the X11 `XRecord` extension, not via
`/dev/input`.** From `rdev-0.5.3/src/linux/listen.rs`:

```rust
use x11::xlib;
use x11::xrecord;
...
let dpy_control = xlib::XOpenDisplay(null());        // X11 display
XRecordCreateContext(... device_events KeyPress..MotionNotify ...);
XRecordEnableContext(dpy_control, context, record_callback, ...);
```

Under **Wayland there is no X server** (only XWayland, which does not route native
Wayland key events through XRecord). So:

- `XOpenDisplay` succeeds against XWayland → `listen()` returns `Ok` (no
  `MissingDisplayError`) — **silent success**.
- `XRecordEnableContext` runs but the callback is **never called** with key events
  → the daemon is deaf with no error.

This is exactly the "Wayland + global bare-modifier capture" gap the design doc
(§1, "What this design does NOT do") warned about. The keys themselves were
reaching the OS fine (the terminal echoed Ctrl+Space as `^@`); rdev simply never
saw them.

## Evidence
- `--debug` run: keys pressed, zero `[key]` lines (callback never fired).
- rdev source confirmed X11/XRecord implementation (no `/dev/input` reads).
- `/dev/input/event*` was independently readable (`cat /dev/input/event0` opened
  and blocked for events = access granted), proving the kernel input layer had
  the data — rdev just wasn't reading it.

## Exact fix
Replaced the **Linux** key-capture backend with the **`evdev`** crate, which reads
`/dev/input/event*` at the kernel level (below the compositor — works on X11
**and** Wayland). `rdev` is retained only for macOS/Windows.

Architecture (`src/hotkey.rs`):
- Capture backends feed a `(rdev::Key, press: bool)` channel:
  - **Linux:** `evdev::enumerate()` → filter devices whose `supported_keys()`
    includes `KEY_SPACE` → spawn one reader thread per keyboard, each looping
    `device.fetch_events()` and mapping `evdev::Key` → `rdev::Key` for the keys
    we care about (Space, Ctrl/Shift/Alt/Meta left+right).
  - **macOS/Windows:** `rdev::listen` callback → same channel.
- One **detector** thread runs the trigger state machine (chord toggle or
  single-key double-tap) over the channel and emits `Toggle` commands.
- One **worker** thread owns the recorder and runs transcribe → polish → paste.

`Cargo.toml`: added `evdev = "0.12"` under
`[target.'cfg(target_os = "linux")'.dependencies]`.

## Prerequisite (one-time, Linux)
evdev reads `/dev/input/event*`, which is `crw-rw---- root input` — so the user
must be in the `input` group:
```bash
sudo usermod -aG input $USER        # then log out/in (or `newgrp input`)
```
The daemon auto-detects a missing group at startup and prints a loud warning
(this `input`-group check is now correct — it gates evdev, not rdev).

## Verification
```
[evdev] listening on 2 keyboard device(s)
[key] press ControlLeft
[key] press Space
[trigger] chord
[engine] recording started
```

---

## Related: Wayland paste (same root-cause class)
After capture worked, transcribed text still didn't appear in a native Wayland
editor. **Same class of bug:** `enigo` (default `x11rb` backend) and `arboard`
both operate through X11, so synthetic `Ctrl+V` and the clipboard don't reach
native Wayland apps.

**Fix:** on Wayland (`WAYLAND_DISPLAY` set), paste via **enigo's `libei` backend**
through the XDG desktop portal (GNOME 46+). First paste shows a native "Allow
keyboard control?" consent dialog; the session is then reused. `wtype` was tried
first but is GNOME-incompatible (no virtual-keyboard protocol — see
[`wayland-paste_RCA.md`](wayland-paste_RCA.md)). `arboard`+`enigo` remain for
X11/macOS/Windows.

## Lesson
On Wayland, any crate that talks to the X server (rdev's XRecord, enigo's x11rb,
arboard's xclip) silently no-ops for native apps. Prefer kernel-level
(`/dev/input` via evdev) or the desktop portal (`libei`) tools, and fail loud
when the required backend is missing — silent `Ok` from a capture API was the
thing that made this hard to spot.
