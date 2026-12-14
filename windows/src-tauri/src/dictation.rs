//! Dictation, the Windows side of the Mac's `Dictation.swift`: speech to text for chat messages
//! and Reorganize's instruction. It listens only while switched on, and recognises on this PC with
//! Whisper (whisper.cpp and the base model, downloaded once in Settings › On-Device AI), so what
//! you say never leaves it. Windows converts the microphone to Whisper's 16 kHz mono; what has been
//! heard is read again every second, so the text fills in as you speak, as on the Mac.
//! The window hears `dictation` with `{target, text, listening, issue, talking}`, and
//! `dictation-level` with `{target, level}` about ten times a second while listening, for the
//! dictation meter and the Live button's bars.
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// Whisper reads 16,000 samples a second.
const RATE: usize = 16_000;
/// Whisper hears at most 30 seconds at once; longer dictation is read in parts this long.
const PART: usize = 25 * RATE;
/// How often what has been heard is read again, while the owner speaks.
const EVERY: Duration = Duration::from_millis(1000);
/// Dictation stops by itself after this long, as a guard against a forgotten microphone.
const LONGEST: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub struct Dictation {
    /// The session listening now: what it's for and how to stop it.
    session: Mutex<Option<(String, Arc<AtomicBool>)>>,
}

/// How Live listens, from Settings › Voice, as the Mac's `LiveVoice`.
#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Listen {
    /// Hands-free, only a voice clearly louder than the room starts listening.
    #[serde(default = "yes")]
    near: bool,
    /// How readily the microphone hears speech, from 0 (only clear, close speech) to 1.
    #[serde(default = "middle")]
    sensitivity: f64,
    /// Seconds of quiet that end what the owner is saying.
    #[serde(default = "usual_pause")]
    pause: f64,
    /// Push to talk: "rightCtrl" or "rightAlt" is held while the owner speaks; empty is hands-free.
    #[serde(default)]
    key: String,
}
fn yes() -> bool {
    true
}
fn middle() -> f64 {
    0.5
}
fn usual_pause() -> f64 {
    1.1
}
impl Default for Listen {
    fn default() -> Self {
        Listen {
            near: true,
            sensitivity: 0.5,
            pause: 1.1,
            key: String::new(),
        }
    }
}

/// Start listening for `target` ("chat" or "reorganize"); a session for another target stops.
/// Live targets ("live-…") end when the owner pauses, or lets go of the talk key, as `listen` says.
#[tauri::command]
pub fn dictation_start(
    handle: AppHandle,
    dictation: State<'_, Dictation>,
    target: String,
    listen: Option<Listen>,
) -> Result<(), String> {
    let live = target
        .starts_with("live-")
        .then(|| listen.unwrap_or_default());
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
        let say = |text: &str, listening: bool, issue: &str, talking: bool| {
            let _ = handle.emit(
                "dictation",
                json!({"target": target, "text": text, "listening": listening, "issue": issue, "talking": talking}),
            );
        };
        say("", true, "", false);
        let (text, issue) = match self::listen(
            &model.join("ggml-base.bin"),
            &stop,
            live,
            &|text| say(text, true, "", false),
            &|| say("", true, "", true),
            &|level| {
                let _ = handle.emit("dictation-level", json!({"target": target, "level": level}));
            },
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
        say(&text, false, &issue, false);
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
/// listening ended early. Live listens for one utterance: it starts when the voice gate (or the
/// talk key) says the owner speaks, and ends at their pause (or when the key is let go); only
/// that stretch is read. `talking` is told when the talk key goes down.
fn listen(
    model: &std::path::Path,
    stop: &Arc<AtomicBool>,
    live: Option<Listen>,
    heard: &dyn Fn(&str),
    talking: &dyn Fn(),
    meter: &dyn Fn(f32),
) -> Result<String, (String, String)> {
    let failed = |e: String| (String::new(), e);
    let reader = Reader::shared(model).map_err(failed)?;
    let audio = Arc::new(Mutex::new(Vec::<f32>::new()));
    let microphone = {
        let (audio, stop) = (audio.clone(), stop.clone());
        std::thread::spawn(move || capture(&audio, &stop))
    };
    let started = Instant::now();
    let mut text = Transcript::default();
    let mut last_read = Instant::now();
    let key = live.as_ref().and_then(|l| talk_key(&l.key));
    let mut voice = live.as_ref().map(VoiceActivity::new);
    // Dictation reads everything; Live only once the owner speaks.
    let mut speaking = live.is_none();
    let mut held = false;
    let mut metered = Instant::now();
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
            std::thread::sleep(Duration::from_millis(50));
            if started.elapsed() >= LONGEST {
                stop.store(true, Ordering::SeqCst);
                continue;
            }
            // The last tenth of a second's level, for the meter.
            if metered.elapsed() >= Duration::from_millis(100) {
                metered = Instant::now();
                let heard = {
                    let audio = audio.lock().unwrap();
                    level(&audio[audio.len().saturating_sub(RATE / 10)..])
                };
                meter(heard);
            }
            if let Some(key) = key {
                let down = key_down(key);
                if down && !held {
                    held = true;
                    speaking = true;
                    let len = audio.lock().unwrap().len();
                    text = Transcript {
                        start: len.saturating_sub(PREROLL),
                        ..Default::default()
                    };
                    last_read = Instant::now();
                    talking();
                } else if !down && held {
                    stop.store(true, Ordering::SeqCst);
                    continue;
                }
            } else if let Some(voice) = voice.as_mut() {
                let event = voice.process(&audio.lock().unwrap());
                match event {
                    Some(Voice::Started(at)) => {
                        speaking = true;
                        text = Transcript {
                            start: at.saturating_sub(PREROLL),
                            ..Default::default()
                        };
                        last_read = Instant::now();
                    }
                    Some(Voice::Ended) => {
                        stop.store(true, Ordering::SeqCst);
                        continue;
                    }
                    // Someone across the room, or a stray sound: forget it and listen on.
                    Some(Voice::Dropped) => {
                        speaking = false;
                        heard("");
                    }
                    None => {}
                }
            }
            if !speaking || last_read.elapsed() < EVERY {
                continue;
            }
        }
        if !speaking {
            // Live ended before the owner said anything.
            stop.store(true, Ordering::SeqCst);
            return match microphone.join() {
                Ok(Err(issue)) => Err((String::new(), issue)),
                _ => Ok(String::new()),
            };
        }
        last_read = Instant::now();
        let samples = audio.lock().unwrap().clone();
        // Finish each full part, then read the one being spoken.
        while samples.len() >= text.start + PART {
            let part = reader.read(&samples[text.start..text.start + PART], false);
            text.finish(&part.map_err(|e| (text.current(), e))?, PART);
        }
        let now = &samples[text.start.min(samples.len())..];
        if now.len() >= RATE / 2 {
            // While the owner speaks, a quick read; the last one, in full.
            let part = reader.read(now, !ended).map_err(|e| (text.current(), e))?;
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

/// A moment kept from before speech starts, so the first word isn't clipped.
const PREROLL: usize = RATE * 3 / 10;

/// The talk key's virtual-key code.
fn talk_key(name: &str) -> Option<u16> {
    match name {
        "rightCtrl" => Some(0xA3),
        "rightAlt" => Some(0xA5),
        _ => None,
    }
}

#[cfg(windows)]
fn key_down(key: u16) -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key.into()) < 0 }
}
#[cfg(not(windows))]
fn key_down(_: u16) -> bool {
    false
}

/// How loud, and for how long, a voice must be to count as the owner speaking: the Mac's
/// `VoiceActivity.Gate`, on its 0 to 1 level scale. The levels are about 4 dB lower than the
/// Mac's: Windows gives the microphone without the Mac's automatic gain, so a voice at a laptop
/// arrives quieter.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gate {
    /// Above the room's level.
    margin: f32,
    /// The least level that counts, whatever the room.
    least: f32,
    /// Seconds of that before an utterance starts.
    start: f64,
    /// Seconds of it an utterance needs in all, or it's dropped.
    body: f64,
}

impl Gate {
    /// Any clear voice.
    const USUAL: Gate = Gate {
        margin: 0.16,
        least: 0.26,
        start: 0.12,
        body: 0.,
    };
    /// Only a voice clearly louder than the room, held a moment: the owner at the PC, not
    /// people talking nearby.
    const NEAR: Gate = Gate {
        margin: 0.22,
        least: 0.34,
        start: 0.28,
        body: 0.45,
    };

    /// This gate made more or less sensitive: about ±5 dB and ±0.1 s from end to end.
    fn adjusted(self, sensitivity: f64) -> Gate {
        let more = (sensitivity.clamp(0., 1.) - 0.5) as f32;
        Gate {
            margin: (self.margin - more * 0.16).clamp(0.08, 0.4),
            least: (self.least - more * 0.24).clamp(0.2, 0.6),
            start: (self.start - more as f64 * 0.2).max(0.08),
            body: if self.body > 0. {
                (self.body - more as f64 * 0.5).max(0.15)
            } else {
                0.
            },
        }
    }
}

/// A frame's level, from 0 (−50 dB or quieter) to 1 (−10 dB or louder), as on the Mac.
fn level(frame: &[f32]) -> f32 {
    if frame.is_empty() {
        return 0.;
    }
    let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
    ((20. * rms.max(1e-6).log10() + 50.) / 40.).clamp(0., 1.)
}

enum Voice {
    /// The owner started speaking at this sample, the start of the loud stretch.
    Started(usize),
    /// They paused: what they said is done.
    Ended,
    /// What started as speech had too little near voice in it, and is forgotten.
    Dropped,
}

/// Live's voice activity: follows the room's level while quiet, and starts on a voice above it.
/// Each 50 ms frame is processed once, even if reading blocked for a while.
struct VoiceActivity {
    gate: Gate,
    pause: usize,
    floor: f32,
    through: usize,
    loud: usize,
    quiet: usize,
    loud_samples: usize,
    speaking: bool,
}

impl VoiceActivity {
    const FRAME: usize = RATE / 20;

    fn new(listen: &Listen) -> Self {
        let gate = if listen.near { Gate::NEAR } else { Gate::USUAL };
        VoiceActivity {
            gate: gate.adjusted(listen.sensitivity),
            pause: (listen.pause.clamp(0.5, 3.) * RATE as f64) as usize,
            floor: 0.15,
            through: 0,
            loud: 0,
            quiet: 0,
            loud_samples: 0,
            speaking: false,
        }
    }

    fn process(&mut self, samples: &[f32]) -> Option<Voice> {
        let g = self.gate;
        while self.through + Self::FRAME <= samples.len() {
            let frame = &samples[self.through..self.through + Self::FRAME];
            self.through += Self::FRAME;
            let level = level(frame);
            let near = level > (self.floor + g.margin).max(g.least);
            if !self.speaking {
                self.floor += (level - self.floor) * 0.03;
                self.loud = if near { self.loud + 1 } else { 0 };
                if (self.loud * Self::FRAME) as f64 >= RATE as f64 * g.start {
                    self.speaking = true;
                    self.quiet = 0;
                    self.loud_samples = self.loud * Self::FRAME;
                    return Some(Voice::Started(self.through - self.loud * Self::FRAME));
                }
                continue;
            }
            if near {
                self.loud_samples += Self::FRAME;
            }
            self.quiet = if level < self.floor + g.margin * 0.6 {
                self.quiet + Self::FRAME
            } else {
                0
            };
            if self.quiet >= self.pause {
                self.speaking = false;
                self.loud = 0;
                return Some(if self.loud_samples as f64 >= RATE as f64 * g.body {
                    Voice::Ended
                } else {
                    Voice::Dropped
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;

    /// Samples at a level on the 0 to 1 scale, for this many seconds.
    fn sound(level: f32, seconds: f64) -> Vec<f32> {
        let rms = 10f32.powf((level * 40. - 50.) / 20.);
        vec![rms; (seconds * RATE as f64) as usize]
    }
    fn events(listen: &Listen, parts: &[(f32, f64)]) -> Vec<&'static str> {
        let mut voice = VoiceActivity::new(listen);
        let mut samples = vec![];
        let mut out = vec![];
        for &(level, seconds) in parts {
            samples.extend(sound(level, seconds));
            while let Some(event) = voice.process(&samples) {
                out.push(match event {
                    Voice::Started(_) => "started",
                    Voice::Ended => "ended",
                    Voice::Dropped => "dropped",
                });
            }
        }
        out
    }

    #[test]
    fn silence_and_the_room_do_not_start_live() {
        let near = Listen::default();
        assert!(events(&near, &[(0., 3.)]).is_empty());
        // A steady room, then someone talking across it: not much louder than the room.
        assert!(events(&near, &[(0.35, 3.), (0.45, 2.), (0.35, 2.)]).is_empty());
        // Hands-free without the near-voice rule, the same voice counts.
        let usual = Listen {
            near: false,
            ..Listen::default()
        };
        assert_eq!(
            events(&usual, &[(0., 3.), (0.45, 1.), (0., 1.2)]),
            ["started", "ended"]
        );
    }

    #[test]
    fn a_close_voice_starts_and_a_pause_ends_it() {
        let near = Listen::default();
        assert_eq!(
            events(&near, &[(0.35, 3.), (0.9, 1.), (0.35, 1.)]),
            ["started"]
        );
        assert_eq!(
            events(&near, &[(0.35, 3.), (0.9, 1.), (0.35, 1.2)]),
            ["started", "ended"]
        );
        // A longer pause setting waits longer.
        let slow = Listen {
            pause: 2.5,
            ..Listen::default()
        };
        assert_eq!(events(&slow, &[(0., 1.), (0.9, 1.), (0., 2.)]), ["started"]);
        // A short burst is dropped, and listening goes on.
        assert_eq!(
            events(
                &near,
                &[(0., 1.), (0.9, 0.35), (0., 1.2), (0.9, 1.), (0., 1.2)]
            ),
            ["started", "dropped", "started", "ended"]
        );
    }

    #[test]
    fn sensitivity_moves_the_gate_within_bounds() {
        assert_eq!(Gate::NEAR.adjusted(0.5), Gate::NEAR);
        let keen = Gate::NEAR.adjusted(1.);
        let deaf = Gate::NEAR.adjusted(0.);
        assert!(keen.least < Gate::NEAR.least && deaf.least > Gate::NEAR.least);
        assert!(keen.start < deaf.start && keen.body >= 0.15);
        assert_eq!(Gate::USUAL.adjusted(1.).body, 0.);
        // A quieter voice starts Live only when the microphone is more sensitive.
        let quiet = [(0., 2.), (0.32, 1.), (0., 1.2)];
        assert!(
            events(
                &Listen {
                    near: false,
                    sensitivity: 0.,
                    ..Listen::default()
                },
                &quiet
            )
            .is_empty()
        );
        assert_eq!(
            events(
                &Listen {
                    near: false,
                    sensitivity: 1.,
                    ..Listen::default()
                },
                &quiet
            ),
            ["started", "ended"]
        );
        assert_eq!(talk_key("rightCtrl"), Some(0xA3));
        assert_eq!(talk_key(""), None);
    }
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
    /// The reader, loaded once and kept: Live listens again after every reply, and loading the
    /// model each time made the start of each turn slow.
    fn shared(model: &std::path::Path) -> Result<Arc<Reader>, String> {
        static KEPT: Mutex<Option<(std::path::PathBuf, Arc<Reader>)>> = Mutex::new(None);
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((path, reader)) = kept.as_ref()
            && path == model
        {
            return Ok(reader.clone());
        }
        let reader = Arc::new(Reader::load(model)?);
        *kept = Some((model.to_path_buf(), reader.clone()));
        Ok(reader)
    }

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

    /// Read `samples`. A `quick` read, for the text that fills in while the owner speaks, has
    /// Whisper look at only as much audio as there is, not its full 30 seconds, and skips its
    /// retries: several times faster, a little less exact.
    fn read(&self, samples: &[f32], quick: bool) -> Result<String, String> {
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
        if quick {
            // Whisper's encoder covers 30 seconds in 1,500 steps; two seconds to spare.
            let seconds = samples.len() / RATE + 2;
            params.set_audio_ctx((seconds * 50).clamp(256, 1500) as i32);
            params.set_temperature_inc(0.0);
        }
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
        let text = reader.read(&samples, false).unwrap();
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
