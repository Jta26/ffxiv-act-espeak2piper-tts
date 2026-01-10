// src/main.rs
use std::env;
use std::fs::{ File };
use std::io::{ self, BufWriter, Write};
use std::path::Path;
use std::process::{ Command, Stdio };
use std::time::{ Instant };

const DEFAULT_MODEL_NAME: &str = "en_US-amy-medium";
const DEFAULT_VOLUME_MAX: u32 = 65536;
const DEFAULT_SPEED: u32 = 160;

fn main() -> io::Result<()> {
    let start = Instant::now();

    let log_path = match dirs::home_dir() {
        Some(home) => home.join("piper-act-tts.log"),
        None => Path::new("/tmp").join("piper-act-tts.log"),
    };

    let mut log_file = BufWriter::new(
        File::options()
            .create(true)
            .append(true)
            .open(&log_path)
            .unwrap_or_else(|_| File::options().append(true).open("/dev/null").unwrap()),
    );

    let mut log = |msg: &str| {
        let _ = writeln!(io::stderr(), "{}", msg);
        let _ = writeln!(log_file, "{}", msg);
    };

    log("========================================");
    log(&format!("Piper ACT Wrapper started at {:?}", start));
    log(&format!("Command: {:?}", env::args().collect::<Vec<_>>()));

    // Very basic argument parsing (espeak-like subset we actually use)
    let mut amplitude: u32 = 100;
    let mut gap: u32 = 10;
    let mut speed: u32 = DEFAULT_SPEED;
    let mut text_parts = Vec::new();

    let args: Vec<String> = env::args().skip(1).collect();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg.starts_with('-') && arg.len() == 2 {
            match arg.as_bytes()[1] as char {
                'a' => {
                    i += 1;
                    if i < args.len() {
                        amplitude = args[i].parse().unwrap_or(100);
                    }
                }
                'g' => {
                    i += 1;
                    if i < args.len() {
                        gap = args[i].parse().unwrap_or(10);
                    }
                }
                's' => {
                    i += 1;
                    if i < args.len() {
                        speed = args[i].parse().unwrap_or(DEFAULT_SPEED);
                    }
                }
                'p' | 'v' => {
                    // ignored for now, just skip value if present
                    i += 1;
                }
                _ => {
                    text_parts.push(arg.clone());
                }
            }
        } else {
            text_parts.push(arg.clone());
        }
        i += 1;
    }

    let text = text_parts.join(" ").trim().to_string();
    if text.is_empty() {
        log("No text provided. Exiting.");
        return Ok(());
    }

    // Special ACT test string
    let final_text = if text == "Config Value: AoE" {
        "A-O-E".to_string()
    } else {
        text.clone()
    };

    // ── Paths ──────────────────────────────────────────────────────────────
    let home = env::var("HOME").unwrap_or_default();
    let piper_dir = if home.is_empty() {
        Path::new("/tmp").to_path_buf()
    } else {
        Path::new(&home).join("tools/piper")
    };

    if !piper_dir.is_dir() {
        log(&format!("ERROR: Piper directory not found: {}", piper_dir.display()));
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Piper directory missing",
        ));
    }

    let model_path = piper_dir.join(format!("{}.onnx", DEFAULT_MODEL_NAME));
    let config_path = piper_dir.join(format!("{}.onnx.json", DEFAULT_MODEL_NAME));

    log(&format!("Model path:  {}", model_path.display()));
    log(&format!("Config path: {}", config_path.display()));

    if !model_path.is_file() || !config_path.is_file() {
        log("ERROR: Model or config file missing!");
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Model/config file(s) not found",
        ));
    }

    // ── Calculations ───────────────────────────────────────────────────────
    let length_scale = (DEFAULT_SPEED as f64 / speed.max(30) as f64).clamp(0.3, 3.0);
    let sentence_silence = (gap as f64 / 1000.0).clamp(0.0, 2.0);
    let volume = ((amplitude as f64 / 100.0) * DEFAULT_VOLUME_MAX as f64)
        .clamp(0.0, DEFAULT_VOLUME_MAX as f64) as u32;

    log(&format!(
        "Parameters: length_scale={:.3}, sentence_silence={:.3}s, volume={}/{}",
        length_scale, sentence_silence, volume, DEFAULT_VOLUME_MAX
    ));

    // Try to kill previous instances (best effort)
    let _ = Command::new("pkill").arg("-x").arg("piper").status();
    let _ = Command::new("pkill").arg("-x").arg("paplay").status();
    log("Sent SIGTERM to previous piper/paplay instances (if any)");

    // Change working directory (very important!)
    if let Err(e) = env::set_current_dir(&piper_dir) {
        log(&format!("ERROR: Failed to cd to piper directory: {}", e));
        return Err(e);
    }
    log(&format!("Working directory changed to: {}", piper_dir.display()));

    // ── Launch piper → paplay pipeline ─────────────────────────────────────
    log("Starting synthesis + playback...");

    let mut piper = Command::new("./piper")
        .arg("--model")
        .arg(format!("./{}.onnx", DEFAULT_MODEL_NAME))
        .arg("--config")
        .arg(format!("./{}.onnx.json", DEFAULT_MODEL_NAME))
        .arg("--output_raw")
        .arg("--length_scale")
        .arg(format!("{:.3}", length_scale))
        .arg("--sentence_silence")
        .arg(format!("{:.3}", sentence_silence))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;

    // Feed text to piper
    if let Some(mut stdin) = piper.stdin.take() {
        let _ = stdin.write_all(final_text.as_bytes());
    }

    // Launch paplay reading from piper's stdout
    let _paplay = Command::new("paplay")
        .arg("--raw")
        .arg("--rate=22050")
        .arg("--format=s16le")
        .arg("--channels=1")
        .arg(format!("--volume={}", volume))
        .stdin(Stdio::from(piper.stdout.take().expect("No stdout from piper")))
        .spawn()?;

    log("Playback launched in background (piper → paplay pipeline)");
    log(&format!(
        "Wrapper finished in {:.2}s",
        start.elapsed().as_secs_f64()
    ));
    log("========================================");

    Ok(())
}

// Very simple fallback home_dir implementation (no external crate)
mod dirs {
    use std::path::PathBuf;
    pub fn home_dir() -> Option<PathBuf> {
        std::env::var("HOME").ok().map(PathBuf::from)
    }
}