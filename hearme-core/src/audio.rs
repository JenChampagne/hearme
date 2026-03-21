use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::Result;

pub struct Recorder {
    shutdown: Arc<AtomicBool>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            shutdown: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a clone of the shutdown flag for external signal handlers.
    pub fn shutdown_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.shutdown)
    }

    /// Record from the default input device until shutdown is signaled.
    /// Writes a 16kHz mono 16-bit PCM WAV to `output`.
    pub fn record(&self, output: &Path) -> Result<()> {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or("no input device available")?;

        #[allow(deprecated)]
        let device_name = device.name().unwrap_or_default();
        log::info!("using input device: {}", device_name);

        let supported = device.default_input_config()?;
        let sample_rate = supported.sample_rate();
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();

        log::info!(
            "capture: {}Hz, {} ch, {:?}",
            sample_rate,
            channels,
            sample_format
        );

        let config: cpal::StreamConfig = supported.into();
        let samples: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
        let shutdown = Arc::clone(&self.shutdown);

        let stream = match sample_format {
            cpal::SampleFormat::F32 => {
                build_input_stream::<f32>(&device, &config, channels, &samples, &shutdown)?
            }
            cpal::SampleFormat::I16 => {
                build_input_stream::<i16>(&device, &config, channels, &samples, &shutdown)?
            }
            cpal::SampleFormat::U16 => {
                build_input_stream::<u16>(&device, &config, channels, &samples, &shutdown)?
            }
            fmt => return Err(format!("unsupported sample format: {fmt:?}").into()),
        };

        stream.play()?;

        while !self.shutdown.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        drop(stream);

        let raw_samples = samples.lock().unwrap();
        if raw_samples.is_empty() {
            return Err("no audio captured".into());
        }

        log::info!(
            "captured {} samples ({:.1}s at {}Hz)",
            raw_samples.len(),
            raw_samples.len() as f64 / sample_rate as f64,
            sample_rate
        );

        let resampled = resample_linear(&raw_samples, sample_rate, 16_000);
        write_wav(output, &resampled)?;

        log::info!("wrote {}", output.display());
        Ok(())
    }
}

fn build_input_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    samples: &Arc<Mutex<Vec<f32>>>,
    shutdown: &Arc<AtomicBool>,
) -> Result<cpal::Stream>
where
    T: cpal::SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let samples = Arc::clone(samples);
    let shutdown = Arc::clone(shutdown);

    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            if shutdown.load(Ordering::Relaxed) {
                return;
            }
            let mut buf = samples.lock().unwrap();
            for frame in data.chunks(channels) {
                let sample: f32 =
                    frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32;
                buf.push(sample);
            }
        },
        |err| log::error!("audio stream error: {err}"),
        None,
    )?;

    Ok(stream)
}

/// Linear interpolation resampler. Adequate for speech.
fn resample_linear(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let output_len = (samples.len() as f64 / ratio).ceil() as usize;
    let mut output = Vec::with_capacity(output_len);
    for i in 0..output_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos as usize;
        let frac = (src_pos - idx as f64) as f32;
        let a = samples.get(idx).copied().unwrap_or(0.0);
        let b = samples.get(idx + 1).copied().unwrap_or(a);
        output.push(a + (b - a) * frac);
    }
    output
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &sample in samples {
        let s = (sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
        writer.write_sample(s)?;
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_identity() {
        let input = vec![1.0, 2.0, 3.0, 4.0];
        let output = resample_linear(&input, 16000, 16000);
        assert_eq!(input, output);
    }

    #[test]
    fn resample_downsample() {
        let input: Vec<f32> = (0..3200).map(|i| i as f32 / 3200.0).collect();
        let output = resample_linear(&input, 32000, 16000);
        assert!((output.len() as f64 - 1600.0).abs() < 2.0);
    }
}
