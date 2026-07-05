# RCA: Wayland paste — transcribed text didn't appear at the cursor

**Issue:** After recording + transcription succeeded (logs showed
`transcript:`/`polished:`), the text was **not inserted** into the focused
editor.

**Status:** Fixed in beta v0.0.1 — on Wayland, paste now types the text via
**enigo's `libei` backend** through the XDG desktop portal (native first-run
consent). `arboard`+`enigo` retained for X11/macOS/Windows.

---

## Symptom
```
[engine] transcript: "Hello. Hello."
[engine] polished: "..."
[engine] paste failed: ...        ← or silent: nothing inserted, no error
```
The engine completed, but the editor cursor stayed empty. An earlier
`echotalk --paste "hello"` had returned exit 0 (no error) yet pasted nothing —
misleading, because the API calls "succeeded" against the wrong input stack.

## Root cause (initial)
The paste path used **`arboard` (clipboard) + `enigo` (synthetic Ctrl+V)**, and on
Linux both route through **X11**:

- `enigo`'s default Linux backend is **`x11rb`** — injects keystrokes via X11
  `XTEST`.
- `arboard` shells out to `xclip`/`xsel` (X11 clipboard).

Under Wayland, native apps don't read the X11 clipboard and don't receive X11
`XTEST` keystrokes. So `set_text` + `Ctrl+V` targeted XWayland/X11 and the native
editor saw **neither** — a silent no-op (no error, because the X11 calls
themselves succeeded). Same root-cause class as the key-capture bug
([`wayland-key-capture_RCA.md`](wayland-key-capture_RCA.md)): a crate that talks
to the X server silently fails for native Wayland apps.

## Fix attempt 1 — `wtype` (FAILED on GNOME)
First tried typing the text directly with
[`wtype`](https://github.com/atx/wtype) (MIT-licensed). It failed:

```
$ wtype "x"
Compositor does not support the virtual keyboard protocol   (exit 1)
```

`wtype` uses the wlroots **`zwp_virtual_keyboard_manager_v1`** protocol, which
**GNOME Mutter does not implement** (nor does KDE Plasma). So `wtype` only works
on wlroots compositors (Sway, Hyprland, Wayfire, …) — **not on the target GNOME
desktop**. This is a deliberate GNOME restriction on synthetic keyboard input,
not a bug we can fix.

Other considered alternatives:
- **Bundle `wtype`** — moot on GNOME (the protocol is missing, not the binary).
- **`ydotool`** (`/dev/uinput`) — works on GNOME, but needs install + `ydotoold`
  daemon + uinput access (more friction than the portal).
- **Clipboard + manual Ctrl+V** — works everywhere, zero deps, but defeats the
  hands-free UX.

## Exact fix (final) — libei via the XDG desktop portal
On Wayland, paste via **enigo's `libei` backend**, which goes through the XDG
desktop portal (`RemoteDesktop`/libei). GNOME 46+ implements this; the first
paste shows a **native "Allow keyboard control?" consent dialog**, then the
portal exposes an emulated-input session that types into the focused field.

`src/paster.rs`:
- `enigo` forced to **libei-only** on Linux
  (`default-features = false, features = ["libei_tokio"]`) so a failed portal
  connection fails **loud** (no silent X11 fallback).
- The `Enigo` is held persistently (`OnceLock<Mutex<Option<Enigo>>>`) so the
  consent dialog appears **once per daemon run**, not on every dictation.
- `paste_wayland` calls `enigo.text(text)`; `paste_default` (arboard + enigo)
  remains for X11/macOS/Windows.

enigo's libei runs an internal tokio runtime (`block_on`), so the app stays
synchronous. enigo tries libei first, then x11 — so libei handles Wayland while
x11 handles an X11 session.

## Prerequisite
- A desktop with libei in the compositor: **GNOME 46+ / KDE Plasma 6+**
  (Ubuntu 24.04 LTS, Debian 13). `xdg-desktop-portal-gnome` + `libei` ship with
  the distro — **no extra install**. Not available on GNOME < 46 (Ubuntu 22.04,
  Debian 12).
- Keep the **editor focused** while dictating — libei types into whatever has
  focus.

## Verification (confirmed)
GNOME 46 (Ubuntu 24.04) — on first dictation the "Allow keyboard control?" dialog
appeared, was approved, and the polished transcript typed into the focused
editor. Subsequent dictations reused the session (no re-prompt). ✅

## Lesson
GNOME Wayland deliberately blocks synthetic keyboard input: no wlroots
virtual-keyboard protocol (so `wtype` is out), and X11 `XTEST`/clipboard don't
reach native apps (so `enigo`-x11rb / `arboard` are out). The GNOME-blessed path
is **libei through the desktop portal** — no per-client install (the portal ships
with the desktop), at the cost of a one-time native consent dialog. General
lesson: on Wayland, prefer the kernel layer (`evdev` for capture) or the desktop
portal (`libei` for input) over X11-era tooling, and make missing-backend
failures loud.
