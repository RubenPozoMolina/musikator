# Musikreator

A Rust-based audio visualization tool that generates beautiful circular waveform images from audio files.

## Description

Musikreator converts audio files into circular waveform visualizations where the audio amplitude (Y-axis) is mapped to the radius of a circle. The result is a stunning circular representation of your audio that shows the waveform wrapping around in a circle, with the amplitude controlling how far from the center each point extends.

## Features

- 🎵 Support for multiple audio formats (MP3, FLAC, OGG, WAV, etc.)
- 🎨 Circular waveform visualization with amplitude-to-radius mapping
- 🎯 Reference circles showing min, zero-crossing, and max amplitudes
- ⚙️ Configurable image dimensions and radius parameters
- 🚀 Fast audio processing using Symphonia decoder

## Requirements

### System Requirements

- **Rust**: 1.90.0 or later
- **Cargo**: Rust's package manager (comes with Rust)

### Dependencies

The following Rust crates are used (automatically handled by Cargo):

- `anyhow` (1.0.100) - Error handling
- `clap` (4.5.48) - Command-line argument parsing
- `plotters` (0.3.7) - Chart and image generation
- `symphonia` (0.5.4) - Audio decoding

## Usage

### Audio to Image

```bash
cargo run -- --input <path_to_audio> --output <path_to_image>
```

### Image to Audio

```bash
cargo run -- --input <path_to_image> --output <path_to_audio> --duration <seconds>
```

## Installation

### 1. Install Rust

If you don't have Rust installed, get it from [rustup.rs](https://rustup.rs/):
