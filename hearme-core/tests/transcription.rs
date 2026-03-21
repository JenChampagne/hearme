// Integration tests for transcription accuracy using fixture WAV files.
// Requires a downloaded whisper model.
//
// Run with:
//   cargo test -p hearme-core --test transcription -- --ignored

use std::path::{Path, PathBuf};

use hearme_core::config::TranscribeConfig;
use hearme_core::transcribe::Transcriber;
use hearme_core::wer;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn model_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("HEARME_TEST_MODEL_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("hearme/models");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/hearme/models");
    }
    PathBuf::from("models")
}

struct Fixture {
    name: String,
    wav_path: PathBuf,
    expected: String,
    max_wer: f64,
}

/// Load all fixtures from the fixtures directory.
///
/// Each fixture is a pair of files: <name>.wav and <name>.txt.
/// An optional <name>.wer file overrides the max WER threshold
/// (default 0.30).
fn load_fixtures() -> Vec<Fixture> {
    let dir = fixtures_dir();

    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(err) => panic!(
            "cannot read fixtures directory {}: {err}\n\
             Run tests/fixtures/generate.sh to create fixtures.",
            dir.display(),
        ),
    };

    let mut fixtures = Vec::new();

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let is_txt = path.extension().is_some_and(|ext| ext == "txt");
        if !is_txt {
            continue;
        }

        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let wav_path = dir.join(format!("{stem}.wav"));

        if !wav_path.exists() {
            panic!(
                "fixture {stem}: found .txt but missing .wav \
                 at {}",
                wav_path.display(),
            );
        }

        let expected = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
            .trim()
            .to_string();

        // Optional per-fixture WER threshold
        let wer_path = dir.join(format!("{stem}.wer"));
        let max_wer = if wer_path.exists() {
            std::fs::read_to_string(&wer_path)
                .unwrap_or_else(|e| panic!("failed to read {}: {e}", wer_path.display(),))
                .trim()
                .parse::<f64>()
                .unwrap_or_else(|e| panic!("invalid WER threshold in {}: {e}", wer_path.display(),))
        } else {
            0.30
        };

        fixtures.push(Fixture {
            name: stem,
            wav_path,
            expected,
            max_wer,
        });
    }

    fixtures
}

#[test]
#[ignore] // Requires a downloaded whisper model
fn test_transcription_accuracy() {
    let fixtures = load_fixtures();
    if fixtures.is_empty() {
        panic!(
            "no fixtures found in {}\n\
             Run tests/fixtures/generate.sh to create fixtures.",
            fixtures_dir().display(),
        );
    }

    let models = model_dir();
    let config = TranscribeConfig::default();

    let mut transcriber = Transcriber::load(&config, &models).unwrap_or_else(|e| {
        panic!(
            "failed to load model '{}' from {}: {e}\n\
                 Download with: hearme model download {}",
            config.model,
            models.display(),
            config.model,
        )
    });

    let mut failures = Vec::new();

    for fixture in &fixtures {
        let actual = match transcriber.transcribe(&fixture.wav_path) {
            Ok(text) => text,
            Err(err) => {
                failures.push(format!("{}: transcription failed: {err}", fixture.name,));
                continue;
            }
        };

        let result = wer::word_error_rate(&fixture.expected, &actual);

        println!("--- {} ---", fixture.name);
        println!("  expected:  {}", fixture.expected);
        println!("  actual:    {actual}");
        println!("  {result}");
        println!("  threshold: {:.0}%", fixture.max_wer * 100.0,);
        println!();

        if result.rate() > fixture.max_wer {
            failures.push(format!(
                "{}: WER {:.1}% exceeds threshold {:.0}%\n\
                 \x20 expected: {}\n\
                 \x20 actual:   {actual}\n\
                 \x20 {result}",
                fixture.name,
                result.rate() * 100.0,
                fixture.max_wer * 100.0,
                fixture.expected,
            ));
        }
    }

    if !failures.is_empty() {
        panic!(
            "{} fixture(s) failed:\n\n{}",
            failures.len(),
            failures.join("\n\n"),
        );
    }
}
