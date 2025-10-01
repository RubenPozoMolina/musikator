use anyhow::Result;
use std::path::{Path, PathBuf};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Audio loader responsible for decoding audio files
pub struct AudioLoader {
    file_path: PathBuf,
}

impl AudioLoader {
    /// Create a new AudioLoader instance
    pub fn new<P: AsRef<Path>>(file_path: P) -> Self {
        Self {
            file_path: file_path.as_ref().to_path_buf(),
        }
    }

    /// Load and decode audio samples from the file
    pub fn load_samples(&self) -> Result<Vec<f32>> {
        let src = std::fs::File::open(&self.file_path)?;
        let mss = MediaSourceStream::new(Box::new(src), Default::default());

        let hint = self.create_hint();
        let (mut format, decoder) = self.create_decoder(mss, hint)?;

        self.decode_audio_packets(&mut format, decoder)
    }

    /// Create a hint based on file extension
    fn create_hint(&self) -> Hint {
        let mut hint = Hint::new();
        if let Some(extension) = self.file_path.extension() {
            if let Some(ext_str) = extension.to_str() {
                hint.with_extension(ext_str);
            }
        }
        hint
    }

    /// Create format reader and decoder
    fn create_decoder(
        &self,
        mss: MediaSourceStream,
        hint: Hint,
    ) -> Result<(Box<dyn FormatReader>, Box<dyn Decoder>)> {
        let meta_opts: MetadataOptions = Default::default();
        let fmt_opts: FormatOptions = Default::default();

        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &fmt_opts, &meta_opts)?;

        let format = probed.format;

        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            .ok_or_else(|| anyhow::anyhow!("No supported audio tracks"))?;

        let dec_opts: DecoderOptions = Default::default();
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &dec_opts)?;

        Ok((format, decoder))
    }

    /// Decode audio packets and convert to f32 samples
    fn decode_audio_packets(
        &self,
        format: &mut Box<dyn FormatReader>,
        mut decoder: Box<dyn Decoder>,
    ) -> Result<Vec<f32>> {
        let track_id = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            .map(|t| t.id)
            .ok_or_else(|| anyhow::anyhow!("No track found"))?;

        let mut samples = Vec::new();

        loop {
            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(Error::ResetRequired) => {
                    return Err(anyhow::anyhow!("Track reset required"));
                }
                Err(Error::IoError(err)) => {
                    if err.kind() == std::io::ErrorKind::UnexpectedEof {
                        break;
                    }
                    return Err(anyhow::anyhow!("IO error: {}", err));
                }
                Err(Error::DecodeError(err)) => {
                    return Err(anyhow::anyhow!("Decode error: {}", err));
                }
                Err(_err) => {
                    break;
                }
            };

            if packet.track_id() != track_id {
                continue;
            }

            let decoded = decoder.decode(&packet)?;
            let channel_samples = Self::convert_audio_buffer(decoded);
            samples.extend_from_slice(&channel_samples);
        }

        Ok(samples)
    }

    /// Convert AudioBufferRef to f32 samples
    fn convert_audio_buffer(decoded: AudioBufferRef) -> Vec<f32> {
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
}
