pub mod audio;
pub mod config;
pub mod correct;
pub mod models;
pub mod recordings;
pub mod state;
pub mod transcribe;
pub mod wer;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// Redirect whisper/ggml C library logs into Rust's `log` crate.
/// Call once at startup, after configuring env_logger.
/// With no log filter for `whisper_rs`, the C output is suppressed.
/// Enable with `RUST_LOG=whisper_rs=info` or `--verbose`.
pub fn init_engine_logging() {
    #[cfg(feature = "whisper")]
    whisper_rs::install_logging_hooks();
}
