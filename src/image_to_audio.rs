use anyhow::Result;
use image::{DynamicImage, GenericImageView};
use std::f32::consts::PI;
use std::path::Path;

/// Image to audio converter
pub struct ImageToAudio {
    image_path: String,
    duration: f32,
}

impl ImageToAudio {
    /// Create a new ImageToAudio instance
    pub fn new(image_path: String, duration: f32) -> Self {
        Self { image_path, duration }
    }

    /// Convert image to audio samples and save to file
    pub fn convert_and_save<P: AsRef<Path>>(&self, output_path: P) -> Result<()> {
        println!("Loading image: {}", self.image_path);
        let img = image::open(&self.image_path)?;

        println!("Extracting waveform from circular image...");
        let samples = self.extract_waveform_from_image(&img)?;
        println!("Extracted {} samples from image", samples.len());

        println!("Resampling audio to target duration: {}s", self.duration);
        let resampled = self.resample(&samples, 44100)?;
        println!("Resampled to {} samples", resampled.len());

        self.save_to_audio(&resampled, output_path)
    }

    /// Resample the waveform to match the target duration
    fn resample(&self, samples: &[f32], sample_rate: u32) -> Result<Vec<f32>> {
        let target_samples = (self.duration * sample_rate as f32) as usize;
        if target_samples == 0 {
            return Ok(Vec::new());
        }

        let mut resampled = Vec::with_capacity(target_samples);
        let ratio = samples.len() as f32 / target_samples as f32;

        for i in 0..target_samples {
            let src_index = i as f32 * ratio;
            let i1 = src_index.floor() as usize;
            let i2 = (i1 + 1).min(samples.len() - 1);
            let frac = src_index.fract();

            // Linear interpolation
            let s1 = samples.get(i1).unwrap_or(&0.0);
            let s2 = samples.get(i2).unwrap_or(&0.0);
            let interpolated = s1 + (s2 - s1) * frac;

            resampled.push(interpolated);
        }

        Ok(resampled)
    }

    /// Extract waveform data from circular image
    fn extract_waveform_from_image(&self, img: &DynamicImage) -> Result<Vec<f32>> {
        let (width, height) = img.dimensions();
        let center_x = width as f32 / 2.0;
        let center_y = height as f32 / 2.0;

        // Determine radius range by scanning the image
        let (min_radius, max_radius) = self.estimate_radius_range(img, center_x, center_y)?;

        if max_radius <= min_radius {
            return Err(anyhow::anyhow!("Could not detect valid waveform in image"));
        }

        let mid_radius = (min_radius + max_radius) / 2.0;
        let amplitude_range = (max_radius - min_radius) / 2.0;

        println!("Detected radius range: {} to {} (mid: {})", min_radius, max_radius, mid_radius);

        // Sample the waveform at many angles to capture all detail
        // Use a high resolution to capture the full waveform
        let angular_samples = 3600; // 0.1 degree resolution
        let mut samples = Vec::with_capacity(angular_samples);

        for i in 0..angular_samples {
            let angle = 2.0 * PI * i as f32 / angular_samples as f32;

            // Trace from center outward to find the waveform line
            let radius = self.find_waveform_radius(img, center_x, center_y, angle, min_radius, max_radius)?;

            // Convert radius back to amplitude
            let amplitude = (radius - mid_radius) / amplitude_range;
            samples.push(amplitude.clamp(-1.0, 1.0));
        }

        // Apply smoothing to reduce noise from pixel quantization
        let smoothed = self.smooth_samples(&samples, 3);

        Ok(smoothed)
    }

    /// Apply moving average smoothing to reduce noise
    fn smooth_samples(&self, samples: &[f32], window_size: usize) -> Vec<f32> {
        if window_size <= 1 {
            return samples.to_vec();
        }

        let mut smoothed = Vec::with_capacity(samples.len());
        let half_window = window_size / 2;

        for i in 0..samples.len() {
            let start = i.saturating_sub(half_window);
            let end = (i + half_window + 1).min(samples.len());
            let sum: f32 = samples[start..end].iter().sum();
            let avg = sum / (end - start) as f32;
            smoothed.push(avg);
        }

        smoothed
    }

    /// Estimate the min and max radius of the waveform
    fn estimate_radius_range(&self, img: &DynamicImage, center_x: f32, center_y: f32) -> Result<(f32, f32)> {
        let mut min_radius = f32::MAX;
        let mut max_radius = 0.0f32;

        // Sample at multiple angles to find the radius range
        for angle_deg in (0..360).step_by(5) {
            let angle = (angle_deg as f32) * PI / 180.0;

            // Scan from center outward
            let max_scan = ((img.width().max(img.height()) as f32) / 2.0) as i32;
            for r in (10..max_scan).step_by(2) {
                let radius = r as f32;
                let x = (center_x + radius * angle.cos()).round() as i32;
                let y = (center_y + radius * angle.sin()).round() as i32;

                if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
                    break;
                }

                let pixel = img.get_pixel(x as u32, y as u32);
                let r = pixel[0] as u16;
                let g = pixel[1] as u16;
                let b = pixel[2] as u16;

                // Look specifically for red pixels (waveform color)
                // Cast to u16 to avoid overflow when adding
                if r > 150 && r > g + 50 && r > b + 50 {
                    min_radius = min_radius.min(radius);
                    max_radius = max_radius.max(radius);
                }
            }
        }
        if min_radius == f32::MAX || max_radius == 0.0 {
            return Err(anyhow::anyhow!("Could not detect waveform in image"));
        }

        // Add some margin but keep it reasonable
        min_radius = (min_radius - 10.0).max(10.0);
        max_radius = max_radius + 10.0;

        Ok((min_radius, max_radius))
    }

    /// Find the radius of the waveform at a specific angle
    fn find_waveform_radius(
        &self,
        img: &DynamicImage,
        center_x: f32,
        center_y: f32,
        angle: f32,
        min_radius: f32,
        max_radius: f32,
    ) -> Result<f32> {
        let mid_radius = (min_radius + max_radius) / 2.0;
        let mut best_radius = mid_radius;
        let mut max_intensity = 0.0f32;

        // Scan from min to max radius with finer step
        let step = 0.5;
        let mut radius = min_radius;

        // Collect all candidate radii with their intensities
        while radius <= max_radius {
            let x = (center_x + radius * angle.cos()).round() as i32;
            let y = (center_y + radius * angle.sin()).round() as i32;

            if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
                radius += step;
                continue;
            }

            let pixel = img.get_pixel(x as u32, y as u32);

            // Calculate intensity for red pixels (waveform color)
            let r = pixel[0] as f32;
            let g = pixel[1] as f32;
            let b = pixel[2] as f32;

            // Look for red pixels specifically (the waveform line)
            let red_intensity = if r > 150.0 && r > g * 1.5 && r > b * 1.5 {
                r / 255.0
            } else {
                0.0
            };

            if red_intensity > max_intensity {
                max_intensity = red_intensity;
                best_radius = radius;
            }

            radius += step;
        }

        // If we found a strong red pixel, use that radius
        // Otherwise, use mid_radius as fallback (represents silence/zero amplitude)
        if max_intensity > 0.1 {
            Ok(best_radius)
        } else {
            Ok(mid_radius)
        }
    }

    /// Save samples to an audio file
    pub fn save_to_audio<P: AsRef<Path>>(&self, samples: &[f32], output_path: P) -> Result<()> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };

        let mut writer = hound::WavWriter::create(output_path.as_ref(), spec)?;

        for &sample in samples {
            let amplitude = (sample * i16::MAX as f32) as i16;
            writer.write_sample(amplitude)?;
        }

        writer.finalize()?;
        println!("Audio saved to: {}", output_path.as_ref().display());

        Ok(())
    }
}
