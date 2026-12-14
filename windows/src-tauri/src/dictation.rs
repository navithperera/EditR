//! Dictation, the Windows side of the Mac's `Dictation.swift`: speech to text for chat messages
//! and Reorganize's instruction, in English. It listens only while switched on, and recognises on
//! this PC with Parakeet (`parakeet.rs`, downloaded once in Settings › On-Device AI), so what you
//! say never leaves it. Windows converts the microphone to Parakeet's 16 kHz mono; what has been
//! heard is read again every second, so the text fills in as you speak, as on the Mac.
//! The window hears `dictation` with `{target, text, listening, issue, talking}`, and
//! `dictation-level` with `{target, level}` about ten times a second while listening, for the
//! dictation meter and the Live button's bars.
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};

/// Parakeet hears 16,000 samples a second.
pub const RATE: usize = 16_000;
/// Longer dictation is read in parts this long, so each read stays quick.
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
/// `windows_speech` uses Windows speech recognition instead of Parakeet, as Settings › Voice says.
#[tauri::command]
pub fn dictation_start(
    handle: AppHandle,
    dictation: State<'_, Dictation>,
    target: String,
    listen: Option<Listen>,
    windows_speech: Option<bool>,
) -> Result<(), String> {
    let windows_speech = windows_speech.unwrap_or(false);
    let live = target
        .starts_with("live-")
        .then(|| listen.unwrap_or_default());
    use crate::local::download::Asset;
    let models = crate::local::models_dir();
    crate::local::download::forget_retired(&models);
    let (model, runtime) = (Asset::Speech.dir(&models), Asset::Runtime.dir(&models));
    if !windows_speech && (!Asset::Speech.installed(&models) || !Asset::Runtime.installed(&models))
    {
        return Err("Download Dictation in Settings › On-Device AI first.".into());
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
        let meter = |level: f32| {
            let _ = handle.emit("dictation-level", json!({"target": target, "level": level}));
        };
        let heard = |text: &str| say(text, true, "", false);
        let talking = || say("", true, "", true);
        let result = if windows_speech {
            listen_windows(&stop, live, &heard, &talking, &meter)
        } else {
            self::listen(&model, &runtime, &stop, live, &heard, &talking, &meter)
        };
        let (text, issue) = match result {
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
    runtime: &std::path::Path,
    stop: &Arc<AtomicBool>,
    live: Option<Listen>,
    heard: &dyn Fn(&str),
    talking: &dyn Fn(),
    meter: &dyn Fn(f32),
) -> Result<String, (String, String)> {
    let failed = |e: String| (String::new(), e);
    let reader = crate::parakeet::shared(model, runtime).map_err(failed)?;
    let read = |samples: &[f32]| {
        reader
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .read(samples)
    };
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
            let part = read(&samples[text.start..text.start + PART]);
            text.finish(&part.map_err(|e| (text.current(), e))?, PART);
        }
        let now = &samples[text.start.min(samples.len())..];
        if now.len() >= RATE / 2 {
            let part = read(now).map_err(|e| (text.current(), e))?;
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

/// Windows speech recognition, the opt-in alternative to Parakeet in Settings › Voice: fast and
/// streaming, but Windows sends the audio to Microsoft, and only works with Settings › Privacy &
/// security › Speech › Online speech recognition on. It reads English; Live ends at the owner's
/// pause, or when the talk key is let go. The microphone is still captured alongside, only for
/// the level meter.
#[cfg(windows)]
fn listen_windows(
    stop: &Arc<AtomicBool>,
    live: Option<Listen>,
    heard: &dyn Fn(&str),
    talking: &dyn Fn(),
    meter: &dyn Fn(f32),
) -> Result<String, (String, String)> {
    use windows::Foundation::TypedEventHandler;
    use windows::Media::SpeechRecognition::*;
    use windows::core::HSTRING;
    /// Windows' code for "Online speech recognition is off".
    const PRIVACY: i32 = 0x8004_5509_u32 as i32;
    let explain = |e: windows::core::Error| {
        if e.code().0 == PRIVACY {
            "Windows speech recognition needs Online speech recognition on, in Windows Settings › Privacy & security › Speech. Or choose Parakeet in Settings › Voice, which stays on this PC.".to_owned()
        } else {
            format!("Windows speech recognition couldn't start: {}", e.message())
        }
    };
    #[derive(Default)]
    struct Heard {
        done: String,
        guess: String,
        finished: bool,
        issue: Option<String>,
    }
    // Windows' speech objects need COM on this thread.
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        );
    }
    let state = Arc::new(Mutex::new(Heard::default()));
    let (key, one_turn) = (live.as_ref().and_then(|l| talk_key(&l.key)), live.is_some());
    let recognizer = (|| -> windows::core::Result<SpeechRecognizer> {
        let english = windows::Globalization::Language::CreateLanguage(&HSTRING::from("en-US"))?;
        let recognizer = SpeechRecognizer::Create(&english).or_else(|_| SpeechRecognizer::new())?;
        if let Some(listen) = &live {
            let pause = Duration::from_secs_f64(listen.pause.clamp(0.5, 3.));
            recognizer.Timeouts()?.SetEndSilenceTimeout(pause.into())?;
        }
        let compiled = recognizer.CompileConstraintsAsync()?.get()?;
        if compiled.Status()? != SpeechRecognitionResultStatus::Success {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                format!("{:?}", compiled.Status()?),
            ));
        }
        let guesses = state.clone();
        recognizer.HypothesisGenerated(&TypedEventHandler::new(
            move |_, args: windows::core::Ref<SpeechRecognitionHypothesisGeneratedEventArgs>| {
                let text = args.ok()?.Hypothesis()?.Text()?.to_string();
                guesses.lock().unwrap().guess = text;
                Ok(())
            },
        ))?;
        let session = recognizer.ContinuousRecognitionSession()?;
        let results = state.clone();
        session.ResultGenerated(
            &TypedEventHandler::new(
                move |_,
                      args: windows::core::Ref<
                    SpeechContinuousRecognitionResultGeneratedEventArgs,
                >| {
                    let result = args.ok()?.Result()?;
                    let text = result.Text()?.to_string();
                    let mut heard = results.lock().unwrap();
                    heard.guess.clear();
                    if !text.trim().is_empty() {
                        heard.done = joined(&heard.done, &text);
                        if one_turn {
                            heard.finished = true;
                        }
                    }
                    Ok(())
                },
            ),
        )?;
        let ends = state.clone();
        session.Completed(&TypedEventHandler::new(
            move |_, args: windows::core::Ref<SpeechContinuousRecognitionCompletedEventArgs>| {
                let status = args.ok()?.Status()?;
                let mut heard = ends.lock().unwrap();
                heard.finished = true;
                if status != SpeechRecognitionResultStatus::Success
                    && status != SpeechRecognitionResultStatus::UserCanceled
                    && status != SpeechRecognitionResultStatus::TimeoutExceeded
                {
                    heard.issue = Some(
                        if status == SpeechRecognitionResultStatus::MicrophoneUnavailable {
                            "No microphone was found. Connect one, then try again.".to_owned()
                        } else {
                            format!("Windows speech recognition stopped: {status:?}")
                        },
                    );
                }
                Ok(())
            },
        ))?;
        Ok(recognizer)
    })()
    .map_err(|e| (String::new(), explain(e)))?;
    let session = recognizer
        .ContinuousRecognitionSession()
        .map_err(|e| (String::new(), explain(e)))?;

    // The microphone's level, for the meter, from EditR's own capture.
    let audio = Arc::new(Mutex::new(Vec::<f32>::new()));
    let microphone = {
        let (audio, stop) = (audio.clone(), stop.clone());
        std::thread::spawn(move || capture(&audio, &stop))
    };
    struct StopOnDrop(Arc<AtomicBool>);
    impl Drop for StopOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst)
        }
    }
    let _cleanup = StopOnDrop(stop.clone());
    let started = Instant::now();
    // Push to talk starts recognition when the key goes down; otherwise now.
    let mut running = false;
    if key.is_none() {
        session
            .StartAsync()
            .and_then(|a| a.get())
            .map_err(|e| (String::new(), explain(e)))?;
        running = true;
    }
    let mut shown = String::new();
    let mut held = false;
    loop {
        std::thread::sleep(Duration::from_millis(100));
        {
            let mut audio = audio.lock().unwrap();
            let len = audio.len();
            meter(level(&audio[len.saturating_sub(RATE / 10)..]));
            // Only the last moment is needed for the meter.
            if len > RATE {
                audio.drain(..len - RATE / 10);
            }
        }
        if let Some(key) = key {
            let down = key_down(key);
            if down && !held {
                held = true;
                talking();
                session
                    .StartAsync()
                    .and_then(|a| a.get())
                    .map_err(|e| (String::new(), explain(e)))?;
                running = true;
            } else if !down && held {
                break;
            }
        }
        let (now, finished) = {
            let heard = state.lock().unwrap();
            (joined(&heard.done, &heard.guess), heard.finished)
        };
        if now != shown {
            heard(&now);
            shown = now;
        }
        if finished
            || stop.load(Ordering::SeqCst)
            || started.elapsed() >= LONGEST
            || microphone.is_finished()
        {
            break;
        }
    }
    if running {
        // Stopping lets Windows finish what it was reading.
        let _ = session.StopAsync().and_then(|a| a.get());
    }
    stop.store(true, Ordering::SeqCst);
    let heard = state.lock().unwrap();
    let text = joined(&heard.done, &heard.guess);
    if let Some(issue) = &heard.issue {
        return Err((text, issue.clone()));
    }
    if let Ok(Err(issue)) = microphone.join() {
        return Err((text, issue));
    }
    Ok(text)
}

#[cfg(not(windows))]
fn listen_windows(
    _: &Arc<AtomicBool>,
    _: Option<Listen>,
    _: &dyn Fn(&str),
    _: &dyn Fn(),
    _: &dyn Fn(f32),
) -> Result<String, (String, String)> {
    Err((
        String::new(),
        "Windows speech recognition needs Windows.".into(),
    ))
}
