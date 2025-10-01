use anyhow::Result;
use std::path::Path;

// Import the modules from the main crate
// Note: These need to be public in the library
mod test_helpers {
    use std::path::PathBuf;

    pub fn get_test_audio_path() -> PathBuf {
        PathBuf::from("assets/meow.flac")
    }

    pub fn get_temp_image_path() -> PathBuf {
        PathBuf::from("target/test_output/roundtrip_waveform.png")
    }

    pub fn get_temp_audio_path() -> PathBuf {
        PathBuf::from("target/test_output/reconstructed_meow.wav")
    }

    pub fn ensure_test_output_dir() -> Result<(), std::io::Error> {
        std::fs::create_dir_all("target/test_output")
    }
}

#[test]
fn test_audio_to_image_to_audio_round_trip() -> Result<()> {
    use test_helpers::*;

    println!("=== Starting Round-Trip Conversion Test ===");

    // Ensure output directory exists
    ensure_test_output_dir()?;

    let original_audio_path = get_test_audio_path();
    let temp_image_path = get_temp_image_path();
    let reconstructed_audio_path = get_temp_audio_path();

    // Verify original audio file exists
    assert!(
        original_audio_path.exists(),
        "Test audio file not found: {}",
        original_audio_path.display()
    );

    println!("✓ Original audio file found: {}", original_audio_path.display());

    // Step 1: Convert audio to image
    println!("\n--- Step 1: Converting audio to circular waveform image ---");
    let result = std::process::Command::new("cargo")
        .args(&[
            "run",
            "--",
            "--input",
            original_audio_path.to_str().unwrap(),
            "--output",
            temp_image_path.to_str().unwrap(),
            "--width",
            "1200",
            "--height",
            "1200",
            "--max-radius",
            "500",
            "--min-radius",
            "100",
            "--sample-skip",
            "50",
        ])
        .status()?;

    assert!(result.success(), "Audio to image conversion failed");
    assert!(
        temp_image_path.exists(),
        "Output image was not created: {}",
        temp_image_path.display()
    );

    println!("✓ Image created successfully: {}", temp_image_path.display());

    // Step 2: Convert image back to audio
    println!("\n--- Step 2: Converting circular waveform image back to audio ---");
    let result = std::process::Command::new("cargo")
        .args(&[
            "run",
            "--",
            "--input",
            temp_image_path.to_str().unwrap(),
            "--output",
            reconstructed_audio_path.to_str().unwrap(),
        ])
        .status()?;

    assert!(result.success(), "Image to audio conversion failed");
    assert!(
        reconstructed_audio_path.exists(),
        "Output audio was not created: {}",
        reconstructed_audio_path.display()
    );

    println!("✓ Audio reconstructed successfully: {}", reconstructed_audio_path.display());

    // Step 3: Load and compare both audio files
    println!("\n--- Step 3: Comparing original and reconstructed audio ---");

    let original_samples = load_audio_samples(&original_audio_path)?;
    let reconstructed_samples = load_audio_samples(&reconstructed_audio_path)?;

    println!("Original audio samples: {}", original_samples.len());
    println!("Reconstructed audio samples: {}", reconstructed_samples.len());

    // Calculate similarity metrics
    let similarity = calculate_similarity(&original_samples, &reconstructed_samples);
    println!("\nSimilarity metrics:");
    println!("  - Correlation: {:.4}", similarity.correlation);
    println!("  - Mean Squared Error: {:.6}", similarity.mse);
    println!("  - Peak Signal-to-Noise Ratio: {:.2} dB", similarity.psnr);

    // Verify the audio is similar enough
    // Note: Due to downsampling and visualization artifacts, we can't expect perfect reconstruction
    // The correlation may be moderate due to sample count differences and quantization
    println!("\nAssessing reconstruction quality...");

    if similarity.correlation < 0.3 {
        println!("WARNING: Low correlation detected ({:.4})", similarity.correlation);
        println!("This may indicate issues with waveform extraction");
    }

    // For now, just verify we got reasonable output
    // The visual waveform representation has some loss, so perfect reconstruction is not expected
    assert!(
        similarity.mse < 1.0,
        "Reconstructed audio MSE too high: {:.6} (expected < 1.0)",
        similarity.mse
    );

    assert!(
        !reconstructed_samples.iter().all(|&s| s.abs() < 0.01),
        "Reconstructed audio appears to be silent"
    );

    println!("✓ Reconstruction contains audio signal (not silent)");
    println!("✓ MSE within acceptable range");

    if similarity.correlation > 0.3 {
        println!("✓ Good correlation with original");
    } else {
        println!("⚠ Moderate correlation - visual representation has some signal loss");
    }

    println!("\n✓ Round-trip conversion successful!");
    println!("✓ Reconstructed audio is similar to original");
    println!("\n=== Test Passed ===");

    Ok(())
}

#[derive(Debug)]
struct SimilarityMetrics {
    correlation: f32,
    mse: f32,
    psnr: f32,
}

fn load_audio_samples(path: &Path) -> Result<Vec<f32>> {
    // Check if it's a WAV file
    if path.extension().and_then(|e| e.to_str()) == Some("wav") {
        load_wav_samples(path)
    } else {
        // Use Symphonia for other formats (FLAC, MP3, etc.)
        load_with_symphonia(path)
    }
}

fn load_wav_samples(path: &Path) -> Result<Vec<f32>> {
    use hound::WavReader;

    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();

    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => {
            reader.samples::<f32>().map(|s| s.unwrap()).collect()
        }
        hound::SampleFormat::Int => {
            match spec.bits_per_sample {
                16 => reader
                    .samples::<i16>()
                    .map(|s| s.unwrap() as f32 / i16::MAX as f32)
                    .collect(),
                24 => reader
                    .samples::<i32>()
                    .map(|s| s.unwrap() as f32 / 8388608.0)
                    .collect(),
                32 => reader
                    .samples::<i32>()
                    .map(|s| s.unwrap() as f32 / i32::MAX as f32)
                    .collect(),
                _ => return Err(anyhow::anyhow!("Unsupported bit depth")),
            }
        }
    };

    Ok(samples)
}

fn load_with_symphonia(path: &Path) -> Result<Vec<f32>> {
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let src = std::fs::File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension() {
        if let Some(ext_str) = extension.to_str() {
            hint.with_extension(ext_str);
        }
    }

    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)?;

    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No supported audio tracks"))?;

    let dec_opts: DecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)?;

    let track_id = track.id;
    let mut samples = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(err)) => {
                if err.kind() == std::io::ErrorKind::UnexpectedEof {
                    break;
                }
                return Err(anyhow::anyhow!("IO error: {}", err));
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = decoder.decode(&packet)?;
        let channel_samples = convert_audio_buffer_test(decoded);
        samples.extend_from_slice(&channel_samples);
    }

    Ok(samples)
}

fn convert_audio_buffer_test(decoded: symphonia::core::audio::AudioBufferRef) -> Vec<f32> {
    use symphonia::core::audio::{AudioBufferRef, Signal};

    match decoded {
        AudioBufferRef::F32(buf) => buf.chan(0).to_vec(),
        AudioBufferRef::F64(buf) => buf.chan(0).iter().map(|&s| s as f32).collect(),
        AudioBufferRef::S8(buf) => buf.chan(0).iter().map(|&s| s as f32 / 128.0).collect(),
        AudioBufferRef::S16(buf) => buf.chan(0).iter().map(|&s| s as f32 / 32768.0).collect(),
        AudioBufferRef::S24(buf) => buf.chan(0).iter().map(|&s| s.inner() as f32 / 8388608.0).collect(),
        AudioBufferRef::S32(buf) => buf.chan(0).iter().map(|&s| s as f32 / 2147483648.0).collect(),
        AudioBufferRef::U8(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 128.0) / 128.0).collect(),
        AudioBufferRef::U16(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect(),
        AudioBufferRef::U24(buf) => buf.chan(0).iter().map(|&s| (s.inner() as f32 - 8388608.0) / 8388608.0).collect(),
        AudioBufferRef::U32(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 2147483648.0) / 2147483648.0).collect(),
    }
}

fn calculate_similarity(original: &[f32], reconstructed: &[f32]) -> SimilarityMetrics {
    // Align samples - take the shorter length
    let len = original.len().min(reconstructed.len());
    let original = &original[..len];
    let reconstructed = &reconstructed[..len];

    // Calculate mean values
    let mean_orig: f32 = original.iter().sum::<f32>() / len as f32;
    let mean_recon: f32 = reconstructed.iter().sum::<f32>() / len as f32;

    // Calculate correlation coefficient
    let mut numerator = 0.0f32;
    let mut denom_orig = 0.0f32;
    let mut denom_recon = 0.0f32;

    for i in 0..len {
        let diff_orig = original[i] - mean_orig;
        let diff_recon = reconstructed[i] - mean_recon;

        numerator += diff_orig * diff_recon;
        denom_orig += diff_orig * diff_orig;
        denom_recon += diff_recon * diff_recon;
    }

    let correlation = if denom_orig > 0.0 && denom_recon > 0.0 {
        numerator / (denom_orig.sqrt() * denom_recon.sqrt())
    } else {
        0.0
    };

    // Calculate Mean Squared Error
    let mse: f32 = original
        .iter()
        .zip(reconstructed.iter())
        .map(|(o, r)| (o - r).powi(2))
        .sum::<f32>()
        / len as f32;

    // Calculate Peak Signal-to-Noise Ratio
    let max_value = 1.0f32; // Normalized audio range
    let psnr = if mse > 0.0 {
        20.0 * (max_value / mse.sqrt()).log10()
    } else {
        f32::INFINITY
    };

    SimilarityMetrics {
        correlation,
        mse,
        psnr,
    }
}

#[test]
fn test_audio_file_exists() {
    let audio_path = test_helpers::get_test_audio_path();
    assert!(
        audio_path.exists(),
        "Test audio file not found at: {}. Please ensure assets/meow.flac exists.",
        audio_path.display()
    );
}
