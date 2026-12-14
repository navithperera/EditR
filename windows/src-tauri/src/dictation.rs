//! Dictation, the Windows side of the Mac's `Dictation.swift`: speech to text for chat messages
//! and Reorganize's instruction. It listens only while switched on, and recognises on this PC with
//! Whisper (whisper.cpp and the base model, downloaded once in Settings › On-Device AI), so what
//! you say never leaves it. Windows converts the microphone to Whisper's 16 kHz mono; what has been
//! heard is read again every second and a half, so the text fills in as you speak, as on the Mac.
//! The window hears `dictation` with `{target, text, listening, issue}`.
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// Whisper reads 16,000 samples a second.
const RATE: usize = 16_000;
/// Whisper hears at most 30 seconds at once; longer dictation is read in parts this long.
const PART: usize = 25 * RATE;
/// How often what has been heard is read again.
const EVERY: Duration = Duration::from_millis(1500);
/// Dictation stops by itself after this long, as a guard against a forgotten microphone.
const LONGEST: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct Dictation {
    /// The session listening now: what it's for and how to stop it.
    session: Mutex<Option<(String, Arc<AtomicBool>)>>,
}

/// Start listening for `target` ("chat" or "reorganize"); a session for another target stops.
#[tauri::command]
pub fn dictation_start(
    handle: AppHandle,
    dictation: State<'_, Dictation>,
    target: String,
) -> Result<(), String> {
    let model = crate::local::download::Asset::Whisper.dir(&crate::local::models_dir());
    if !crate::local::download::Asset::Whisper.installed(&crate::local::models_dir()) {
        return Err(
            "Download Dictation in Settings › On-Device AI first. It's about 150 MB.".into(),
        );
    }
    let stop = Arc::new(AtomicBool::new(false));
    if let Some((_, old)) = dictation
        .session
        .lock()
        .unwrap()
        .replace((target.clone(), stop.clone()))
    {
        old.store(true, Ordering::SeqCst);
    }
    std::thread::spawn(move || {
        let say = |text: &str, listening: bool, issue: &str| {
            let _ = handle.emit(
                "dictation",
                json!({"target": target, "text": text, "listening": listening, "issue": issue}),
            );
        };
        say("", true, "");
        let (text, issue) = match listen(
            &model.join("ggml-base.bin"),
            &stop,
            target.starts_with("live-"),
            &|text| say(text, true, ""),
        ) {
            Ok(text) => (text, String::new()),
            Err((text, issue)) => (text, issue),
        };
        // Clear the session unless a newer one replaced it.
        {
            let state: State<Dictation> = tauri::Manager::state(&handle);
            let mut session = state.session.lock().unwrap();
            if session.as_ref().is_some_and(|(_, s)| Arc::ptr_eq(s, &stop)) {
                *session = None;
            }
        }
        say(&text, false, &issue);
    });
    Ok(())
}

/// Stop listening; the last of what was said is still read.
#[tauri::command]
pub fn dictation_stop(dictation: State<'_, Dictation>, target: Option<String>) {
    let mut session = dictation.session.lock().unwrap();
    if let Some((_, stop)) = session.take_if(|(id, _)| target.as_ref().is_none_or(|t| t == id)) {
        stop.store(true, Ordering::SeqCst);
    }
}

/// Listen until `stop`, reporting the text so far; returns the final text, or it and the reason
/// listening ended early.
fn listen(
    model: &std::path::Path,
    stop: &Arc<AtomicBool>,
    live_turn: bool,
    heard: &dyn Fn(&str),
) -> Result<String, (String, String)> {
    let failed = |e: String| (String::new(), e);
    let reader = Reader::load(model).map_err(failed)?;
    let audio = Arc::new(Mutex::new(Vec::<f32>::new()));
    let microphone = {
        let (audio, stop) = (audio.clone(), stop.clone());
        std::thread::spawn(move || capture(&audio, &stop))
    };
    let started = Instant::now();
    let mut text = Transcript::default();
    let mut read = 0;
    let mut voice = VoiceGate::default();
    struct StopOnDrop(Arc<AtomicBool>);
    impl Drop for StopOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst)
        }
    }
    let _cleanup = StopOnDrop(stop.clone());
    loop {
        let ended = stop.load(Ordering::SeqCst) || microphone.is_finished();
        if !ended {
            std::thread::sleep(Duration::from_millis(100));
            if live_turn && voice.finished(&audio.lock().unwrap()) {
                stop.store(true, Ordering::SeqCst);
                continue;
            }
            if live_turn && started.elapsed() >= Duration::from_secs(60) {
                stop.store(true, Ordering::SeqCst);
                let _ = microphone.join();
                return Err((text.current(), "Live listening timed out.".into()));
            }
            if started.elapsed() >= LONGEST {
                stop.store(true, Ordering::SeqCst);
            }
            if started.elapsed().as_millis() < (read as u128 + 1) * EVERY.as_millis() {
                continue;
            }
        }
        read += 1;
        let samples = audio.lock().unwrap().clone();
        // Finish each full part, then read the one being spoken.
        while samples.len() >= text.start + PART {
            let part = reader.read(&samples[text.start..text.start + PART]);
            text.finish(&part.map_err(|e| (text.current(), e))?, PART);
        }
        let live = &samples[text.start.min(samples.len())..];
        if live.len() >= RATE / 2 {
            let part = reader.read(live).map_err(|e| (text.current(), e))?;
            text.live = part;
        }
        heard(&text.current());
        if ended {
            stop.store(true, Ordering::SeqCst);
            return match microphone.join() {
                Ok(Err(issue)) => Err((text.current(), issue)),
                _ => Ok(text.current()),
            };
        }
    }
}

// Live only. Require sustained speech before 1.1 seconds of quiet. Process
// each 20 ms frame once, even if transcription blocked for several seconds.
#[derive(Default)]
struct VoiceGate {
    through: usize,
    voiced: usize,
    quiet: usize,
}
impl VoiceGate {
    fn finished(&mut self, samples: &[f32]) -> bool {
        const N: usize = RATE / 50;
        for block in samples[self.through..].as_chunks::<N>().0 {
            self.through += N;
            if block.iter().map(|s| s * s).sum::<f32>() > N as f32 * 0.0001 {
                self.voiced += 1;
                self.quiet = 0;
            } else {
                self.quiet += 1;
                if self.quiet >= 55 && self.voiced < 10 {
                    self.voiced = 0
                }
            }
        }
        self.voiced >= 10 && self.quiet >= 55
    }
}
#[test]
fn live_ignores_silence_until_speech() {
    let mut gate = VoiceGate::default();
    let mut samples = vec![0.; RATE * 2];
    assert!(!gate.finished(&samples));
    samples.extend(vec![0.2; RATE]);
    samples.extend(vec![0.; RATE]);
    assert!(!gate.finished(&samples));
    samples.extend(vec![0.; RATE / 10]);
    assert!(gate.finished(&samples));
}

/// What has been heard: finished parts, and the part being spoken.
#[derive(Default)]
struct Transcript {
    done: String,
    live: String,
    /// The first sample of the part being spoken.
    start: usize,
}

impl Transcript {
    fn finish(&mut self, part: &str, length: usize) {
        self.done = joined(&self.done, part);
        self.live.clear();
        self.start += length;
    }
    fn current(&self) -> String {
        joined(&self.done, &self.live)
    }
}

fn joined(a: &str, b: &str) -> String {
    match (a.trim(), b.trim()) {
        ("", b) => b.to_owned(),
        (a, "") => a.to_owned(),
        (a, b) => format!("{a} {b}"),
    }
}

/// Whisper's segments as plain text, without its notes about sounds: "[BLANK_AUDIO]",
/// "(wind blowing)", "[Music]", "*laughs*".
fn plain(segments: &[String]) -> String {
    let mut text = String::new();
    for segment in segments {
        let s = segment.trim();
        let note = |open: char, close: char| s.starts_with(open) && s.ends_with(close);
        if s.is_empty() || note('[', ']') || note('(', ')') || note('*', '*') {
            continue;
        }
        text = joined(&text, s);
    }
    text
}

/// whisper.cpp with the model loaded, in the language Windows is set to when Whisper knows it.
struct Reader {
    context: whisper_rs::WhisperContext,
    language: Option<String>,
}

impl Reader {
    fn load(model: &std::path::Path) -> Result<Reader, String> {
        static QUIET: std::sync::Once = std::sync::Once::new();
        // Keep whisper.cpp's progress notes off the console.
        QUIET.call_once(whisper_rs::install_logging_hooks);
        let context = whisper_rs::WhisperContext::new_with_params(
            model,
            whisper_rs::WhisperContextParameters::default(),
        )
        .map_err(|e| format!("The dictation model couldn't load: {e}"))?;
        let language = windows_language().filter(|l| whisper_rs::get_lang_id(l).is_some());
        Ok(Reader { context, language })
    }

    fn read(&self, samples: &[f32]) -> Result<String, String> {
        let mut state = self.context.create_state().map_err(|e| e.to_string())?;
        let mut params =
            whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(self.language.as_deref().unwrap_or("auto")));
        params.set_n_threads(
            std::thread::available_parallelism()
                .map(|n| n.get().min(8) as i32)
                .unwrap_or(4),
        );
        params.set_no_context(true);
        params.set_no_timestamps(true);
        params.set_suppress_blank(true);
        params.set_suppress_nst(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        state
            .full(params, samples)
            .map_err(|e| format!("Dictation couldn't read what was said: {e}"))?;
        let segments: Vec<String> = (0..state.full_n_segments())
            .filter_map(|i| state.get_segment(i))
            .filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned()))
            .collect();
        Ok(plain(&segments))
    }
}

/// The two-letter code of Windows' display language, such as "en" or "pt".
fn windows_language() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        let mut name = [0u16; 85];
        let n = windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name);
        if n <= 1 {
            return None;
        }
        let name = String::from_utf16_lossy(&name[..n as usize - 1]);
        name.split('-').next().map(|l| l.to_lowercase())
    }
    #[cfg(not(windows))]
    None
}

/// Record the default microphone into `audio` as 16 kHz mono until `stop`.
#[cfg(windows)]
fn capture(audio: &Mutex<Vec<f32>>, stop: &AtomicBool) -> Result<(), String> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    let denied = |e: windows::core::Error| {
        if e.code() == windows::Win32::Foundation::E_ACCESSDENIED {
            "Windows isn't letting EditR use the microphone. Turn on “Let desktop apps access your microphone” in Settings › Privacy & security › Microphone.".to_owned()
        } else {
            format!("The microphone couldn't start: {}", e.message())
        }
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(denied)?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .map_err(|_| "No microphone was found. Connect one, then try again.".to_owned())?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(denied)?;
        // 32-bit float, one channel, 16 kHz; Windows converts whatever the microphone gives.
        let format = WAVEFORMATEX {
            wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
            nChannels: 1,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * 4,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                20_000_000, // a 2-second buffer, in 100-nanosecond units
                0,
                &format,
                None,
            )
            .map_err(denied)?;
        let reader: IAudioCaptureClient = client.GetService().map_err(denied)?;
        client.Start().map_err(denied)?;
        let result = (|| -> windows::core::Result<()> {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(30));
                while reader.GetNextPacketSize()? > 0 {
                    let mut data = std::ptr::null_mut();
                    let mut frames = 0u32;
                    let mut flags = 0u32;
                    reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let mut audio = audio.lock().unwrap();
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        audio.extend(std::iter::repeat_n(0.0, frames as usize));
                    } else {
                        audio.extend_from_slice(std::slice::from_raw_parts(
                            data as *const f32,
                            frames as usize,
                        ));
                    }
                    drop(audio);
                    reader.ReleaseBuffer(frames)?;
                }
            }
            Ok(())
        })();
        let _ = client.Stop();
        result.map_err(|e| format!("The microphone stopped: {}", e.message()))
    }
}

#[cfg(not(windows))]
fn capture(_: &Mutex<Vec<f32>>, _: &AtomicBool) -> Result<(), String> {
    Err("Dictation needs Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_about_sounds_are_left_out() {
        let segments = [
            " [BLANK_AUDIO]",
            " Remember that Priya's",
            "(wind blowing)",
            " birthday is in May.",
            "*laughs*",
        ]
        .map(String::from);
        assert_eq!(
            plain(&segments),
            "Remember that Priya's birthday is in May."
        );
        assert_eq!(plain(&[" [Music]".into()]), "");
    }

    /// Whisper on a spoken WAV file (16 kHz, 16-bit, mono), made with Windows' own speech:
    /// `EDITR_TEST_WAV=… cargo test --lib heard_speech -- --ignored`. Needs the Whisper download.
    #[test]
    #[ignore]
    fn heard_speech_is_read() {
        let wav = std::fs::read(std::env::var("EDITR_TEST_WAV").unwrap()).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let samples: Vec<f32> = wav[data..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| f32::from(i16::from_le_bytes(b)) / 32768.0)
            .collect();
        let model = crate::local::download::Asset::Whisper
            .dir(&crate::local::models_dir())
            .join("ggml-base.bin");
        let reader = Reader::load(&model).unwrap();
        let started = Instant::now();
        let text = reader.read(&samples).unwrap();
        eprintln!(
            "{:.1} s of speech read in {:?}: {text}",
            samples.len() as f32 / RATE as f32,
            started.elapsed()
        );
        let lower = text.to_lowercase();
        assert!(lower.contains("may") && lower.contains("tea"), "{text}");
    }

    #[test]
    fn long_dictation_is_read_in_parts() {
        let mut text = Transcript {
            live: "First part".into(),
            ..Default::default()
        };
        assert_eq!(text.current(), "First part");
        text.finish("First part, finished.", PART);
        assert_eq!(text.start, PART);
        assert_eq!(text.current(), "First part, finished.");
        text.live = "and more".into();
        assert_eq!(text.current(), "First part, finished. and more");
    }
}
