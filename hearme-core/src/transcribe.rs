use std::path::{Path, PathBuf};

use transcribe_rs::{SpeechModel, TranscribeOptions};

use crate::config::{GpuMode, TranscribeConfig};
use crate::Result;

pub struct Transcriber {
    engine: Box<dyn SpeechModel>,
}

impl Transcriber {
    pub fn load(config: &TranscribeConfig, models_dir: &Path) -> Result<Self> {
        apply_gpu_mode(&config.gpu);

        let model_path = resolve_model_path(&config.model, models_dir)?;
        log::info!("loading model: {}", model_path.display());

        let engine = load_whisper(&model_path)?;

        Ok(Self { engine })
    }

    pub fn transcribe(&mut self, wav_path: &Path) -> Result<String> {
        let samples = transcribe_rs::audio::read_wav_samples(wav_path)?;

        let options = TranscribeOptions {
            language: Some("en".into()),
            translate: false,
        };

        let result = self.engine.transcribe(&samples, &options)?;
        Ok(result.text.trim().to_string())
    }
}

fn resolve_model_path(name_or_path: &str, models_dir: &Path) -> Result<PathBuf> {
    let path = Path::new(name_or_path);

    // If it's an absolute path or contains a separator, use it directly
    if path.is_absolute() || name_or_path.contains(std::path::MAIN_SEPARATOR) {
        if path.exists() {
            return Ok(path.to_path_buf());
        }
        return Err(format!("model file not found: {}", path.display()).into());
    }

    // Otherwise, look in the models directory
    // Try exact name first, then with .bin extension
    let candidates = [
        models_dir.join(format!("ggml-{name_or_path}.bin")),
        models_dir.join(format!("{name_or_path}.bin")),
        models_dir.join(name_or_path),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return Ok(candidate.clone());
        }
    }

    Err(format!(
        "model '{}' not found in {}. Run: hearme model download {}",
        name_or_path,
        models_dir.display(),
        name_or_path
    )
    .into())
}

#[cfg(feature = "whisper")]
fn load_whisper(model_path: &Path) -> Result<Box<dyn SpeechModel>> {
    use transcribe_rs::whisper_cpp::WhisperEngine;
    let engine = WhisperEngine::load(model_path)?;
    Ok(Box::new(engine))
}

#[cfg(not(feature = "whisper"))]
fn load_whisper(_model_path: &Path) -> Result<Box<dyn SpeechModel>> {
    Err("hearme was compiled without whisper support".into())
}

fn apply_gpu_mode(mode: &GpuMode) {
    use transcribe_rs::{set_whisper_accelerator, WhisperAccelerator};
    let accel = match mode {
        GpuMode::Auto => WhisperAccelerator::Auto,
        GpuMode::Cpu => WhisperAccelerator::CpuOnly,
        GpuMode::Cuda | GpuMode::Metal | GpuMode::Vulkan => WhisperAccelerator::Gpu,
    };
    set_whisper_accelerator(accel);
}
