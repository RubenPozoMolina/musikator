/// Configuration for circular waveform visualization
#[derive(Debug, Clone)]
pub struct WaveformConfig {
    pub width: u32,
    pub height: u32,
    pub sample_skip: usize,
    pub max_radius: f32,
    pub min_radius: f32,
}

impl WaveformConfig {
    pub fn new(width: u32, height: u32, sample_skip: usize, max_radius: f32, min_radius: f32) -> Self {
        Self {
            width,
            height,
            sample_skip,
            max_radius,
            min_radius,
        }
    }

    pub fn center_x(&self) -> f32 {
        self.width as f32 / 2.0
    }

    pub fn center_y(&self) -> f32 {
        self.height as f32 / 2.0
    }

    pub fn mid_radius(&self) -> f32 {
        (self.min_radius + self.max_radius) / 2.0
    }

    pub fn amplitude_range(&self) -> f32 {
        (self.max_radius - self.min_radius) / 2.0
    }
}
