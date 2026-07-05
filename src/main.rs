//! EchoTalk — push-to-talk dictation.
//!
//! Modes (see tauri_rust_design.md §Verification):
//!   echotalk --check        probe Whisper + LLM, print PASS/FAIL + latency
//!   echotalk --once 4       record 4s, transcribe (+polish), print (no paste)
//!   echotalk                daemon: double-tap Right-Ctrl -> record -> paste

mod config;
mod hotkey;
mod paster;
mod polisher;
mod recorder;
mod transcriber;
mod trigger;

use std::io::Write;
use std::time::{Duration, Instant};

use clap::Parser;

#[derive(Parser)]
#[command(name = "echotalk", version, about = "Push-to-talk dictation -> Whisper -> paste")]
struct Cli {
    /// Probe Whisper /inference + LLM, print PASS/FAIL + latency.
    #[arg(long)]
    check: bool,

    /// Record N seconds, transcribe (+polish), print. No paste.
    #[arg(long, value_name = "SECONDS")]
    once: Option<f64>,

    /// Paste TEXT at the cursor (diagnostic: tests clipboard + synthetic input).
    #[arg(long, value_name = "TEXT")]
    paste: Option<String>,

    /// Log every key event the listener sees (diagnose trigger capture).
    #[arg(long)]
    debug: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cfg = config::load()?;

    if cli.check {
        return run_check(&cfg);
    }
    if let Some(secs) = cli.once {
        return run_once(&cfg, secs);
    }
    if let Some(text) = cli.paste {
        return run_paste(&cfg, text);
    }
    hotkey::run(cfg, cli.debug)
}

/// Minimal RIFF/WAVE PCM header + `ms` of 16kHz mono silence. Used by --check
/// so the Whisper probe returns instantly without an actual recording.
fn silence_wav(ms: u32) -> Vec<u8> {
    let rate: u32 = 16_000;
    let data_len = rate * ms / 1000 * 2; // 16-bit (2 bytes) mono
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 2).to_le_bytes()); // byte rate
    b.extend_from_slice(&2u16.to_le_bytes()); // block align
    b.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    b.resize(44 + data_len as usize, 0);
    b
}

fn root_cause(e: &anyhow::Error) -> String {
    e.chain()
        .last()
        .map(|c| c.to_string())
        .unwrap_or_else(|| e.to_string())
}

fn run_check(cfg: &config::Config) -> anyhow::Result<()> {
    println!("Config : inference={}", cfg.inference_url);
    println!(
        "         llm      ={}  (api key {})",
        cfg.llm_base_url,
        if cfg.llm_api_key.is_empty() { "none" } else { "set" }
    );
    println!(
        "         trigger  ={}  ai={} ({})",
        cfg.trigger_key, cfg.ai_enabled, cfg.polish.model
    );
    println!("{}", "-".repeat(60));

    // 1. Whisper /inference — send 100ms of silence so it returns quickly.
    let wav = silence_wav(100);
    let t0 = Instant::now();
    match transcriber::transcribe(&wav, &cfg.inference_url) {
        Ok(_) => println!(
            "  whisper /inference ...... PASS  ({:.2}s)",
            t0.elapsed().as_secs_f64()
        ),
        Err(e) => println!("  whisper /inference ...... FAIL  ({})", root_cause(&e)),
    }

    // 2. LLM /v1/models (OpenAI-compatible).
    let url = format!("{}/v1/models", cfg.llm_base_url.trim_end_matches('/'));
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let mut req = client.get(&url);
    if !cfg.llm_api_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", cfg.llm_api_key));
    }
    let t0 = Instant::now();
    match req.send() {
        Ok(r) => {
            let st = r.status();
            if st.is_success() {
                let json: serde_json::Value = r.json().unwrap_or_default();
                let names: Vec<String> = json
                    .get("data")
                    .and_then(|d| d.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                let shown: Vec<&str> = names.iter().take(12).map(String::as_str).collect();
                println!(
                    "  LLM /v1/models .......... PASS  ({:.2}s)  models: {:?}",
                    t0.elapsed().as_secs_f64(),
                    shown
                );
            } else {
                println!("  LLM /v1/models .......... FAIL  (HTTP {})", st);
            }
        }
        Err(e) => {
            println!("  LLM /v1/models .......... FAIL  ({e})");
            println!("    The LLM endpoint isn't reachable. For local ollama on the Jetson, run it");
            println!("    with OLLAMA_HOST=0.0.0.0:11434 and open the firewall. Polish falls back to raw.");
        }
    }
    Ok(())
}

fn run_once(cfg: &config::Config, secs: f64) -> anyhow::Result<()> {
    print!("[recording {secs:.1}s — speak now!]  ");
    let _ = std::io::stdout().flush();

    let mut rec = recorder::Recorder::new()?;
    let wav = rec.record_for(secs)?;

    println!("[stopped — transcribing]");
    let raw = transcriber::transcribe(&wav, &cfg.inference_url)?;
    println!("transcript : {raw:?}");

    if cfg.ai_enabled && !raw.is_empty() {
        match polisher::polish(
            &raw,
            &cfg.llm_base_url,
            &cfg.polish.model,
            &cfg.polish.system_prompt,
            &cfg.llm_api_key,
        ) {
            Ok(p) => println!("polished   : {p:?}"),
            Err(e) => println!("polished   : (LLM error, using raw) {e}"),
        }
    } else if !cfg.ai_enabled {
        println!("(AI disabled — transcript only)");
    }
    println!("(not pasted — --once is a dry run)");
    Ok(())
}

fn run_paste(cfg: &config::Config, text: String) -> anyhow::Result<()> {
    paster::paste_text(&text, cfg.paste_settle_ms, cfg.paste_restore_ms)?;
    println!("pasted: {text:?}");
    Ok(())
}
