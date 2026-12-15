//! Speech to text on the phone with OpenAI whisper-tiny. Audio is 16 kHz mono PCM in
//! memory and is never written to disk.
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub const RATE: usize = 16_000;

pub struct Speech {
    ctx: WhisperContext,
    threads: i32,
}

impl Speech {
    pub fn load(model: &Path) -> Result<Speech, String> {
        Self::from_bytes(&std::fs::read(model).map_err(|_| "The speech model is missing.")?)
    }

    pub fn from_bytes(model: &[u8]) -> Result<Speech, String> {
        whisper_rs::install_logging_hooks();
        let mut p = WhisperContextParameters::default();
        p.use_gpu(false);
        let ctx = WhisperContext::new_from_buffer_with_params(model, p).map_err(|_| "Speech could not start.")?;
        // Two to four threads: more only wakes the slow cores and makes the fast ones wait.
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 8) as i32 / 2;
        Ok(Speech { ctx, threads: threads.clamp(2, 4) })
    }

    /// `prompt` primes the vocabulary: drug names, MARCH terms, time style.
    pub fn transcribe(&self, pcm: &[f32], prompt: &str) -> Result<String, String> {
        let Some(mut audio) = voiced(pcm) else { return Ok(String::new()) };
        // Whisper refuses less than one second.
        audio.resize(audio.len().max(RATE + RATE / 10), 0.0);
        let mut st = self.ctx.create_state().map_err(|_| "Speech could not start.")?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        p.set_n_threads(self.threads);
        p.set_language(Some("en"));
        p.set_initial_prompt(prompt);
        p.set_no_context(true);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        p.set_temperature(0.0);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        // The encoder always pays for 30 seconds. Short clips need only their own length,
        // which is most of the speed on a phone. Below about 10 s accuracy drops.
        let secs = audio.len() / RATE + 1;
        p.set_audio_ctx(((secs * 50 + 64).max(512)).min(1500) as i32);
        st.full(p, &audio).map_err(|_| "Speech stopped. Try again.")?;
        let mut out = String::new();
        for s in st.as_iter() {
            // Silence and engine noise make whisper invent sentences. Drop those segments.
            if s.no_speech_probability() > 0.6 {
                continue;
            }
            out.push_str(&s.to_str_lossy().map_err(|_| "Speech stopped. Try again.")?);
        }
        Ok(clean(&out))
    }
}

/// 16-bit little-endian PCM from the microphone.
pub fn pcm16(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

/// Trim silence from both ends. None when nobody spoke.
fn voiced(pcm: &[f32]) -> Option<Vec<f32>> {
    const F: usize = RATE / 50;
    let rms: Vec<f32> = pcm.chunks(F).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let mut sorted = rms.clone();
    sorted.sort_by(f32::total_cmp);
    let floor = *sorted.get(sorted.len() / 10)?;
    // Over a steady noise the voice has to stand out; in a quiet room a whisper counts.
    let gate = (floor * 2.0).clamp(0.003, 0.05);
    let loud = |r: &f32| *r > gate;
    if rms.iter().filter(|r| loud(r)).count() < 8 {
        return None;
    }
    let a = rms.iter().position(loud)?.saturating_sub(10) * F;
    let b = ((rms.iter().rposition(loud)? + 15) * F).min(pcm.len());
    Some(pcm[a..b].to_vec())
}

/// Remove sound tags such as "[BLANK_AUDIO]" or "(gunfire)".
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            '*' | '♪' => {}
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().any(char::is_alphanumeric) { t } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_and_hum_are_not_speech() {
        assert!(voiced(&vec![0.0; RATE * 3]).is_none());
        let hum: Vec<f32> = (0..RATE * 3).map(|i| (i as f32 * 0.05).sin() * 0.02).collect();
        assert!(voiced(&hum).is_none());
    }
    #[test]
    fn tags_are_removed() {
        assert_eq!(clean(" [BLANK_AUDIO]"), "");
        assert_eq!(clean(" (gunfire) Tourniquet right leg."), "Tourniquet right leg.");
    }
}
