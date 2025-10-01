use anyhow::Result;
use clap::Parser;
use plotters::prelude::*;
use std::f32::consts::PI;
use std::path::Path;
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input audio file path
    #[arg(short, long)]
    input: String,

    /// Output image file path
    #[arg(short, long, default_value = "output/circular_waveform.png")]
    output: String,

    /// Image width in pixels
    #[arg(short, long, default_value_t = 800)]
    width: u32,

    /// Image height in pixels
    #[arg(short = 'H', long, default_value_t = 800)]
    height: u32,

    /// Number of samples to skip for visualization (1 = use all samples)
    #[arg(short, long, default_value_t = 100)]
    sample_skip: usize,

    /// Maximum radius for the circular plot
    #[arg(short, long, default_value_t = 350.0)]
    max_radius: f32,

    /// Minimum radius for the circular plot
    #[arg(short = 'r', long, default_value_t = 50.0)]
    min_radius: f32,
}

fn load_audio_samples(file_path: &str) -> Result<Vec<f32>> {
    let src = std::fs::File::open(file_path)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = Path::new(file_path).extension() {
        if let Some(ext_str) = extension.to_str() {
            hint.with_extension(ext_str);
        }
    }

    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    let probed = symphonia::default::get_probe().format(&hint, mss, &fmt_opts, &meta_opts)?;
    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No supported audio tracks"))?;

    let dec_opts: DecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &dec_opts)?;

    let track_id = track.id;
    let mut samples = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::ResetRequired) => {
                return Err(anyhow::anyhow!("Track reset required"));
            }
            Err(Error::IoError(err)) => {
                // Check if this is EOF (end of stream)
                if err.kind() == std::io::ErrorKind::UnexpectedEof {
                    break; // Normal end of file
                }
                return Err(anyhow::anyhow!("IO error: {}", err));
            }
            Err(Error::DecodeError(err)) => {
                return Err(anyhow::anyhow!("Decode error: {}", err));
            }
            Err(_err) => {
                // Other errors typically indicate EOF
                break;
            }
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = decoder.decode(&packet)?;

        // Convert audio buffer to f32 samples based on the buffer type
        use symphonia::core::audio::AudioBufferRef;

        let channel_samples: Vec<f32> = match decoded {
            AudioBufferRef::F32(buf) => buf.chan(0).to_vec(),
            AudioBufferRef::F64(buf) => buf.chan(0).iter().map(|&s| s as f32).collect(),
            AudioBufferRef::S8(buf) => buf.chan(0).iter().map(|&s| s as f32 / 128.0).collect(),
            AudioBufferRef::S16(buf) => buf.chan(0).iter().map(|&s| s as f32 / 32768.0).collect(),
            AudioBufferRef::S24(buf) => buf.chan(0).iter().map(|&s| s.into_i32() as f32 / 8388608.0).collect(),
            AudioBufferRef::S32(buf) => buf.chan(0).iter().map(|&s| s as f32 / 2147483648.0).collect(),
            AudioBufferRef::U8(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 128.0) / 128.0).collect(),
            AudioBufferRef::U16(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect(),
            AudioBufferRef::U24(buf) => buf.chan(0).iter().map(|&s| (s.into_u32() as f32 - 8388608.0) / 8388608.0).collect(),
            AudioBufferRef::U32(buf) => buf.chan(0).iter().map(|&s| (s as f32 - 2147483648.0) / 2147483648.0).collect(),
        };

        samples.extend_from_slice(&channel_samples);
    }

    Ok(samples)
}

fn create_circular_waveform(
    samples: &[f32],
    output_path: &str,
    width: u32,
    height: u32,
    sample_skip: usize,
    max_radius: f32,
    min_radius: f32,
) -> Result<()> {
    let root = BitMapBackend::new(output_path, (width, height)).into_drawing_area();
    root.fill(&WHITE)?;

    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;

    // Downsample the audio for visualization
    let downsampled: Vec<f32> = samples
        .iter()
        .enumerate()
        .filter(|(i, _)| i % sample_skip == 0)
        .map(|(_, &sample)| sample)
        .collect();

    if downsampled.is_empty() {
        return Err(anyhow::anyhow!("No samples to visualize"));
    }

    let mut chart = ChartBuilder::on(&root)
        .margin(10)
        .x_label_area_size(0)
        .y_label_area_size(0)
        .build_cartesian_2d(
            0.0f32..width as f32,
            0.0f32..height as f32
        )?;

    chart.configure_mesh().disable_mesh().draw()?;

    // Draw concentric circles for reference
    let mid_radius = (min_radius + max_radius) / 2.0;

    // Draw min radius circle (for -1.0 amplitude)
    let min_circle: Vec<(f32, f32)> = (0..=360)
        .map(|angle| {
            let rad = (angle as f32) * PI / 180.0;
            (center_x + min_radius * rad.cos(), center_y + min_radius * rad.sin())
        })
        .collect();
    chart.draw_series(LineSeries::new(min_circle, &BLUE.mix(0.3)))?;

    // Draw mid radius circle (for 0.0 amplitude - zero crossing)
    let mid_circle: Vec<(f32, f32)> = (0..=360)
        .map(|angle| {
            let rad = (angle as f32) * PI / 180.0;
            (center_x + mid_radius * rad.cos(), center_y + mid_radius * rad.sin())
        })
        .collect();
    chart.draw_series(LineSeries::new(mid_circle, &GREEN.mix(0.5)))?;

    // Draw max radius circle (for 1.0 amplitude)
    let max_circle: Vec<(f32, f32)> = (0..=360)
        .map(|angle| {
            let rad = (angle as f32) * PI / 180.0;
            (center_x + max_radius * rad.cos(), center_y + max_radius * rad.sin())
        })
        .collect();
    chart.draw_series(LineSeries::new(max_circle, &BLUE.mix(0.3)))?;

    // Draw the circular waveform
    let mut waveform_points = Vec::new();

    for (i, &sample) in downsampled.iter().enumerate() {
        let angle = 2.0 * PI * i as f32 / downsampled.len() as f32;

        // Map sample amplitude to radius (Y-axis becomes radius)
        // Sample range is typically -1.0 to 1.0
        // Map: -1.0 -> min_radius, 0.0 -> middle, 1.0 -> max_radius
        let mid_radius = (min_radius + max_radius) / 2.0;
        let amplitude_range = (max_radius - min_radius) / 2.0;
        let radius = mid_radius + sample * amplitude_range;

        let x = center_x + radius * angle.cos();
        let y = center_y + radius * angle.sin();

        waveform_points.push((x, y));
    }

    // Close the circle by connecting the last point to the first
    if let Some(&first_point) = waveform_points.first() {
        waveform_points.push(first_point);
    }

    chart.draw_series(LineSeries::new(waveform_points, RED.stroke_width(2)))?;

    // Add center point
    chart.draw_series(PointSeries::of_element(
        vec![(center_x, center_y)],
        3,
        &BLACK,
        &|c, s, st| {
            Circle::new(c, s, st.filled())
        },
    ))?;

    root.present()?;
    println!("Circular waveform saved to: {}", output_path);

    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Create output directory if it doesn't exist
    if let Some(parent) = Path::new(&args.output).parent() {
        std::fs::create_dir_all(parent)?;
    }

    println!("Loading audio file: {}", args.input);
    let samples = load_audio_samples(&args.input)?;
    println!("Loaded {} samples", samples.len());

    println!("Creating circular waveform visualization...");
    create_circular_waveform(
        &samples,
        &args.output,
        args.width,
        args.height,
        args.sample_skip,
        args.max_radius,
        args.min_radius,
    )?;

    Ok(())
}
