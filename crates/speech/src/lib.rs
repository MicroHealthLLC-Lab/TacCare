//! Speech to text on the phone with OpenAI whisper-tiny. Audio is 16 kHz mono PCM in
//! memory and is never written to disk.
use std::{collections::HashMap, ffi::{c_int, c_void}, path::Path};
use taccare_core::api::Said;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub const RATE: usize = 16_000;

/// Phrases as paths of tokens. While the decoder is part-way along one, the next token on
/// the path is made a little more likely, so "turn a kit" loses to "tourniquet".
#[derive(Default)]
struct Steer {
    next: Vec<HashMap<c_int, usize>>,
    start: f32,
    along: f32,
}

impl Steer {
    fn new(ctx: &WhisperContext, phrases: &[&str], start: f32, along: f32) -> Steer {
        let mut t = Steer { next: vec![HashMap::new()], start, along };
        for p in phrases {
            let mut c = p.chars();
            let cap = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
            for form in [format!(" {p}"), format!(" {cap}")] {
                let mut at = 0;
                for tok in ctx.tokenize(&form, 32).unwrap_or_default() {
                    at = match t.next[at].get(&tok) {
                        Some(n) => *n,
                        None => {
                            t.next.push(HashMap::new());
                            let n = t.next.len() - 1;
                            t.next[at].insert(tok, n);
                            n
                        }
                    };
                }
            }
        }
        t
    }
}

unsafe extern "C" fn steer(_: *mut whisper_rs::WhisperSysContext, _: *mut whisper_rs::WhisperSysState, toks: *const whisper_rs::WhisperTokenData, n: c_int, logits: *mut f32, user: *mut c_void) {
    // SAFETY: whisper passes `n` tokens and one logit for each word it knows; `user` is the
    // Steer that outlives the call, and its tokens came from the same model.
    let (t, n) = (&*(user as *const Steer), n.max(0) as usize);
    let toks = if n == 0 { &[][..] } else { std::slice::from_raw_parts(toks, n) };
    for tok in t.next[0].keys() {
        *logits.add(*tok as usize) += t.start;
    }
    for from in n.saturating_sub(12)..n {
        let mut at = Some(0);
        for k in &toks[from..] {
            at = at.and_then(|a: usize| t.next[a].get(&k.id).copied());
        }
        if let Some(at) = at {
            for tok in t.next[at].keys() {
                *logits.add(*tok as usize) += t.along;
            }
        }
    }
}

pub struct Speech {
    ctx: WhisperContext,
    steer: Steer,
    threads: i32,
}

impl Speech {
    pub fn load(model: &Path, phrases: &[&str]) -> Result<Speech, String> {
        Self::from_bytes(&std::fs::read(model).map_err(|_| "The speech model is missing.")?, phrases)
    }

    pub fn from_bytes(model: &[u8], phrases: &[&str]) -> Result<Speech, String> {
        // The phone builds use these instructions, which every phone since about 2019 has.
        // Without them the app would stop dead, so say so instead.
        #[cfg(all(target_arch = "aarch64", any(target_os = "android", target_os = "ios")))]
        if !(std::arch::is_aarch64_feature_detected!("dotprod") && std::arch::is_aarch64_feature_detected!("fp16")) {
            return Err("This phone is too old for dictation. Everything else works.".into());
        }
        whisper_rs::install_logging_hooks();
        let mut p = WhisperContextParameters::default();
        p.use_gpu(false);
        let ctx = WhisperContext::new_from_buffer_with_params(model, p).map_err(|_| "Speech could not start.")?;
        // Two to four threads: more only wakes the slow cores and makes the fast ones wait.
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 8) as i32 / 2;
        let steer = Steer::new(&ctx, phrases, 3.0, 6.0);
        Ok(Speech { ctx, steer, threads: threads.clamp(2, 4) })
    }

    /// `prompt` primes the vocabulary: drug names, MARCH terms, time style.
    pub fn transcribe(&self, pcm: &[f32], prompt: &str) -> Result<Said, String> {
        let Some(mut audio) = voiced(pcm) else { return Ok(Said::default()) };
        level(&mut audio);
        // Whisper refuses less than one second.
        audio.resize(audio.len().max(RATE + RATE / 10), 0.0);
        let mut st = self.ctx.create_state().map_err(|_| "Speech could not start.")?;
        let mut p = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
        p.set_n_threads(self.threads);
        p.set_language(Some("en"));
        p.set_initial_prompt(prompt);
        p.set_no_context(true);
        p.set_suppress_blank(true);
        p.set_suppress_nst(true);
        p.set_temperature(0.0);
        if audio.len() < 6 * RATE {
            // One look is enough. A second one doubles the wait and writes "Seven. Seven."
            p.set_single_segment(true);
        }
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_special(false);
        p.set_print_timestamps(false);
        // SAFETY: `self.steer` lives as long as this call, which is as long as whisper uses it.
        unsafe {
            p.set_filter_logits_callback(Some(steer));
            p.set_filter_logits_callback_user_data(&self.steer as *const Steer as *mut c_void);
        }
        // Never shorten the encoder's 30 seconds (set_audio_ctx) to save time: on 150 test
        // clips that turned words into gibberish. See docs/MODELS.md.
        st.full(p, &audio).map_err(|_| "Speech stopped. Try again.")?;
        let mut out = String::new();
        let mut sure = (0.0f32, 0u32);
        for s in st.as_iter() {
            // Silence and engine noise make whisper invent sentences. Drop those segments.
            if s.no_speech_probability() > 0.6 {
                continue;
            }
            out.push_str(&s.to_str_lossy().map_err(|_| "Speech stopped. Try again.")?);
            for i in 0..s.n_tokens() {
                if let Some(t) = s.get_token(i) {
                    let d = t.token_data();
                    if d.id < self.ctx.token_eot() {
                        sure.0 += d.plog;
                        sure.1 += 1;
                    }
                }
            }
        }
        let out = clean(&out);
        let mean = sure.0 / sure.1.max(1) as f32;
        // A guess on a casualty card is worse than asking again.
        let sure = mean > -0.5 && !looped(&out) && !out.is_empty();
        Ok(Said { text: out, sure })
    }
}

/// 16-bit little-endian PCM from the microphone.
pub fn pcm16(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
}

/// Recognition microphones hand over quiet sound. Bring speech to the level whisper learned on.
fn level(a: &mut [f32]) {
    let mut p: Vec<f32> = a.iter().step_by(8).map(|x| x.abs()).collect();
    p.sort_by(f32::total_cmp);
    let top = p.get(p.len() * 995 / 1000).copied().unwrap_or(0.0).max(1e-4);
    let gain = (0.5 / top).clamp(0.5, 30.0);
    a.iter_mut().for_each(|x| *x = (*x * gain).clamp(-1.0, 1.0));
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

/// In noise whisper can get stuck repeating itself. None of that was said.
fn looped(s: &str) -> bool {
    let w: Vec<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    (1..=w.len() / 3).any(|n| w.windows(n * 3).any(|x| x[..n] == x[n..2 * n] && x[..n] == x[2 * n..] && (n > 1 || !x[0].bytes().all(|b| b.is_ascii_digit()))))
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
    fn loops_are_caught() {
        assert!(looped("no known drug allergies, no known drug allergies, no known drug allergies."));
        assert!(!looped("Tourniquet right leg, tourniquet left leg, tourniquet right arm"));
        assert!(!looped("DoD ID 1 1 1 1 2 2 2 2"));
    }
    #[test]
    fn tags_are_removed() {
        assert_eq!(clean(" [BLANK_AUDIO]"), "");
        assert_eq!(clean(" (gunfire) Tourniquet right leg."), "Tourniquet right leg.");
    }
}
