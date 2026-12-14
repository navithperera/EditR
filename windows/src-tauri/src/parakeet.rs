//! Parakeet, the speech-to-text model behind dictation and Live on Windows: NVIDIA's Parakeet TDT
//! 0.6B v2 (English, CC-BY-4.0), its 8-bit ONNX export, run on the processor with the ONNX
//! Runtime EditR downloads for its on-device AI. Nothing said leaves this PC.
//!
//! Three models do the work: `nemo128.onnx` turns 16 kHz audio into the 128 mel features Parakeet
//! reads, the encoder turns those into one vector per 80 ms, and the decoder-joint reads them one
//! at a time, giving each step a token (or blank) and how many steps to move on: Parakeet's
//! token-and-duration ("TDT") decoding, done greedily as NVIDIA's own decoder does.
use ort::session::Session;
use ort::value::Tensor;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The decoder's state: two layers of 640.
const STATE: usize = 640;
/// At most this many tokens from one encoder step before moving on, as NeMo's default.
const MOST_PER_STEP: usize = 10;

pub struct Parakeet {
    features: Session,
    encoder: Session,
    decoder: Session,
    /// Each token's text, with "▁" where a word starts.
    vocab: Vec<String>,
    /// The blank token: nothing said in this step.
    blank: usize,
}

/// Parakeet, loaded once: dictation and every Live turn share it.
pub fn shared(model: &Path, runtime: &Path) -> Result<Arc<Mutex<Parakeet>>, String> {
    static KEPT: Mutex<Option<Arc<Mutex<Parakeet>>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(parakeet) = kept.as_ref() {
        return Ok(parakeet.clone());
    }
    let parakeet = Arc::new(Mutex::new(Parakeet::load(model, runtime)?));
    *kept = Some(parakeet.clone());
    Ok(parakeet)
}

impl Parakeet {
    pub fn load(model: &Path, runtime: &Path) -> Result<Parakeet, String> {
        fn failed<E: std::fmt::Display>(e: E) -> String {
            format!("The dictation model couldn't load: {e}")
        }
        // ONNX Runtime is set up once for the whole app; its telemetry stays off.
        static ENVIRONMENT: std::sync::OnceLock<Result<ort::environment::Environment, String>> =
            std::sync::OnceLock::new();
        let environment = ENVIRONMENT
            .get_or_init(|| {
                ort::init_from(runtime.join("onnxruntime.dll"))
                    .map_err(|e| format!("ONNX Runtime couldn't load: {e}"))?
                    .with_name("editr-dictation")
                    .with_telemetry(false)
                    .build()
                    .map_err(|e| format!("ONNX Runtime couldn't start: {e}"))
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let threads = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(1, 8))
            .unwrap_or(4);
        let open = |name: &str| -> Result<Session, String> {
            Session::builder(environment)
                .map_err(failed)?
                .with_intra_threads(threads)
                .map_err(failed)?
                .commit_from_file(model.join(name))
                .map_err(failed)
        };
        let vocab = parse_vocab(
            &std::fs::read_to_string(model.join("vocab.txt"))
                .map_err(|e| format!("The dictation model couldn't load: {e}"))?,
        );
        let blank = vocab
            .iter()
            .position(|t| t == "<blk>")
            .unwrap_or(vocab.len().saturating_sub(1));
        Ok(Parakeet {
            features: open("nemo128.onnx")?,
            encoder: open("encoder-model.int8.onnx")?,
            decoder: open("decoder_joint-model.int8.onnx")?,
            vocab,
            blank,
        })
    }

    /// What was said in `samples`, 16 kHz mono.
    pub fn read(&mut self, samples: &[f32]) -> Result<String, String> {
        let failed = |e: ort::Error| format!("Dictation couldn't read what was said: {e}");
        if samples.len() < super::dictation::RATE / 10 {
            return Ok(String::new());
        }
        let n = samples.len();
        let outputs = self
            .features
            .run(ort::inputs![
                "waveforms" => Tensor::from_array(([1usize, n], samples.to_vec())).map_err(failed)?,
                "waveforms_lens" => Tensor::from_array(([1usize], vec![n as i64])).map_err(failed)?,
            ])
            .map_err(failed)?;
        let (shape, features) = outputs["features"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        let dims: Vec<usize> = shape.iter().map(|&d| d as usize).collect();
        let (_, lengths) = outputs["features_lens"]
            .try_extract_tensor::<i64>()
            .map_err(failed)?;
        let length = lengths[0];
        let features = features.to_vec();
        drop(outputs);

        let outputs = self
            .encoder
            .run(ort::inputs![
                "audio_signal" => Tensor::from_array((dims, features)).map_err(failed)?,
                "length" => Tensor::from_array(([1usize], vec![length])).map_err(failed)?,
            ])
            .map_err(failed)?;
        // [1, width, steps]: one column per 80 ms.
        let (shape, encoded) = outputs["outputs"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        let (width, steps) = (shape[1] as usize, shape[2] as usize);
        let (_, lengths) = outputs["encoded_lengths"]
            .try_extract_tensor::<i64>()
            .map_err(failed)?;
        let steps = (lengths[0].max(0) as usize).min(steps);
        let columns: Vec<Vec<f32>> = (0..steps)
            .map(|t| {
                (0..width)
                    .map(|d| encoded[d * shape[2] as usize + t])
                    .collect()
            })
            .collect();
        drop(outputs);

        let mut tokens = Vec::new();
        let mut state = (vec![0f32; 2 * STATE], vec![0f32; 2 * STATE]);
        let mut last = self.blank as i32;
        let (mut t, mut emitted) = (0, 0);
        while t < steps {
            let outputs = self
                .decoder
                .run(ort::inputs![
                    "encoder_outputs" => Tensor::from_array(([1usize, width, 1], columns[t].clone())).map_err(failed)?,
                    "targets" => Tensor::from_array(([1usize, 1], vec![last])).map_err(failed)?,
                    "target_length" => Tensor::from_array(([1usize], vec![1i32])).map_err(failed)?,
                    "input_states_1" => Tensor::from_array(([2usize, 1, STATE], state.0.clone())).map_err(failed)?,
                    "input_states_2" => Tensor::from_array(([2usize, 1, STATE], state.1.clone())).map_err(failed)?,
                ])
                .map_err(failed)?;
            let (_, logits) = outputs["outputs"]
                .try_extract_tensor::<f32>()
                .map_err(failed)?;
            let (token, step) = choose(logits, self.vocab.len());
            if token != self.blank {
                let (_, one) = outputs["output_states_1"]
                    .try_extract_tensor::<f32>()
                    .map_err(failed)?;
                let (_, two) = outputs["output_states_2"]
                    .try_extract_tensor::<f32>()
                    .map_err(failed)?;
                state = (one.to_vec(), two.to_vec());
                tokens.push(token);
                last = token as i32;
                emitted += 1;
            }
            if step > 0 {
                t += step;
                emitted = 0;
            } else if token == self.blank || emitted >= MOST_PER_STEP {
                t += 1;
                emitted = 0;
            }
        }
        Ok(text(&tokens, &self.vocab))
    }
}

/// The token with the highest score, and the duration (steps to move on) with the highest.
fn choose(logits: &[f32], vocab: usize) -> (usize, usize) {
    let best = |scores: &[f32]| {
        scores
            .iter()
            .enumerate()
            .fold((0, f32::MIN), |b, (i, &s)| if s > b.1 { (i, s) } else { b })
            .0
    };
    let vocab = vocab.min(logits.len());
    (best(&logits[..vocab]), best(&logits[vocab..]))
}

/// `vocab.txt`: one "token id" a line.
fn parse_vocab(text: &str) -> Vec<String> {
    let mut vocab: Vec<(usize, String)> = text
        .lines()
        .filter_map(|line| {
            let (token, id) = line.rsplit_once(' ')?;
            Some((id.trim().parse().ok()?, token.to_owned()))
        })
        .collect();
    vocab.sort_by_key(|(id, _)| *id);
    vocab.into_iter().map(|(_, token)| token).collect()
}

/// The tokens as text: "▁" starts a word; `<unk>` and the like are left out.
fn text(tokens: &[usize], vocab: &[String]) -> String {
    let joined: String = tokens
        .iter()
        .filter_map(|&t| vocab.get(t))
        .filter(|t| !(t.starts_with('<') && t.ends_with('>')))
        .map(|t| t.replace('▁', " "))
        .collect();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_become_words() {
        let vocab = parse_vocab("<unk> 0\n▁Remem 1\nber 2\n▁tea 3\n. 4\n<blk> 5\n");
        assert_eq!(vocab[5], "<blk>");
        assert_eq!(text(&[1, 2, 3, 4, 0], &vocab), "Remember tea.");
        // Durations follow the tokens: [token scores..., duration scores...].
        assert_eq!(choose(&[0.1, 0.9, 0.2, 0.0, 3.0, 1.0], 3), (1, 1));
    }

    /// Parakeet on a spoken WAV file (16 kHz, 16-bit, mono), made with Windows' own speech:
    /// `EDITR_TEST_WAV=… EDITR_PARAKEET=… cargo test --release --lib parakeet_reads -- --ignored
    /// --nocapture`. Needs the model and the runtime downloaded.
    #[test]
    #[ignore]
    fn parakeet_reads_speech() {
        let wav = std::fs::read(std::env::var("EDITR_TEST_WAV").unwrap()).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let samples: Vec<f32> = wav[data..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| f32::from(i16::from_le_bytes(b)) / 32768.0)
            .collect();
        let model = std::path::PathBuf::from(std::env::var("EDITR_PARAKEET").unwrap());
        let runtime = crate::local::download::Asset::Runtime.dir(&crate::local::models_dir());
        let started = std::time::Instant::now();
        let mut parakeet = Parakeet::load(&model, &runtime).unwrap();
        eprintln!("loaded in {:?}", started.elapsed());
        for _ in 0..3 {
            let started = std::time::Instant::now();
            let text = parakeet.read(&samples).unwrap();
            eprintln!(
                "{:.1} s of speech read in {:?}: {text}",
                samples.len() as f32 / 16_000.0,
                started.elapsed()
            );
        }
        let text = parakeet.read(&samples).unwrap().to_lowercase();
        assert!(text.contains("may") && text.contains("tea"), "{text}");
    }
}
