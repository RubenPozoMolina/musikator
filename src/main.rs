mod audio_loader;
mod waveform_config;
mod circular_waveform;
mod image_to_audio;
mod application;

use anyhow::Result;
use clap::Parser;
use application::{Application, Args};

fn main() -> Result<()> {
    let args = Args::parse();
    let app = Application::new(args);
    app.run()
}
