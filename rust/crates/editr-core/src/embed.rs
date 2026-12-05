//! Meaning-based vectors: Apple's NaturalLanguage framework on the Mac, and on Windows a small
//! multilingual model (multilingual-e5-small) that EditR downloads when the owner turns Search by
//! meaning on, run with ONNX Runtime from the same download. Vectors stay on each computer; they
//! are never written to the vault.
//!
//! On the Mac:
//! EditR uses `NLContextualEmbedding`, the transformer model that ships with macOS 14 and
//! later, and averages its token vectors into one vector per statement. It needs no model
//! download in EditR and almost nothing in the binary: the engine already links Foundation
//! and the Objective-C runtime and calls the framework through them. Loading the model takes
//! about 80 MB of memory for the life of the process; each statement takes 10 to 20 ms.
//!
//! `NLEmbedding.sentenceEmbedding` was measured too and missed obvious matches such as
//! "pulmonary COPD inhaler" for a lung statement, so it is not used. When the contextual
//! model's assets are not installed, search falls back to BM25 alone.
#[cfg(target_os = "macos")]
mod apple {
    use std::ffi::{CString, c_char, c_void};
    use std::sync::Mutex;

    type Id = *mut c_void;
    type Sel = *const c_void;
    #[link(name = "NaturalLanguage", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct NSRange {
        location: usize,
        length: usize,
    }
    /// `objc_msgSend` cast to the signature of the method being called.
    fn msg<F: Copy>() -> F {
        assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<usize>());
        unsafe { std::mem::transmute_copy(&(objc_msgSend as unsafe extern "C" fn())) }
    }
    fn sel(name: &str) -> Sel {
        let name = CString::new(name).unwrap();
        unsafe { sel_registerName(name.as_ptr()) }
    }
    fn class(name: &str) -> Id {
        let name = CString::new(name).unwrap();
        unsafe { objc_getClass(name.as_ptr()) }
    }
    unsafe fn string(text: &str) -> Id {
        let send: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = msg();
        let text = CString::new(text.replace('\0', " ")).unwrap();
        unsafe {
            send(
                class("NSString"),
                sel("stringWithUTF8String:"),
                text.as_ptr(),
            )
        }
    }

    /// The loaded model, retained for the life of the process. 0 means not loaded yet,
    /// 1 means unavailable.
    static MODEL: Mutex<usize> = Mutex::new(0);

    unsafe fn model() -> Option<Id> {
        let mut slot = MODEL.lock().unwrap_or_else(|e| e.into_inner());
        match *slot {
            0 => {}
            1 => return None,
            p => return Some(p as Id),
        }
        *slot = 1;
        let class = class("NLContextualEmbedding");
        if class.is_null() {
            return None;
        }
        let make: unsafe extern "C" fn(Id, Sel, Id) -> Id = msg();
        let e = unsafe { make(class, sel("contextualEmbeddingWithLanguage:"), string("en")) };
        if e.is_null() {
            return None;
        }
        let flag: unsafe extern "C" fn(Id, Sel) -> bool = msg();
        if !unsafe { flag(e, sel("hasAvailableAssets")) } {
            return None;
        }
        let load: unsafe extern "C" fn(Id, Sel, *mut Id) -> bool = msg();
        let mut error: Id = std::ptr::null_mut();
        if !unsafe { load(e, sel("loadWithError:"), &mut error) } {
            return None;
        }
        let retain: unsafe extern "C" fn(Id, Sel) -> Id = msg();
        unsafe { retain(e, sel("retain")) };
        *slot = e as usize;
        Some(e)
    }

    pub fn vectors(texts: &[&str]) -> Option<Vec<Vec<f32>>> {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let result = model().map(|e| {
                let result_for: unsafe extern "C" fn(Id, Sel, Id, Id, *mut Id) -> Id = msg();
                let token: unsafe extern "C" fn(Id, Sel, usize, *mut NSRange) -> Id = msg();
                let count: unsafe extern "C" fn(Id, Sel) -> usize = msg();
                let at: unsafe extern "C" fn(Id, Sel, usize) -> Id = msg();
                let double: unsafe extern "C" fn(Id, Sel) -> f64 = msg();
                let english = string("en");
                texts
                    .iter()
                    .map(|text| {
                        let inner = objc_autoreleasePoolPush();
                        let s = string(text);
                        let len = count(s, sel("length"));
                        let mut error: Id = std::ptr::null_mut();
                        let r = result_for(
                            e,
                            sel("embeddingResultForString:language:error:"),
                            s,
                            english,
                            &mut error,
                        );
                        let mut sum: Vec<f64> = vec![];
                        let mut tokens = 0;
                        let mut i = 0;
                        while !r.is_null() && i < len {
                            let mut range = NSRange::default();
                            let v = token(r, sel("tokenVectorAtIndex:tokenRange:"), i, &mut range);
                            if !v.is_null() {
                                let k = count(v, sel("count"));
                                if sum.is_empty() {
                                    sum = vec![0.0; k];
                                }
                                for (j, slot) in sum.iter_mut().enumerate().take(k) {
                                    *slot +=
                                        double(at(v, sel("objectAtIndex:"), j), sel("doubleValue"));
                                }
                                tokens += 1;
                            }
                            i = (range.location + range.length).max(i + 1);
                        }
                        objc_autoreleasePoolPop(inner);
                        sum.into_iter()
                            .map(|x| (x / tokens.max(1) as f64) as f32)
                            .collect()
                    })
                    .collect()
            });
            objc_autoreleasePoolPop(pool);
            result
        }
    }
}

/// multilingual-e5-small on Windows: 384 numbers per text, the mean of its token vectors.
#[cfg(windows)]
mod onnx {
    use std::path::PathBuf;
    use std::sync::Mutex;

    /// Where EditR for Windows keeps downloaded models: `EDITR_MODELS_DIR`, or
    /// `%LOCALAPPDATA%\EditR\Models`, as the app's downloader puts them.
    fn models_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("EDITR_MODELS_DIR") {
            return Some(PathBuf::from(dir));
        }
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("EditR")
                .join("Models"),
        )
    }

    struct Model {
        session: ort::session::Session,
        _environment: ort::environment::Environment,
        tokenizer: tokenizers::Tokenizer,
        /// Whether the model takes `token_type_ids` too.
        types: bool,
    }

    /// The loaded model; None inside once loading failed, so it isn't retried every search.
    static MODEL: Mutex<Option<Option<Model>>> = Mutex::new(None);

    fn load() -> Option<Model> {
        let dir = models_dir()?;
        let runtime = dir.join("runtime");
        let e5 = dir.join("e5-small");
        // Both downloads finished and were checked.
        if !runtime.join(".complete").is_file() || !e5.join(".complete").is_file() {
            return None;
        }
        // Nothing about what's searched leaves the PC: ONNX Runtime's telemetry stays off.
        let environment = ort::init_from(runtime.join("onnxruntime.dll"))
            .ok()?
            .with_name("editr")
            .with_telemetry(false)
            .build()
            .ok()?;
        let session = ort::session::Session::builder(&environment)
            .ok()?
            .with_intra_threads(2)
            .ok()?
            .commit_from_file(e5.join("model.onnx"))
            .ok()?;
        let types = session
            .inputs()
            .iter()
            .any(|i| i.name() == "token_type_ids");
        let mut tokenizer = tokenizers::Tokenizer::from_file(e5.join("tokenizer.json")).ok()?;
        tokenizer
            .with_truncation(Some(tokenizers::TruncationParams {
                max_length: 256,
                ..Default::default()
            }))
            .ok()?;
        tokenizer.with_padding(None);
        Some(Model {
            session,
            _environment: environment,
            tokenizer,
            types,
        })
    }

    fn embed(model: &mut Model, text: &str) -> Option<Vec<f32>> {
        // e5 reads "query: " before text it compares with other text of the same kind.
        let encoding = model
            .tokenizer
            .encode(format!("query: {text}"), true)
            .ok()?;
        let ids: Vec<i64> = encoding.get_ids().iter().map(|&i| i64::from(i)).collect();
        let mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&m| i64::from(m))
            .collect();
        let n = ids.len();
        if n == 0 {
            return None;
        }
        let tensor = |data: Vec<i64>| ort::value::Tensor::from_array(([1usize, n], data)).ok();
        let mut inputs = vec![
            ("input_ids", tensor(ids)?.into_dyn()),
            ("attention_mask", tensor(mask.clone())?.into_dyn()),
        ];
        if model.types {
            inputs.push(("token_type_ids", tensor(vec![0; n])?.into_dyn()));
        }
        let outputs = model.session.run(inputs).ok()?;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>().ok()?;
        let width = *shape.last()? as usize;
        let mut sum = vec![0f32; width];
        let mut count = 0f32;
        for (t, &m) in mask.iter().enumerate() {
            if m == 0 {
                continue;
            }
            for (k, s) in sum.iter_mut().enumerate() {
                *s += data[t * width + k];
            }
            count += 1.0;
        }
        let mean: Vec<f32> = sum.into_iter().map(|x| x / count.max(1.0)).collect();
        let norm = mean.iter().map(|x| x * x).sum::<f32>().sqrt();
        Some(mean.into_iter().map(|x| x / norm.max(1e-12)).collect())
    }

    pub fn vectors(texts: &[&str]) -> Option<Vec<Vec<f32>>> {
        let mut slot = MODEL.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Some(load());
        }
        let model = slot.as_mut()?.as_mut()?;
        Some(
            texts
                .iter()
                .map(|t| embed(model, t).unwrap_or_default())
                .collect(),
        )
    }
}

/// One vector per text, or None when the model is unavailable. An empty vector means that
/// text could not be embedded.
pub fn vectors(texts: &[&str]) -> Option<Vec<Vec<f32>>> {
    #[cfg(target_os = "macos")]
    {
        apple::vectors(texts)
    }
    #[cfg(windows)]
    {
        onnx::vectors(texts)
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = texts;
        None
    }
}

/// Cosine similarity, or 0 for vectors of different lengths.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}
pub fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
pub fn from_blob(b: &[u8]) -> Vec<f32> {
    b.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn related_meanings_are_closer() {
        let Some(v) = vectors(&[
            "pulmonary COPD inhaler",
            "Was treated for a lung condition.",
            "Plays Pokémon with friends.",
            "Uses a MacBook Pro M3.",
        ]) else {
            eprintln!("The contextual embedding is unavailable on this Mac; skipping.");
            return;
        };
        assert!(v[0].len() >= 256, "{}", v[0].len());
        assert!(cosine(&v[0], &v[1]) > cosine(&v[0], &v[2]));
        assert!(cosine(&v[0], &v[1]) > cosine(&v[0], &v[3]));
        assert_eq!(from_blob(&to_blob(&v[0])), v[0]);
    }
}
