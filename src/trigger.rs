//! Parse `config.trigger_key` into a concrete rdev trigger.
//!
//! Two modes (mirrors the Python POC's dual mode):
//!   chord  "<ctrl>+<space>"  hold modifiers + press main key => toggle
//!   single "ctrl_r"          double-tap that key within 300ms
//!
//! A chord is any trigger containing `+`; everything else is a single key.

use anyhow::{bail, Result};
use rdev::Key;

#[derive(Debug, Clone)]
pub enum Trigger {
    DoubleTap(Key),
    Chord { mods: Vec<ModClass>, main: Key },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModClass {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

/// Categorize a held rdev key into a modifier class (if it is one).
pub fn classify(key: &Key) -> Option<ModClass> {
    match key {
        Key::ControlLeft | Key::ControlRight => Some(ModClass::Ctrl),
        Key::Alt | Key::AltGr => Some(ModClass::Alt),
        Key::ShiftLeft | Key::ShiftRight => Some(ModClass::Shift),
        Key::MetaLeft | Key::MetaRight => Some(ModClass::Meta),
        _ => None,
    }
}

pub fn parse(raw: &str) -> Result<Trigger> {
    let s = raw.trim();
    let s = if s.is_empty() { default_token() } else { s };

    if s.contains('+') {
        let parts: Vec<&str> = s.split('+').collect();
        if parts.len() < 2 {
            bail!("chord trigger needs a modifier and a key, got: '{s}'");
        }
        let (mod_parts, main_part) = parts.split_at(parts.len() - 1);
        let mods = mod_parts
            .iter()
            .map(|p| ModClass::from_token(&norm(p)))
            .collect::<Result<Vec<_>>>()?;
        let main = key_from_token(main_part[0])?;
        Ok(Trigger::Chord { mods, main })
    } else {
        Ok(Trigger::DoubleTap(single_key(s)?))
    }
}

fn default_token() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd_r"
    } else {
        "ctrl_r"
    }
}

/// trim + strip `<>` + lowercase
fn norm(s: &str) -> String {
    s.trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_lowercase()
}

fn single_key(s: &str) -> Result<Key> {
    match norm(s).as_str() {
        "ctrl_r" | "control_r" => Ok(Key::ControlRight),
        "ctrl_l" | "control_l" => Ok(Key::ControlLeft),
        "cmd_r" | "command_r" | "super_r" | "win_r" | "meta_r" => Ok(Key::MetaRight),
        "cmd_l" | "command_l" | "super_l" | "win_l" | "meta_l" => Ok(Key::MetaLeft),
        "shift_r" => Ok(Key::ShiftRight),
        "shift_l" => Ok(Key::ShiftLeft),
        "alt" | "alt_l" | "alt_r" | "option" => Ok(Key::Alt),
        _ => key_from_token(s),
    }
}

fn key_from_token(s: &str) -> Result<Key> {
    match norm(s).as_str() {
        "space" | "spc" => Ok(Key::Space),
        "enter" | "return" | "ret" => Ok(Key::Return),
        "tab" => Ok(Key::Tab),
        "esc" | "escape" => Ok(Key::Escape),
        "backspace" | "bs" => Ok(Key::Backspace),
        "del" | "delete" => Ok(Key::Delete),
        other => {
            if let Some(n) = other.strip_prefix('f') {
                if let Ok(n) = n.parse::<u32>() {
                    if (1..=12).contains(&n) {
                        return Ok(fkey(n));
                    }
                }
            }
            bail!(
                "unsupported key token '{s}' in trigger. Supported: space, enter, tab, esc, \
                 backspace, delete, f1-f12, or a modifier like ctrl_r / cmd_r."
            )
        }
    }
}

fn fkey(n: u32) -> Key {
    match n {
        1 => Key::F1,
        2 => Key::F2,
        3 => Key::F3,
        4 => Key::F4,
        5 => Key::F5,
        6 => Key::F6,
        7 => Key::F7,
        8 => Key::F8,
        9 => Key::F9,
        10 => Key::F10,
        11 => Key::F11,
        _ => Key::F12,
    }
}

impl ModClass {
    fn from_token(s: &str) -> Result<ModClass> {
        Ok(match s {
            "ctrl" | "control" => ModClass::Ctrl,
            "alt" | "option" | "opt" => ModClass::Alt,
            "shift" => ModClass::Shift,
            "cmd" | "command" | "super" | "win" | "windows" | "meta" => ModClass::Meta,
            other => bail!("unknown modifier '{other}' in trigger"),
        })
    }
}
