//! Play the two seconds on each side of a split without writing temporary audio.
use hrx_core::audio::MonoReader;
#[cfg(not(windows))]
use miniaudio::{Device, DeviceConfig, DeviceType, Format};
use std::path::Path;
#[cfg(not(windows))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(windows))]
use std::sync::Arc;
#[cfg(not(windows))]
use std::time::{Duration, Instant};

fn span(at_ms: u64, rate: u32) -> std::ops::Range<u64> {
    let center = at_ms.saturating_mul(u64::from(rate)) / 1000;
    let side = 2 * u64::from(rate);
    center.saturating_sub(side)..center + side
}

// Run on a worker. Decode sequentially to match the waveform's exact sample
// positions, keeping only four seconds even when previewing a long recording.
pub fn play(path: String, at_ms: u64) -> Result<(), String> {
    let mut reader = MonoReader::open_path(Path::new(&path)).map_err(|e| e.to_string())?;
    let rate = reader.sample_rate();
    let range = span(at_ms, rate);
    let mut samples = Vec::new();
    let mut offset = 0;
    while offset < range.end {
        let Some(block) = reader.next_block().map_err(|e| e.to_string())? else {
            break;
        };
        let len = block.len() as u64;
        let start = range.start.saturating_sub(offset).min(len);
        let end = (range.end - offset).min(len);
        samples.extend_from_slice(&block[start as usize..end as usize]);
        offset += len;
    }
    if samples.is_empty() {
        return Err("No audio at this split point. Choose another point.".into());
    }
    output(samples, rate)
}

#[cfg(any(windows, test))]
fn wave(samples: &[f32], rate: u32) -> Result<Vec<u8>, String> {
    let bad = "Preview is too large for WAV playback.";
    let size = u32::try_from(samples.len())
        .ok()
        .and_then(|n| n.checked_mul(2))
        .ok_or(bad)?;
    let riff = size.checked_add(36).ok_or(bad)?;
    let bytes_per_second = rate.checked_mul(2).ok_or(bad)?;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(riff.to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes()); // PCM
    bytes.extend(1u16.to_le_bytes()); // Mono
    bytes.extend(rate.to_le_bytes());
    bytes.extend(bytes_per_second.to_le_bytes());
    bytes.extend(2u16.to_le_bytes()); // Frame size
    bytes.extend(16u16.to_le_bytes()); // Bits per sample
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    for sample in samples {
        bytes.extend(((sample * 32768.0).round() as i16).to_le_bytes());
    }
    Ok(bytes)
}

#[cfg(windows)]
fn output(samples: Vec<f32>, rate: u32) -> Result<(), String> {
    use windows_sys::Win32::Media::Audio::{PlaySoundA, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
    let bytes = wave(&samples, rate)?;
    // SAFETY: SND_MEMORY takes a complete RIFF/WAVE buffer. SND_SYNC returns
    // after playback, so the buffer outlives every read by the audio system.
    let played = unsafe {
        PlaySoundA(
            bytes.as_ptr(),
            std::ptr::null_mut(),
            SND_MEMORY | SND_SYNC | SND_NODEFAULT,
        )
    };
    if played == 0 {
        return Err("Can't play the preview. Check your audio output device.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn output(samples: Vec<f32>, rate: u32) -> Result<(), String> {
    let mut config = DeviceConfig::new(DeviceType::Playback);
    config.playback_mut().set_format(Format::F32);
    config.playback_mut().set_channels(1);
    config.set_sample_rate(rate);
    config.set_period_size_in_milliseconds(20);
    config.set_periods(3);
    let mut device =
        Device::new(None, &config).map_err(|e| format!("Can't open audio output: {e}"))?;
    let finished = Arc::new(AtomicBool::new(false));
    let drained = finished.clone();
    let mut position = 0;
    device.set_data_callback(move |_, output, _| {
        let out = output.as_samples_mut::<f32>();
        let count = out.len().min(samples.len() - position);
        out[..count].copy_from_slice(&samples[position..position + count]);
        position += count;
        out[count..].fill(0.0);
        if position == samples.len() {
            drained.store(true, Ordering::Relaxed);
        }
    });
    device
        .start()
        .map_err(|e| format!("Can't start audio preview: {e}"))?;
    let limit = Instant::now() + Duration::from_secs(8);
    while !finished.load(Ordering::Relaxed) {
        if Instant::now() > limit {
            return Err("Audio output stopped responding. Check your playback device.".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Let the final queued periods reach the speakers before dropping the device.
    std::thread::sleep(Duration::from_millis(100));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn preview_rejects_an_unwritten_pipe() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("Mix.wav");
        assert!(std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(play(path.display().to_string(), 0));
        });
        let error = receive
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap_err();
        assert!(error.contains("regular audio file"), "{error}");
    }

    #[test]
    fn windows_preview_is_mono_pcm_with_clipped_peaks() {
        let bytes = wave(&[-1.2, 0.0, 0.5, 1.2], 48_000).unwrap();
        assert_eq!(bytes.len(), 52);
        assert_eq!(&bytes[4..8], &44u32.to_le_bytes());
        assert_eq!(&bytes[24..28], &48_000u32.to_le_bytes());
        assert_eq!(&bytes[28..32], &96_000u32.to_le_bytes());
        assert_eq!(&bytes[40..44], &8u32.to_le_bytes());
        assert_eq!(&bytes[44..], &[0, 128, 0, 0, 0, 64, 255, 127]);
    }

    #[test]
    fn preview_clips_the_leading_edge_without_shifting_the_end() {
        assert_eq!(span(500, 48_000), 0..120_000);
        assert_eq!(span(2500, 44_100), 22_050..198_450);
    }
}
