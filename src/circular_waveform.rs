use anyhow::Result;
use plotters::prelude::*;
use std::f32::consts::PI;
use std::path::Path;
use crate::waveform_config::WaveformConfig;

/// Circular waveform generator
pub struct CircularWaveform {
    samples: Vec<f32>,
    config: WaveformConfig,
}

impl CircularWaveform {
    /// Create a new CircularWaveform instance
    pub fn new(samples: Vec<f32>, config: WaveformConfig) -> Self {
        Self { samples, config }
    }

    /// Generate and save the circular waveform image
    pub fn render<P: AsRef<Path>>(&self, output_path: P) -> Result<()> {
        let root = BitMapBackend::new(
            output_path.as_ref(),
            (self.config.width, self.config.height),
        )
        .into_drawing_area();

        root.fill(&WHITE)?;

        let downsampled = self.downsample_audio();
        if downsampled.is_empty() {
            return Err(anyhow::anyhow!("No samples to visualize"));
        }

        // Create chart
        let mut chart = ChartBuilder::on(&root)
            .margin(10)
            .x_label_area_size(0)
            .y_label_area_size(0)
            .build_cartesian_2d(
                0.0f32..self.config.width as f32,
                0.0f32..self.config.height as f32,
            )?;

        chart.configure_mesh().disable_mesh().draw()?;

        // Draw waveform
        self.draw_waveform(&mut chart, &downsampled)?;

        root.present()?;
        println!("Circular waveform saved to: {}", output_path.as_ref().display());

        Ok(())
    }

    /// Downsample audio for visualization
    fn downsample_audio(&self) -> Vec<f32> {
        self.samples
            .iter()
            .enumerate()
            .filter(|(i, _)| i % self.config.sample_skip == 0)
            .map(|(_, &sample)| sample)
            .collect()
    }

    /// Draw reference circles
    #[allow(dead_code)]
    fn draw_reference_circles<DB: DrawingBackend>(
        &self,
        chart: &mut ChartContext<DB, Cartesian2d<plotters::coord::types::RangedCoordf32, plotters::coord::types::RangedCoordf32>>,
    ) -> Result<()> 
    where
        DB::ErrorType: 'static,
    {
        let center_x = self.config.center_x();
        let center_y = self.config.center_y();

        // Min radius circle
        let min_circle = self.create_circle(center_x, center_y, self.config.min_radius);
        chart.draw_series(LineSeries::new(min_circle, &BLUE.mix(0.3)))?;

        // Mid radius circle (zero crossing)
        let mid_circle = self.create_circle(center_x, center_y, self.config.mid_radius());
        chart.draw_series(LineSeries::new(mid_circle, &GREEN.mix(0.5)))?;

        // Max radius circle
        let max_circle = self.create_circle(center_x, center_y, self.config.max_radius);
        chart.draw_series(LineSeries::new(max_circle, &BLUE.mix(0.3)))?;

        Ok(())
    }

    /// Create a circle with given center and radius
    #[allow(dead_code)]
    fn create_circle(&self, center_x: f32, center_y: f32, radius: f32) -> Vec<(f32, f32)> {
        (0..=360)
            .map(|angle| {
                let rad = (angle as f32) * PI / 180.0;
                (center_x + radius * rad.cos(), center_y + radius * rad.sin())
            })
            .collect()
    }

    /// Draw the waveform
    fn draw_waveform<DB: DrawingBackend>(
        &self,
        chart: &mut ChartContext<DB, Cartesian2d<plotters::coord::types::RangedCoordf32, plotters::coord::types::RangedCoordf32>>,
        downsampled: &[f32],
    ) -> Result<()> 
    where
        DB::ErrorType: 'static,
    {
        let mut waveform_points = Vec::new();
        let center_x = self.config.center_x();
        let center_y = self.config.center_y();

        for (i, &sample) in downsampled.iter().enumerate() {
            let angle = 2.0 * PI * i as f32 / downsampled.len() as f32;
            let radius = self.sample_to_radius(sample);

            let x = center_x + radius * angle.cos();
            let y = center_y + radius * angle.sin();

            waveform_points.push((x, y));
        }

        // Close the circle
        if let Some(&first_point) = waveform_points.first() {
            waveform_points.push(first_point);
        }

        chart.draw_series(LineSeries::new(waveform_points, RED.stroke_width(2)))?;

        Ok(())
    }

    /// Convert sample amplitude to radius
    fn sample_to_radius(&self, sample: f32) -> f32 {
        let mid_radius = self.config.mid_radius();
        let amplitude_range = self.config.amplitude_range();
        mid_radius + sample * amplitude_range
    }

    /// Draw center point
    #[allow(dead_code)]
    fn draw_center_point<DB: DrawingBackend>(
        &self,
        chart: &mut ChartContext<DB, Cartesian2d<plotters::coord::types::RangedCoordf32, plotters::coord::types::RangedCoordf32>>,
    ) -> Result<()> 
    where
        DB::ErrorType: 'static,
    {
        chart.draw_series(PointSeries::of_element(
            vec![(self.config.center_x(), self.config.center_y())],
            3,
            &BLACK,
            &|c, s, st| Circle::new(c, s, st.filled()),
        ))?;

        Ok(())
    }
}
