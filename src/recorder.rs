//! Microphone recording via the OS's native CLI recorder.
//!
//! Linux: `arecord` (alsa-utils). macOS: sox `rec`, else `ffmpeg` (avfoundation).
//! Output is 16kHz / mono / 16-bit PCM WAV — exactly what Whisper /inference
//! expects. Recording is stopped via SIGINT (arecord writes a valid header on
//! interrupt), with a SIGKILL fallback after 2s.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};

const SAMPLE_RATE: u32 = 16_000;

fn which(cmd: &str) -> Option<PathBuf> {
    let out = Command::new("sh")
        .args(["-c", &format!("command -v {cmd}")])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

fn have(cmd: &str) -> bool {
    which(cmd).is_some()
}

fn build_command(out_path: &str) -> Result<Vec<String>> {
    if cfg!(target_os = "macos") {
        if have("rec") {
            return Ok(vec![
                "rec".into(), "-q".into(), "-b".into(), "16".into(),
                "-r".into(), SAMPLE_RATE.to_string(), "-c".into(), "1".into(),
                out_path.into(), "trim".into(), "0".into(), "3600".into(),
            ]);
        }
        if have("ffmpeg") {
            return Ok(vec![
                "ffmpeg".into(), "-hide_banner".into(), "-loglevel".into(), "error".into(),
                "-f".into(), "avfoundation".into(), "-i".into(), ":0".into(),
                "-ar".into(), SAMPLE_RATE.to_string(), "-ac".into(), "1".into(),
                "-sample_fmt".into(), "s16".into(), out_path.into(),
            ]);
        }
        return Err(anyhow!(
            "macOS needs a recorder: install sox (`brew install sox`) or ffmpeg."
        ));
    }
    // Linux (and other unices): arecord.
    if !have("arecord") {
        return Err(anyhow!("Linux needs `arecord` (install alsa-utils)."));
    }
    Ok(vec![
        "arecord".into(), "-q".into(), "-D".into(), "default".into(),
        "-f".into(), "S16_LE".into(), "-r".into(), SAMPLE_RATE.to_string(),
        "-c".into(), "1".into(), out_path.into(),
    ])
}

pub struct Recorder {
    child: Option<Child>,
    path: PathBuf,
}

impl Recorder {
    pub fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("echotalk_{}.wav", std::process::id()));
        Ok(Self { child: None, path })
    }

    pub fn start(&mut self) -> Result<()> {
        let args = build_command(self.path.to_str().expect("temp path is utf8"))?;
        let (prog, rest) = args.split_first().expect("non-empty command");
        let child = Command::new(prog)
            .args(rest)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        self.child = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) -> Result<Vec<u8>> {
        let mut child = match self.child.take() {
            Some(c) => c,
            None => return Ok(Vec::new()),
        };

        #[cfg(unix)]
        {
            use nix::sys::signal::{kill, Signal};
            use nix::unistd::Pid;
            let _ = kill(Pid::from_raw(child.id() as i32), Signal::SIGINT);
        }

        // Wait up to 2s for graceful finalize, then force-kill.
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if child.try_wait()?.is_some() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        let data = std::fs::read(&self.path).unwrap_or_default();
        let _ = std::fs::remove_file(&self.path);
        Ok(data)
    }

    pub fn record_for(&mut self, secs: f64) -> Result<Vec<u8>> {
        self.start()?;
        thread::sleep(Duration::from_secs_f64(secs));
        self.stop()
    }
}
