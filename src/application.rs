use anyhow::Result;
use clap::Parser;
use std::path::Path;
use crate::audio_loader::AudioLoader;
use crate::circular_waveform::CircularWaveform;
use crate::waveform_config::WaveformConfig;
use crate::image_to_audio::ImageToAudio;

/// Command-line arguments configuration
#[derive(Parser, Debug)]
#[command(author, version, about = "Convert between audio and circular waveform images", long_about = None)]
pub struct Args {
    /// Input file path (audio or image)
    #[arg(short, long)]
    pub input: String,

    /// Output file path (image or audio)
    #[arg(short, long, default_value = "output/circular_waveform.png")]
    pub output: String,

    /// Image width in pixels (for audio-to-image conversion)
    #[arg(short, long, default_value_t = 800)]
    pub width: u32,

    /// Image height in pixels (for audio-to-image conversion)
    #[arg(short = 'H', long, default_value_t = 800)]
    pub height: u32,

    /// Number of samples to skip for visualization (for audio-to-image conversion)
    #[arg(short, long, default_value_t = 100)]
    pub sample_skip: usize,

    /// Maximum radius for the circular plot (for audio-to-image conversion)
    #[arg(short, long, default_value_t = 350.0)]
    pub max_radius: f32,

    /// Minimum radius for the circular plot (for audio-to-image conversion)
    #[arg(short = 'r', long, default_value_t = 50.0)]
    pub min_radius: f32,

    /// Sound time in seconds (for image-to-audio conversion)
    #[arg(short, long, default_value_t = 10.0)]
    pub duration: f32,

    /// Volume/gain factor (0.0 to 1.0, default 1.0) to soften the sound
    #[arg(short = 'v', long, default_value_t = 1.0)]
    pub volume: f32,

    /// Smoothness factor (0.0 to 1.0, default 0.5) - higher values create softer, more melodic sound
    #[arg(long, default_value_t = 0.5)]
    pub smoothness: f32,
}

/// Main application
pub struct Application {
    args: Args,
}

impl Application {
    pub fn new(args: Args) -> Self {
        Self { args }
    }

    pub fn run(&self) -> Result<()> {
        self.ensure_output_directory()?;

        // Determine conversion direction based on file extensions
        if self.is_image_input() {
            println!("Detected image input - converting image to audio");
            self.convert_image_to_audio()?;
        } else {
            println!("Detected audio input - converting audio to image");
            self.convert_audio_to_image()?;
        }

        Ok(())
    }

    /// Check if input is an image file
    fn is_image_input(&self) -> bool {
        let input_lower = self.args.input.to_lowercase();
        input_lower.ends_with(".png") 
            || input_lower.ends_with(".jpg") 
            || input_lower.ends_with(".jpeg")
            || input_lower.ends_with(".bmp")
            || input_lower.ends_with(".gif")
            || input_lower.ends_with(".webp")
    }

    /// Convert image to audio
    fn convert_image_to_audio(&self) -> Result<()> {
        let converter = ImageToAudio::new(
            self.args.input.clone(),
            self.args.duration,
            self.args.volume,
            self.args.smoothness
        );

        // Determine output path - default to .wav if no extension
        let output_path = if self.args.output.ends_with(".wav") || self.args.output.ends_with(".flac") {
            self.args.output.clone()
        } else if self.args.output == "output/circular_waveform.png" {
            // Default was used, change to audio output
            "output/reconstructed_audio.wav".to_string()
        } else {
            // Add .wav extension if not present
            format!("{}.wav", self.args.output.trim_end_matches(".flac").trim_end_matches(".wav"))
        };

        converter.convert_and_save(&output_path)?;

        Ok(())
    }

    /// Convert audio to image
    fn convert_audio_to_image(&self) -> Result<()> {
        let samples = self.load_audio()?;
        self.generate_waveform(samples)?;
        Ok(())
    }

    fn ensure_output_directory(&self) -> Result<()> {
        if let Some(parent) = Path::new(&self.args.output).parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    fn load_audio(&self) -> Result<Vec<f32>> {
        println!("Loading audio file: {}", self.args.input);
        let loader = AudioLoader::new(&self.args.input);
        let samples = loader.load_samples()?;
        println!("Loaded {} samples", samples.len());
        Ok(samples)
    }

    fn generate_waveform(&self, samples: Vec<f32>) -> Result<()> {
        println!("Creating circular waveform visualization...");

        let config = WaveformConfig::new(
            self.args.width,
            self.args.height,
            self.args.sample_skip,
            self.args.max_radius,
            self.args.min_radius,
        );

        let waveform = CircularWaveform::new(samples, config);
        waveform.render(&self.args.output)?;

        Ok(())
    }
}
