//! ONNX Runtime GenAI, loaded at run time from the runtime folder beside the models, so the
//! installer stays small and EditR runs without it until the owner downloads the on-device AI.
//! Only the handful of C calls EditR needs are bound: load a model on DirectML, apply its chat
//! template, and generate greedily, optionally held to a JSON schema (the way Apple's guided
//! generation holds the Mac's model to a Swift type).
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

type Handle = *mut c_void;
/// An `OgaResult*`: null on success, else an error to read and free.
type Status = Handle;

macro_rules! api {
    ($($field:ident: $symbol:literal fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        #[allow(non_snake_case)]
        struct Api {
            $($field: unsafe extern "system" fn($($arg),*) $(-> $ret)?,)*
        }
        impl Api {
            /// Every function, or the first one the DLL lacks.
            unsafe fn bind(library: windows::Win32::Foundation::HMODULE) -> Result<Api, String> {
                use windows::Win32::System::LibraryLoader::GetProcAddress;
                unsafe {
                    Ok(Api {
                        $($field: std::mem::transmute::<
                            unsafe extern "system" fn() -> isize,
                            unsafe extern "system" fn($($arg),*) $(-> $ret)?,
                        >(
                            GetProcAddress(library, windows::core::PCSTR(concat!($symbol, "\0").as_ptr()))
                                .ok_or(concat!("The on-device AI's runtime lacks ", $symbol, "."))?,
                        ),)*
                    })
                }
            }
        }
    };
}

api! {
    result_error: "OgaResultGetError" fn(Handle) -> *const c_char;
    destroy_result: "OgaDestroyResult" fn(Handle);
    destroy_string: "OgaDestroyString" fn(*const c_char);
    create_config: "OgaCreateConfig" fn(*const c_char, *mut Handle) -> Status;
    clear_providers: "OgaConfigClearProviders" fn(Handle) -> Status;
    append_provider: "OgaConfigAppendProvider" fn(Handle, *const c_char) -> Status;
    set_provider_option: "OgaConfigSetProviderOption" fn(Handle, *const c_char, *const c_char, *const c_char) -> Status;
    destroy_config: "OgaDestroyConfig" fn(Handle);
    create_model: "OgaCreateModelFromConfig" fn(Handle, *mut Handle) -> Status;
    destroy_model: "OgaDestroyModel" fn(Handle);
    create_tokenizer: "OgaCreateTokenizer" fn(Handle, *mut Handle) -> Status;
    destroy_tokenizer: "OgaDestroyTokenizer" fn(Handle);
    chat_template: "OgaTokenizerApplyChatTemplate" fn(Handle, *const c_char, *const c_char, *const c_char, bool, *mut *const c_char) -> Status;
    create_sequences: "OgaCreateSequences" fn(*mut Handle) -> Status;
    destroy_sequences: "OgaDestroySequences" fn(Handle);
    sequence_length: "OgaSequencesGetSequenceCount" fn(Handle, usize) -> usize;
    encode: "OgaTokenizerEncode" fn(Handle, *const c_char, Handle) -> Status;
    create_params: "OgaCreateGeneratorParams" fn(Handle, *mut Handle) -> Status;
    destroy_params: "OgaDestroyGeneratorParams" fn(Handle);
    set_number: "OgaGeneratorParamsSetSearchNumber" fn(Handle, *const c_char, f64) -> Status;
    set_guidance: "OgaGeneratorParamsSetGuidance" fn(Handle, *const c_char, *const c_char, bool) -> Status;
    create_generator: "OgaCreateGenerator" fn(Handle, Handle, *mut Handle) -> Status;
    destroy_generator: "OgaDestroyGenerator" fn(Handle);
    append_tokens: "OgaGenerator_AppendTokenSequences" fn(Handle, Handle) -> Status;
    is_done: "OgaGenerator_IsDone" fn(Handle) -> bool;
    next_token: "OgaGenerator_GenerateNextToken" fn(Handle) -> Status;
    next_tokens: "OgaGenerator_GetNextTokens" fn(Handle, *mut *const i32, *mut usize) -> Status;
    create_stream: "OgaCreateTokenizerStream" fn(Handle, *mut Handle) -> Status;
    destroy_stream: "OgaDestroyTokenizerStream" fn(Handle);
    decode: "OgaTokenizerStreamDecode" fn(Handle, i32, *mut *const c_char) -> Status;
}

impl Api {
    /// Turn an `OgaResult*` into a Rust result, freeing it.
    fn check(&self, status: Status) -> Result<(), String> {
        if status.is_null() {
            return Ok(());
        }
        unsafe {
            let text = (self.result_error)(status);
            let message = if text.is_null() {
                "The on-device AI failed.".to_owned()
            } else {
                CStr::from_ptr(text).to_string_lossy().into_owned()
            };
            (self.destroy_result)(status);
            Err(message)
        }
    }
}

/// Frees a GenAI object when it goes out of scope.
struct Owned<'a> {
    handle: Handle,
    free: unsafe extern "system" fn(Handle),
    _api: std::marker::PhantomData<&'a Api>,
}
impl Drop for Owned<'_> {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe { (self.free)(self.handle) }
        }
    }
}
fn owned(handle: Handle, free: unsafe extern "system" fn(Handle)) -> Owned<'static> {
    Owned {
        handle,
        free,
        _api: std::marker::PhantomData,
    }
}

fn c(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| "The text has a zero byte in it.".to_owned())
}

/// A loaded model and its tokenizer. Generating is serialized by the caller; GenAI objects may be
/// used from any thread, one at a time.
pub struct Model {
    api: Arc<Api>,
    model: Handle,
    tokenizer: Handle,
}
unsafe impl Send for Model {}
unsafe impl Sync for Model {}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe {
            (self.api.destroy_tokenizer)(self.tokenizer);
            (self.api.destroy_model)(self.model);
        }
    }
}

/// What one reply is asked for.
pub struct Request<'a> {
    /// Chat messages as JSON: `[{"role": "system", "content": …}, {"role": "user", …}]`.
    pub messages: &'a str,
    /// A JSON schema the reply must follow, or none for free text.
    pub schema: Option<&'a str>,
    pub max_tokens: usize,
    /// Set to stop generating; what was generated so far is returned.
    pub stop: Option<&'a AtomicBool>,
}

impl Model {
    /// Load the runtime from `runtime` and the model in `dir` on DirectML with the graphics card
    /// whose LUID is `card` ("high:low", from [`super::gpu`]), or on the processor without one.
    pub fn load(runtime: &Path, dir: &Path, card: Option<&str>) -> Result<Model, String> {
        let api = Arc::new(load_api(runtime)?);
        let dir = c(&dir.to_string_lossy())?;
        unsafe {
            let mut config: Handle = std::ptr::null_mut();
            api.check((api.create_config)(dir.as_ptr(), &mut config))?;
            let config = owned(config, api.destroy_config);
            api.check((api.clear_providers)(config.handle))?;
            if let Some(luid) = card {
                api.check((api.append_provider)(config.handle, c"dml".as_ptr()))?;
                let luid = c(luid)?;
                api.check((api.set_provider_option)(
                    config.handle,
                    c"dml".as_ptr(),
                    c"luid".as_ptr(),
                    luid.as_ptr(),
                ))?;
            }
            let mut model: Handle = std::ptr::null_mut();
            api.check((api.create_model)(config.handle, &mut model))?;
            let mut tokenizer: Handle = std::ptr::null_mut();
            if let Err(error) = api.check((api.create_tokenizer)(model, &mut tokenizer)) {
                (api.destroy_model)(model);
                return Err(error);
            }
            Ok(Model {
                api,
                model,
                tokenizer,
            })
        }
    }

    /// One reply, greedy, in at most `max_tokens` new tokens.
    pub fn generate(&self, request: &Request) -> Result<String, String> {
        let api = &*self.api;
        let messages = c(request.messages)?;
        unsafe {
            let mut prompt: *const c_char = std::ptr::null();
            api.check((api.chat_template)(
                self.tokenizer,
                std::ptr::null(),
                messages.as_ptr(),
                std::ptr::null(),
                true,
                &mut prompt,
            ))?;
            let prompt_text = CStr::from_ptr(prompt).to_owned();
            (api.destroy_string)(prompt);

            let mut sequences: Handle = std::ptr::null_mut();
            api.check((api.create_sequences)(&mut sequences))?;
            let sequences = owned(sequences, api.destroy_sequences);
            api.check((api.encode)(
                self.tokenizer,
                prompt_text.as_ptr(),
                sequences.handle,
            ))?;
            let prompt_tokens = (api.sequence_length)(sequences.handle, 0);

            let mut params: Handle = std::ptr::null_mut();
            api.check((api.create_params)(self.model, &mut params))?;
            let params = owned(params, api.destroy_params);
            api.check((api.set_number)(
                params.handle,
                c"max_length".as_ptr(),
                (prompt_tokens + request.max_tokens) as f64,
            ))?;
            if let Some(schema) = request.schema {
                let schema = c(schema)?;
                api.check((api.set_guidance)(
                    params.handle,
                    c"json_schema".as_ptr(),
                    schema.as_ptr(),
                    false,
                ))?;
            }
            let mut generator: Handle = std::ptr::null_mut();
            api.check((api.create_generator)(
                self.model,
                params.handle,
                &mut generator,
            ))?;
            let generator = owned(generator, api.destroy_generator);
            api.check((api.append_tokens)(generator.handle, sequences.handle))?;

            let mut stream: Handle = std::ptr::null_mut();
            api.check((api.create_stream)(self.tokenizer, &mut stream))?;
            let stream = owned(stream, api.destroy_stream);
            let mut out = Vec::new();
            let mut count = 0;
            while !(api.is_done)(generator.handle) && count < request.max_tokens {
                if request.stop.is_some_and(|s| s.load(Ordering::SeqCst)) {
                    break;
                }
                api.check((api.next_token)(generator.handle))?;
                let mut tokens: *const i32 = std::ptr::null();
                let mut length = 0usize;
                api.check((api.next_tokens)(
                    generator.handle,
                    &mut tokens,
                    &mut length,
                ))?;
                if length == 0 || tokens.is_null() {
                    break;
                }
                let mut piece: *const c_char = std::ptr::null();
                api.check((api.decode)(stream.handle, *tokens, &mut piece))?;
                if !piece.is_null() {
                    out.extend_from_slice(CStr::from_ptr(piece).to_bytes());
                }
                count += 1;
            }
            Ok(String::from_utf8_lossy(&out).into_owned())
        }
    }
}

/// Load `onnxruntime-genai.dll` from the runtime folder, letting it find `onnxruntime.dll` and
/// `DirectML.dll` beside it rather than older copies elsewhere on the PC.
fn load_api(runtime: &Path) -> Result<Api, String> {
    use windows::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let path = runtime.join("onnxruntime-genai.dll");
    if !path.is_file() {
        return Err("The on-device AI isn't downloaded yet.".into());
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    unsafe {
        let library = LoadLibraryExW(
            windows::core::PCWSTR(wide.as_ptr()),
            None,
            LOAD_WITH_ALTERED_SEARCH_PATH,
        )
        .map_err(|e| format!("The on-device AI's runtime couldn't load: {e}"))?;
        // The library stays loaded for the rest of the run: models hold pointers into it.
        Api::bind(library)
    }
}
