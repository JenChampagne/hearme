mod clipboard;
mod notify;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use clap::{Parser, Subcommand};

use hearme_core::audio::Recorder;
use hearme_core::config::Config;
use hearme_core::correct::Corrector;
use hearme_core::models::ModelManager;
use hearme_core::recordings;
use hearme_core::state::{self, State};
use hearme_core::transcribe::Transcriber;
use hearme_core::Result;

#[derive(Parser)]
#[command(name = "hearme", version, about = "Voice to text")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Whisper model name or path (overrides config)
    #[arg(long, short)]
    model: Option<String>,

    /// Output raw transcription without LLM correction
    #[arg(long)]
    raw: bool,

    /// Correction context name (e.g. "technical")
    #[arg(long, short = 'x')]
    context: Option<String>,

    /// Don't copy result to clipboard
    #[arg(long)]
    no_clipboard: bool,

    /// Suppress stdout output and notifications
    #[arg(long, short)]
    quiet: bool,

    /// Show engine logs on stderr (whisper model loading, decoding, etc.)
    #[arg(long, short)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Start recording (error if already recording)
    Record,
    /// Stop recording (error if not recording)
    Stop,
    /// Show current recording status
    Status,
    /// Manage whisper models
    Model {
        #[command(subcommand)]
        action: ModelAction,
    },
    /// Interactive setup wizard
    Setup,
    /// Internal: background recording daemon (not for direct use)
    #[command(hide = true)]
    Daemon {
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Subcommand)]
enum ModelAction {
    /// List available and downloaded models
    List,
    /// Download a model by name
    Download {
        /// Model name (e.g. "base.en", "small", "medium.en")
        name: String,
    },
}

fn main() {
    let cli = Cli::parse();
    setup_logging(cli.verbose);
    hearme_core::init_engine_logging();

    if let Err(e) = run(cli) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn setup_logging(verbose: bool) {
    let default_filter = if verbose {
        // Show everything including whisper engine internals
        "info"
    } else {
        // Only warnings from our code; whisper C logs suppressed
        "hearme=warn,hearme_core=warn"
    };

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default_filter))
        .init();
}

fn run(cli: Cli) -> Result<()> {
    let mut config = Config::load()?;

    // CLI --model overrides config file
    if let Some(ref model) = cli.model {
        config.transcribe.model = model.clone();
    }

    match cli.command {
        Some(Command::Record) => cmd_record(&cli, &config),
        Some(Command::Stop) => cmd_stop(&cli, &config),
        Some(Command::Status) => cmd_status(),
        Some(Command::Model { action }) => cmd_model(action),
        Some(Command::Setup) => cmd_setup(&config),
        Some(Command::Daemon { output }) => cmd_daemon(&output),
        None => cmd_toggle(&cli, &config),
    }
}

// --- Toggle (default) ---

fn cmd_toggle(cli: &Cli, config: &Config) -> Result<()> {
    match State::load()? {
        Some(state) if !state.is_stale() => stop_and_process(cli, config, &state),
        Some(_stale) => {
            eprintln!("warning: stale recording state, clearing");
            State::clear()?;
            spawn_recording(cli, config)
        }
        None => spawn_recording(cli, config),
    }
}

// --- Explicit subcommands ---

fn cmd_record(cli: &Cli, config: &Config) -> Result<()> {
    if let Some(state) = State::load()? {
        if !state.is_stale() {
            return Err(format!(
                "already recording (PID {}, started {}). Run `hearme stop` first.",
                state.pid,
                state.started.format("%H:%M:%S")
            )
            .into());
        }
        eprintln!("warning: stale recording state, clearing");
        State::clear()?;
    }
    spawn_recording(cli, config)
}

fn cmd_stop(cli: &Cli, config: &Config) -> Result<()> {
    match State::load()? {
        Some(state) if !state.is_stale() => stop_and_process(cli, config, &state),
        Some(_) => {
            State::clear()?;
            Err("no active recording (stale state cleared)".into())
        }
        None => Err("not currently recording".into()),
    }
}

fn cmd_status() -> Result<()> {
    match State::load()? {
        Some(state) if !state.is_stale() => {
            let elapsed = chrono::Utc::now() - state.started;
            eprintln!(
                "recording in progress\n  PID: {}\n  started: {}\n  elapsed: {}s\n  file: {}",
                state.pid,
                state.started.format("%H:%M:%S"),
                elapsed.num_seconds(),
                state.recording_path.display()
            );
        }
        Some(_) => {
            State::clear()?;
            eprintln!("not recording (stale state cleared)");
        }
        None => {
            eprintln!("not recording");
        }
    }
    Ok(())
}

fn cmd_model(action: ModelAction) -> Result<()> {
    let manager = ModelManager::new(Config::models_dir());

    match action {
        ModelAction::List => {
            eprintln!("models directory: {}\n", Config::models_dir().display());
            for (info, downloaded) in manager.list_available() {
                let marker = if downloaded { " *" } else { "" };
                eprintln!("  {}{}", info, marker);
            }
            eprintln!("\n  * = downloaded");
        }
        ModelAction::Download { name } => {
            manager.download(&name)?;
        }
    }
    Ok(())
}

fn cmd_setup(config: &Config) -> Result<()> {
    eprintln!("=== hearme setup ===\n");

    let manager = ModelManager::new(Config::models_dir());
    let downloaded: Vec<_> = manager
        .list_available()
        .into_iter()
        .filter(|(_, d)| *d)
        .collect();

    if downloaded.is_empty() {
        eprintln!("No models downloaded.");
        eprintln!("  Recommended: hearme model download base.en");
        eprintln!("  For better quality: hearme model download small.en\n");
    } else {
        eprintln!("Downloaded models:");
        for (info, _) in &downloaded {
            eprintln!("  {}", info);
        }
        eprintln!();
    }

    if Corrector::detect(&config.correct).is_some() {
        eprintln!("LLM correction backend: detected");
    } else {
        eprintln!("LLM correction backend: not found");
        eprintln!("  For text correction, install ollama (port 11434)");
        eprintln!("  or LM Studio (port 1234), then pull a small model.\n");
    }

    let config_path = Config::config_path();
    if config_path.exists() {
        eprintln!("Config file: {}", config_path.display());
    } else {
        eprintln!("Config file: {} (not created yet)", config_path.display());
        eprintln!("  hearme works with defaults. Create this file to customize.\n");

        let default_toml = toml::to_string_pretty(&Config::default())
            .unwrap_or_else(|_| "(failed to serialize)".into());
        eprintln!("  Default config:\n");
        for line in default_toml.lines() {
            eprintln!("    {line}");
        }
    }

    eprintln!("\nDirectories:");
    eprintln!("  models:     {}", Config::models_dir().display());
    eprintln!("  recordings: {}", config.recordings_dir().display());
    eprintln!("  state:      {}", State::state_path().display());

    Ok(())
}

// --- Background recording daemon (internal) ---

fn cmd_daemon(output: &Path) -> Result<()> {
    let recorder = Recorder::new();
    let shutdown = recorder.shutdown_flag();

    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&shutdown))?;
    #[cfg(unix)]
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&shutdown))?;

    recorder.record(output)?;
    Ok(())
}

// --- Core flows ---

/// Spawn a background recording daemon. Returns immediately.
fn spawn_recording(cli: &Cli, config: &Config) -> Result<()> {
    let recordings_dir = config.recordings_dir();
    std::fs::create_dir_all(&recordings_dir)?;

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let output = recordings_dir.join(format!("rec-{ts}.wav"));

    let pid = spawn_daemon(&output)?;

    // Brief startup check: if the daemon dies immediately, something is wrong
    std::thread::sleep(Duration::from_millis(300));
    if !state::is_process_alive(pid) {
        return Err("recorder failed to start (check audio device)".into());
    }

    let state = State {
        pid,
        started: chrono::Utc::now(),
        recording_path: output,
    };
    state.save()?;

    if config.notifications.enabled && !cli.quiet {
        notify::recording_started();
    }

    eprintln!("recording (PID {pid})");
    Ok(())
}

/// Stop a running recorder, transcribe, correct, and output.
fn stop_and_process(cli: &Cli, config: &Config, state: &State) -> Result<()> {
    eprintln!("stopping...");
    state.signal_stop()?;
    state.wait_for_exit(Duration::from_secs(10))?;

    let wav_path = &state.recording_path;
    if !wav_path.exists() {
        State::clear()?;
        return Err("recording file not found after stop".into());
    }

    eprintln!("transcribing...");
    let models_dir = Config::models_dir();
    let mut transcriber = Transcriber::load(&config.transcribe, &models_dir)?;
    let mut text = transcriber.transcribe(wav_path)?;

    if text.is_empty() {
        eprintln!("no speech detected");
        State::clear()?;
        return Ok(());
    }

    if !cli.raw {
        if let Some(corrector) = Corrector::detect(&config.correct) {
            let ctx = config.resolve_context(cli.context.as_deref());
            match corrector.correct(&text, ctx) {
                Ok(corrected) => {
                    log::info!("correction applied");
                    text = corrected;
                }
                Err(e) => eprintln!("correction failed, using raw: {e}"),
            }
        }
    }

    if !cli.quiet {
        println!("{text}");
    }

    if config.clipboard.enabled && !cli.no_clipboard {
        if let Err(e) = clipboard::copy_to_clipboard(&text) {
            eprintln!("clipboard failed: {e}");
        }
    }

    if config.notifications.enabled && !cli.quiet {
        notify::transcription_complete(&text);
    }

    let dir = config.recordings_dir();
    let evicted = recordings::evict(&dir, &config.recordings.keep)?;
    if evicted > 0 {
        log::info!("evicted {evicted} old recording(s)");
    }

    State::clear()?;
    Ok(())
}

// --- Platform-specific daemon spawn ---

#[cfg(unix)]
fn spawn_daemon(output: &std::path::Path) -> Result<u32> {
    use std::os::unix::process::CommandExt;

    let exe = std::env::current_exe()?;
    let child = std::process::Command::new(exe)
        .args(["daemon", "--output", &output.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;

    Ok(child.id())
}

#[cfg(not(unix))]
fn spawn_daemon(output: &std::path::Path) -> Result<u32> {
    let exe = std::env::current_exe()?;
    let child = std::process::Command::new(exe)
        .args(["daemon", "--output", &output.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    Ok(child.id())
}
