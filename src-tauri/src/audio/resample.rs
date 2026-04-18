use rubato::{FftFixedInOut, Resampler, ResamplerConstructionError};

/// Downsampler from 48kHz mono to 16kHz mono, producing i16 PCM.
/// The STT provider ingests 16k mono i16 and prefers ~100ms chunks.
pub struct Resampler48to16 {
    inner: FftFixedInOut<f32>,
    input_buffer: Vec<f32>,
    chunk_in: usize,
    chunk_out: usize,
}

impl Resampler48to16 {
    pub fn new() -> Result<Self, ResamplerConstructionError> {
        // 480 in → 160 out = 10ms of audio at 48k / 16k respectively.
        let inner = FftFixedInOut::<f32>::new(48_000, 16_000, 480, 1)?;
        let chunk_in = inner.input_frames_next();
        let chunk_out = inner.output_frames_max();
        Ok(Self {
            inner,
            input_buffer: Vec::with_capacity(chunk_in * 4),
            chunk_in,
            chunk_out,
        })
    }

    pub fn process(&mut self, input_48k: &[f32]) -> Vec<i16> {
        self.input_buffer.extend_from_slice(input_48k);
        let mut out = Vec::with_capacity(self.input_buffer.len() / 3 + 8);
        let mut out_buf = vec![0f32; self.chunk_out];

        while self.input_buffer.len() >= self.chunk_in {
            let slice = &self.input_buffer[..self.chunk_in];
            let input_frames = vec![slice.to_vec()];
            let mut output_frames = vec![out_buf.clone()];
            if self
                .inner
                .process_into_buffer(&input_frames, &mut output_frames, None)
                .is_ok()
            {
                for &s in &output_frames[0] {
                    let clamped = s.clamp(-1.0, 1.0);
                    out.push((clamped * 32_767.0) as i16);
                }
            }
            self.input_buffer.drain(..self.chunk_in);
            out_buf.fill(0.0);
        }

        out
    }
}

/// Upsampler from a native sample rate to 48kHz mono, producing f32.
/// Used to normalize the reference stream before feeding AEC3, which expects 48k.
pub struct ResamplerToFortyEight {
    inner: Option<FftFixedInOut<f32>>,
    input_buffer: Vec<f32>,
    chunk_in: usize,
    chunk_out: usize,
    passthrough: bool,
}

impl ResamplerToFortyEight {
    pub fn new(from_sr: u32) -> Result<Self, ResamplerConstructionError> {
        if from_sr == 48_000 {
            return Ok(Self {
                inner: None,
                input_buffer: Vec::new(),
                chunk_in: 0,
                chunk_out: 0,
                passthrough: true,
            });
        }

        let inner = FftFixedInOut::<f32>::new(from_sr as usize, 48_000, 480, 1)?;
        let chunk_in = inner.input_frames_next();
        let chunk_out = inner.output_frames_max();
        Ok(Self {
            inner: Some(inner),
            input_buffer: Vec::with_capacity(chunk_in * 4),
            chunk_in,
            chunk_out,
            passthrough: false,
        })
    }

    pub fn process(&mut self, input: &[f32]) -> Vec<f32> {
        if self.passthrough {
            return input.to_vec();
        }
        let inner = self.inner.as_mut().expect("resampler present");

        self.input_buffer.extend_from_slice(input);
        let mut out = Vec::with_capacity(self.input_buffer.len() * 2 + 8);
        let mut out_buf = vec![0f32; self.chunk_out];

        while self.input_buffer.len() >= self.chunk_in {
            let slice = &self.input_buffer[..self.chunk_in];
            let input_frames = vec![slice.to_vec()];
            let mut output_frames = vec![out_buf.clone()];
            if inner
                .process_into_buffer(&input_frames, &mut output_frames, None)
                .is_ok()
            {
                out.extend_from_slice(&output_frames[0]);
            }
            self.input_buffer.drain(..self.chunk_in);
            out_buf.fill(0.0);
        }

        out
    }
}

/// Downmix multichannel interleaved audio to mono by averaging across channels.
pub fn downmix_to_mono(interleaved: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    let ch = channels as usize;
    let frames = interleaved.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut sum = 0f32;
        for c in 0..ch {
            sum += interleaved[i * ch + c];
        }
        mono.push(sum / ch as f32);
    }
    mono
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downmix_stereo() {
        let interleaved = vec![0.5, -0.5, 1.0, 0.0];
        let mono = downmix_to_mono(&interleaved, 2);
        assert_eq!(mono, vec![0.0, 0.5]);
    }

    #[test]
    fn resampler_48_to_16_produces_expected_ratio() {
        let mut r = Resampler48to16::new().unwrap();
        // 4800 samples @ 48k = 100ms; expect ~1600 samples out.
        let input = vec![0.1f32; 4800];
        let out = r.process(&input);
        assert!((out.len() as i32 - 1600).abs() <= 320, "got {}", out.len());
    }
}
