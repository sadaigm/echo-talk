//! Push-to-talk daemon.
//!
//! Key capture is platform-specific (both backends feed a `(Key, press)` channel):
//!   - Linux:  `evdev` reads `/dev/input` directly (kernel level — works on X11
//!             AND Wayland, needs the `input` group). rdev's X11 XRecord path is
//!             deaf under Wayland, so we don't use it on Linux.
//!   - other:  `rdev` (macOS CGEventTap / Windows raw input).
//!
//! One detector thread runs the trigger state machine (chord toggle or single-key
//! double-tap) and emits Toggle commands; a worker thread owns the recorder and
//! runs transcribe -> polish -> paste.

use std::collections::HashSet;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
#[cfg(not(target_os = "linux"))]
use rdev::{listen, Event, EventType};
use rdev::Key;

use crate::config::Config;
use crate::paster::paste_text;
use crate::polisher::polish;
use crate::recorder::Recorder;
use crate::transcriber::transcribe;
use crate::trigger::{self, ModClass, Trigger};

const DOUBLE_TAP_MS: u64 = 300;

enum Cmd {
    Toggle,
}

pub fn run(cfg: Config, debug: bool) -> Result<()> {
    let trigger = trigger::parse(&cfg.trigger_key)?;

    #[cfg(target_os = "linux")]
    if !in_input_group() {
        eprintln!(
            "WARNING: your user is not in the 'input' group, so evdev cannot read /dev/input — \
             the trigger will do NOTHING. Fix (one-time): `sudo usermod -aG input $USER`, then \
             log out and back in."
        );
    }

    eprintln!(
        "EchoTalk daemon ready. Trigger: {}. (Ctrl+C to quit){}",
        describe(&trigger),
        if debug {
            "  [debug: logging every key event]"
        } else {
            ""
        }
    );

    let (evt_tx, evt_rx) = mpsc::channel::<(Key, bool)>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();

    // detector: key events -> toggle commands
    let det_trigger = trigger.clone();
    thread::spawn(move || detector(det_trigger, evt_rx, cmd_tx, debug));

    // worker: toggle commands -> record/transcribe/paste
    thread::spawn(move || worker(cfg, cmd_rx));

    // capture backend (blocks until the process is killed)
    capture(evt_tx)
}

/// Consume the key-event stream and emit a Toggle whenever the trigger fires.
fn detector(trigger: Trigger, rx: mpsc::Receiver<(Key, bool)>, tx: mpsc::Sender<Cmd>, debug: bool) {
    let log = |k: Key, press: bool| {
        if debug {
            eprintln!("[key] {} {k:?}", if press { "press" } else { "release" });
        }
    };

    match trigger {
        Trigger::DoubleTap(key) => {
            let mut last_press: Option<Instant> = None;
            let mut released = false;
            let mut other_key = false;
            for (k, press) in rx {
                log(k, press);
                if k != key {
                    if press {
                        other_key = true;
                    }
                    continue;
                }
                if press {
                    let is_double = last_press.is_some()
                        && released
                        && !other_key
                        && last_press.unwrap().elapsed() < Duration::from_millis(DOUBLE_TAP_MS);
                    if is_double {
                        eprintln!("[trigger] double-tap");
                        let _ = tx.send(Cmd::Toggle);
                        last_press = None;
                        released = false;
                        other_key = false;
                    } else {
                        last_press = Some(Instant::now());
                        released = false;
                        other_key = false;
                    }
                } else {
                    released = true;
                }
            }
        }
        Trigger::Chord { mods, main } => {
            let required: HashSet<ModClass> = mods.into_iter().collect();
            let mut held: HashSet<ModClass> = HashSet::new();
            let mut main_down = false;
            for (k, press) in rx {
                log(k, press);
                if let Some(m) = trigger::classify(&k) {
                    if press {
                        held.insert(m);
                    } else {
                        held.remove(&m);
                    }
                } else if k == main {
                    if press {
                        if !main_down && required.iter().all(|m| held.contains(m)) {
                            eprintln!("[trigger] chord");
                            let _ = tx.send(Cmd::Toggle);
                        }
                        main_down = true;
                    } else {
                        main_down = false;
                    }
                }
            }
        }
    }
}

// ---------------- capture backends ----------------

#[cfg(target_os = "linux")]
fn capture(evt_tx: mpsc::Sender<(Key, bool)>) -> Result<()> {
    let keyboards: Vec<evdev::Device> = evdev::enumerate()
        .filter(|(_, d)| {
            d.supported_keys()
                .map_or(false, |k| k.contains(evdev::Key::KEY_SPACE))
        })
        .map(|(_, d)| d)
        .collect();
    if keyboards.is_empty() {
        anyhow::bail!(
            "no keyboard devices found in /dev/input. Make sure your user is in the 'input' group."
        );
    }
    eprintln!("[evdev] listening on {} keyboard device(s)", keyboards.len());

    for dev in keyboards {
        let tx = evt_tx.clone();
        thread::spawn(move || {
            let mut dev = dev;
            loop {
                match dev.fetch_events() {
                    Ok(events) => {
                        for ev in events {
                            if let evdev::InputEventKind::Key(k) = ev.kind() {
                                let press = match ev.value() {
                                    1 => true,
                                    0 => false,
                                    _ => continue, // 2 = auto-repeat
                                };
                                if let Some(rk) = map_key(k) {
                                    let _ = tx.send((rk, press));
                                }
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[evdev] read error: {e}");
                        break;
                    }
                }
            }
        });
    }

    // The reader threads run for the lifetime of the process; block here so the
    // event channel stays open (Ctrl+C terminates the whole process).
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}

#[cfg(target_os = "linux")]
fn map_key(k: evdev::Key) -> Option<rdev::Key> {
    use evdev::Key as E;
    Some(match k {
        E::KEY_SPACE => rdev::Key::Space,
        E::KEY_LEFTCTRL => rdev::Key::ControlLeft,
        E::KEY_RIGHTCTRL => rdev::Key::ControlRight,
        E::KEY_LEFTSHIFT => rdev::Key::ShiftLeft,
        E::KEY_RIGHTSHIFT => rdev::Key::ShiftRight,
        E::KEY_LEFTALT => rdev::Key::Alt,
        E::KEY_RIGHTALT => rdev::Key::AltGr,
        E::KEY_LEFTMETA => rdev::Key::MetaLeft,
        E::KEY_RIGHTMETA => rdev::Key::MetaRight,
        _ => return None,
    })
}

#[cfg(not(target_os = "linux"))]
fn capture(evt_tx: mpsc::Sender<(Key, bool)>) -> Result<()> {
    let callback = move |event: Event| match event.event_type {
        EventType::KeyPress(k) => {
            let _ = evt_tx.send((k, true));
        }
        EventType::KeyRelease(k) => {
            let _ = evt_tx.send((k, false));
        }
        _ => {}
    };
    if let Err(e) = listen(callback) {
        anyhow::bail!("key listener failed: {e:?}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn in_input_group() -> bool {
    let out = std::process::Command::new("sh").args(["-c", "id -Gn"]).output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .split_whitespace()
            .any(|g| g == "input"),
        Err(_) => false,
    }
}

// ---------------- pipeline ----------------

fn worker(cfg: Config, rx: mpsc::Receiver<Cmd>) {
    let mut recording = false;
    let mut recorder: Option<Recorder> = None;

    for _ in rx {
        if !recording {
            match start(&mut recorder) {
                Ok(()) => {
                    recording = true;
                    eprintln!("[engine] recording started");
                }
                Err(e) => eprintln!("[engine] record start failed: {e}"),
            }
        } else {
            let wav = recorder
                .take()
                .and_then(|mut r| r.stop().ok())
                .unwrap_or_default();
            recording = false;
            eprintln!(
                "[engine] recording stopped ({}, transcribing…)",
                bytes(&wav)
            );
            let cfg = cfg.clone();
            thread::spawn(move || pipeline(&cfg, wav));
        }
    }
}

fn start(recorder: &mut Option<Recorder>) -> Result<()> {
    let mut r = Recorder::new()?;
    r.start()?;
    *recorder = Some(r);
    Ok(())
}

fn pipeline(cfg: &Config, wav: Vec<u8>) {
    let raw = match transcribe(&wav, &cfg.inference_url) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("[engine] transcribe failed: {e}");
            return;
        }
    };
    eprintln!("[engine] transcript: {raw:?}");
    if raw.is_empty() {
        eprintln!("[engine] empty transcript; nothing to paste");
        return;
    }

    let final_text = if cfg.ai_enabled {
        match polish(
            &raw,
            &cfg.llm_base_url,
            &cfg.polish.model,
            &cfg.polish.system_prompt,
            &cfg.llm_api_key,
        ) {
            Ok(p) => {
                eprintln!("[engine] polished: {p:?}");
                p
            }
            Err(e) => {
                eprintln!("[engine] polish failed, using raw: {e}");
                raw
            }
        }
    } else {
        raw
    };

    if let Err(e) = paste_text(&final_text, cfg.paste_settle_ms, cfg.paste_restore_ms) {
        eprintln!("[engine] paste failed: {e}");
    }
}

fn describe(t: &Trigger) -> String {
    match t {
        Trigger::DoubleTap(k) => format!("double-tap {k:?}"),
        Trigger::Chord { mods, main } => {
            let ms: Vec<&str> = mods
                .iter()
                .map(|m| match m {
                    ModClass::Ctrl => "Ctrl",
                    ModClass::Alt => "Alt",
                    ModClass::Shift => "Shift",
                    ModClass::Meta => "Cmd/Meta",
                })
                .collect();
            format!("{}+{main:?}", ms.join("+"))
        }
    }
}

fn bytes(wav: &[u8]) -> String {
    format!("{:.1} KB", wav.len() as f64 / 1024.0)
}
