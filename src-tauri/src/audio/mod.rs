/// Energy-based Voice Activity Detection (VAD) & PCM16-to-WAV encoder
/// (adapted from Opensky `speech.js` & Freefall `audio/vad.py`).
pub struct EnergyVad {
    speaking: bool,
    onset_blocks: u32,
    quiet_blocks: u32,
    pause_threshold_blocks: u32,
    rms_threshold: f32,
    pcm_buffer: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadTransition {
    None,
    SpeechStarted,
    UtteranceComplete,
}

impl EnergyVad {
    pub fn new() -> Self {
        Self {
            speaking: false,
            onset_blocks: 0,
            quiet_blocks: 0,
            pause_threshold_blocks: 16, // ~320ms at 20ms blocks
            rms_threshold: 0.015,
            pcm_buffer: Vec::with_capacity(64 * 1024),
        }
    }

    pub fn push_block(&mut self, pcm16_le: &[u8], rms: f32) -> VadTransition {
        let voiced = rms >= self.rms_threshold;

        if !self.speaking {
            if voiced {
                self.onset_blocks += 1;
                self.pcm_buffer.extend_from_slice(pcm16_le);
                if self.onset_blocks >= 3 {
                    self.speaking = true;
                    self.quiet_blocks = 0;
                    return VadTransition::SpeechStarted;
                }
            } else {
                self.onset_blocks = 0;
                // Keep small pre-roll (~160ms)
                if self.pcm_buffer.len() > 8192 {
                    let drain = self.pcm_buffer.len() - 4096;
                    self.pcm_buffer.drain(0..drain);
                }
            }
            return VadTransition::None;
        }

        // Currently speaking
        self.pcm_buffer.extend_from_slice(pcm16_le);
        if voiced {
            self.quiet_blocks = 0;
        } else {
            self.quiet_blocks += 1;
        }

        // Complete utterance on pause or 30s safety cap (~1.44 MB at 24kHz PCM16)
        if self.quiet_blocks >= self.pause_threshold_blocks || self.pcm_buffer.len() >= 1_440_000 {
            self.speaking = false;
            self.onset_blocks = 0;
            self.quiet_blocks = 0;
            return VadTransition::UtteranceComplete;
        }

        VadTransition::None
    }

    pub fn take_wav(&mut self, sample_rate: u32) -> Vec<u8> {
        let pcm = std::mem::take(&mut self.pcm_buffer);
        encode_pcm16_wav(&pcm, sample_rate)
    }

    pub fn reset(&mut self) {
        self.speaking = false;
        self.onset_blocks = 0;
        self.quiet_blocks = 0;
        self.pcm_buffer.clear();
    }
}

pub fn encode_pcm16_wav(pcm: &[u8], sample_rate: u32) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vad_detects_speech_start_and_utterance_end() {
        let mut vad = EnergyVad::new();
        let chunk = vec![0u8; 640];
        assert_eq!(vad.push_block(&chunk, 0.05), VadTransition::None);
        assert_eq!(vad.push_block(&chunk, 0.05), VadTransition::None);
        assert_eq!(vad.push_block(&chunk, 0.05), VadTransition::SpeechStarted);

        let mut completed = false;
        for _ in 0..20 {
            if vad.push_block(&chunk, 0.001) == VadTransition::UtteranceComplete {
                completed = true;
                break;
            }
        }
        assert!(completed);
        let wav = vad.take_wav(24_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }
}
