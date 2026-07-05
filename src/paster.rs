//! Paste text at the cursor.
//!
//! Wayland: type the text via enigo's **libei** backend, which goes through the
//! XDG desktop portal. GNOME Mutter doesn't support the wlroots virtual-keyboard
//! protocol (so `wtype` can't work), and X11 synthetic input doesn't reach native
//! Wayland apps — libei/portal is the GNOME-blessed path. First paste shows a
//! native "Allow keyboard control?" dialog; the session is then reused.
//!
//! X11 / macOS / Windows: save clipboard -> set text -> Ctrl+V/Cmd+V -> restore
//! (arboard + enigo).

use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Result};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

pub fn paste_text(text: &str, settle_ms: u64, restore_ms: u64) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }
    if is_wayland() {
        paste_wayland(text)
    } else {
        paste_default(text, settle_ms, restore_ms)
    }
}

/// Persistent libei `Enigo` so the portal consent happens once per daemon run,
/// not on every dictation.
static ENIGO: OnceLock<Mutex<Option<Enigo>>> = OnceLock::new();

fn paste_wayland(text: &str) -> Result<()> {
    let lock = ENIGO.get_or_init(|| Mutex::new(None));
    let mut guard = lock
        .lock()
        .map_err(|e| anyhow!("enigo lock poisoned: {e}"))?;

    if guard.is_none() {
        // First paste: connect via the portal. GNOME shows the consent dialog
        // here; this call blocks until the user responds.
        let e = Enigo::new(&Settings::default()).map_err(|e| {
            anyhow!(
                "libei/portal connect failed: {e:?}. Approve the 'Allow keyboard control?' \
                 dialog if one appeared; on GNOME this needs version 46+."
            )
        })?;
        *guard = Some(e);
    }

    let enigo = guard.as_mut().expect("enigo was just initialized");
    enigo
        .text(text)
        .map_err(|e| anyhow!("libei type failed: {e:?}"))?;
    Ok(())
}

fn paste_default(text: &str, settle_ms: u64, restore_ms: u64) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    let saved = clipboard.get_text().ok();

    clipboard.set_text(text.to_string())?;
    thread::sleep(Duration::from_millis(settle_ms));

    let res = press_paste_combo();

    thread::sleep(Duration::from_millis(restore_ms));
    if let Some(prev) = saved {
        let _ = clipboard.set_text(prev);
    }
    res
}

fn press_paste_combo() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| anyhow!("enigo init: {e:?}"))?;
    let modifier = if cfg!(target_os = "macos") {
        Key::Meta
    } else {
        Key::Control
    };
    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| anyhow!("press modifier: {e:?}"))?;
    enigo
        .key(Key::Unicode('v'), Direction::Press)
        .map_err(|e| anyhow!("press v: {e:?}"))?;
    enigo
        .key(Key::Unicode('v'), Direction::Release)
        .map_err(|e| anyhow!("release v: {e:?}"))?;
    enigo
        .key(modifier, Direction::Release)
        .map_err(|e| anyhow!("release modifier: {e:?}"))?;
    Ok(())
}

fn is_wayland() -> bool {
    std::env::var("WAYLAND_DISPLAY").is_ok()
}
