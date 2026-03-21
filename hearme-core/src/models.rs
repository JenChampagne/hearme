use std::io::Write;
use std::path::{Path, PathBuf};

use crate::Result;

pub struct ModelInfo {
    pub name: &'static str,
    pub file: &'static str,
    pub size: &'static str,
    pub description: &'static str,
    pub url: &'static str,
}

const CATALOG: &[ModelInfo] = &[
    ModelInfo {
        name: "tiny",
        file: "ggml-tiny.bin",
        size: "75 MB",
        description: "Fastest, lowest accuracy. Multilingual.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    ModelInfo {
        name: "tiny.en",
        file: "ggml-tiny.en.bin",
        size: "75 MB",
        description: "Fastest, lowest accuracy. English only.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
    },
    ModelInfo {
        name: "base",
        file: "ggml-base.bin",
        size: "142 MB",
        description: "Fast, good for quick dictation. Multilingual.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    ModelInfo {
        name: "base.en",
        file: "ggml-base.en.bin",
        size: "142 MB",
        description: "Fast, good for quick dictation. English only.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
    },
    ModelInfo {
        name: "small",
        file: "ggml-small.bin",
        size: "466 MB",
        description: "Good accuracy/speed balance. Multilingual.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    },
    ModelInfo {
        name: "small.en",
        file: "ggml-small.en.bin",
        size: "466 MB",
        description: "Good accuracy/speed balance. English only.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin",
    },
    ModelInfo {
        name: "medium",
        file: "ggml-medium.bin",
        size: "1.5 GB",
        description: "High accuracy, slower. Multilingual.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin",
    },
    ModelInfo {
        name: "medium.en",
        file: "ggml-medium.en.bin",
        size: "1.5 GB",
        description: "High accuracy, slower. English only.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.en.bin",
    },
    ModelInfo {
        name: "large-v2",
        file: "ggml-large-v2.bin",
        size: "2.9 GB",
        description: "Best v2 accuracy. Needs significant RAM/VRAM.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v2.bin",
    },
    ModelInfo {
        name: "large-v3",
        file: "ggml-large-v3.bin",
        size: "2.9 GB",
        description: "Best overall accuracy. Needs significant RAM/VRAM.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin",
    },
    ModelInfo {
        name: "large-v3-turbo",
        file: "ggml-large-v3-turbo.bin",
        size: "1.5 GB",
        description: "Near-large quality, much faster than large.",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin",
    },
];

pub struct ModelManager {
    models_dir: PathBuf,
}

impl ModelManager {
    pub fn new(models_dir: PathBuf) -> Self {
        Self { models_dir }
    }

    pub fn list_available(&self) -> Vec<(&'static ModelInfo, bool)> {
        CATALOG
            .iter()
            .map(|m| {
                let downloaded = self.models_dir.join(m.file).exists();
                (m, downloaded)
            })
            .collect()
    }

    pub fn download(&self, name: &str) -> Result<PathBuf> {
        let info = CATALOG
            .iter()
            .find(|m| m.name == name)
            .ok_or_else(|| format!("unknown model: {name}"))?;

        std::fs::create_dir_all(&self.models_dir)?;
        let dest = self.models_dir.join(info.file);

        if dest.exists() {
            log::info!("model already downloaded: {}", dest.display());
            return Ok(dest);
        }

        eprintln!("downloading {} ({})...", info.name, info.size);

        let resp = ureq::get(info.url).call()?;
        let total: Option<u64> = resp.header("content-length").and_then(|s| s.parse().ok());

        let tmp = dest.with_extension("bin.part");
        let mut file = std::fs::File::create(&tmp)?;
        let mut reader = resp.into_reader();
        let mut downloaded: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];
        let mut last_print = std::time::Instant::now();

        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            downloaded += n as u64;

            if last_print.elapsed() >= std::time::Duration::from_millis(500) {
                if let Some(total) = total {
                    let pct = (downloaded as f64 / total as f64) * 100.0;
                    eprint!("\r  {:.0}% ({:.1} MB)", pct, downloaded as f64 / 1e6);
                } else {
                    eprint!("\r  {:.1} MB", downloaded as f64 / 1e6);
                }
                last_print = std::time::Instant::now();
            }
        }

        eprintln!("\r  done ({:.1} MB)        ", downloaded as f64 / 1e6);

        std::fs::rename(&tmp, &dest)?;
        Ok(dest)
    }

    pub fn resolve(&self, name_or_path: &str) -> Option<PathBuf> {
        let path = Path::new(name_or_path);
        if path.is_absolute() && path.exists() {
            return Some(path.to_path_buf());
        }

        if let Some(info) = CATALOG.iter().find(|m| m.name == name_or_path) {
            let p = self.models_dir.join(info.file);
            if p.exists() {
                return Some(p);
            }
        }

        let p = self.models_dir.join(format!("ggml-{name_or_path}.bin"));
        if p.exists() {
            return Some(p);
        }

        None
    }
}

impl std::fmt::Display for ModelInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:<16} {:>6}  {}",
            self.name, self.size, self.description
        )
    }
}
