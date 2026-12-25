//! Downloading the models EditR runs on this PC, once and only with the owner's OK: each file
//! from a pinned version (a Hugging Face commit or a NuGet package version), checked against its
//! size and SHA-256 before it's used. Windows' own `curl.exe` fetches (resuming a broken download)
//! and `tar.exe` unpacks the runtime packages, so EditR carries no HTTPS client of its own for
//! this.
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// One file: where it comes from, its name on disk, its size and SHA-256.
pub struct File {
    pub url: &'static str,
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// For a NuGet package: the files to take out of it, each kept under its own name.
    pub extract: &'static [&'static str],
}

const fn file(url: &'static str, name: &'static str, size: u64, sha256: &'static str) -> File {
    File {
        url,
        name,
        size,
        sha256,
        extract: &[],
    }
}

const PHI: &[File] = &[
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/added_tokens.json",
        "added_tokens.json",
        249,
        "d4f2aceb0f20b71dd1f4bcc7e052e4412946bf281840b8f83d39f259571af486",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/config.json",
        "config.json",
        2504,
        "ac65d86061d3d0d704ee2511fd0eb8713ef19eb6eedba17c3080a4165d5b933b",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/genai_config.json",
        "genai_config.json",
        1568,
        "3cdbd2ff0b2cda7829b262cda331a72b99daaa758d55bb056bb4d098d22b1140",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/merges.txt",
        "merges.txt",
        2418348,
        "856ce61180bb689282eed6b3a6838bb1f438399be23aefe9d20eb379791fb4ad",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/model.onnx",
        "model.onnx",
        286690,
        "f8ff300b85719f79f1c220c88575626c62cc772a228244a6b96031d1a8d25250",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/special_tokens_map.json",
        "special_tokens_map.json",
        587,
        "aff38493227d813e29fcf8406e8e90062f1f031aa47d589325e9c31d89ac7cc3",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/tokenizer.json",
        "tokenizer.json",
        15524095,
        "382cc235b56c725945e149cc25f191da667c836655efd0857b004320e90e91ea",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/tokenizer_config.json",
        "tokenizer_config.json",
        2960,
        "c565326a315fbe62cda093a59d298828c8f3f823122661325f41f3ba577a7dec",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/vocab.json",
        "vocab.json",
        3910310,
        "6cb65a857824fa6615bb1782d95d882617a8bbce1da0317118586b36f39e98bd",
    ),
    file(
        "https://huggingface.co/microsoft/Phi-4-mini-instruct-onnx/resolve/fc04c8f93df696602fd9f300a30d1bf2e3081347/gpu/gpu-int4-rtn-block-32/model.onnx.data",
        "model.onnx.data",
        3413194752,
        "b32f38f9211040b01c1483759cef7a6cce28df9f83b6b8bb91a474575d559d0f",
    ),
];

const EMBEDDER: &[File] = &[
    file(
        "https://huggingface.co/intfloat/multilingual-e5-small/resolve/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx/model_qint8_avx512_vnni.onnx",
        "model.onnx",
        118346824,
        "dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88",
    ),
    file(
        "https://huggingface.co/intfloat/multilingual-e5-small/resolve/614241f622f53c4eeff9890bdc4f31cfecc418b3/onnx/tokenizer.json",
        "tokenizer.json",
        17082730,
        "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39",
    ),
];

/// NVIDIA's Parakeet TDT 0.6B v2 (English, CC-BY-4.0), as Ivan Stupakov's 8-bit ONNX export.
const SPEECH: &[File] = &[
    file(
        "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/109a6cdeeff6c99d6d0e487ae24cffdef58c3d84/encoder-model.int8.onnx",
        "encoder-model.int8.onnx",
        652184014,
        "3e0581fda6ab843888b51e56d7ee78b6d5bc3237ec113af1f732d1d5286aa155",
    ),
    file(
        "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/109a6cdeeff6c99d6d0e487ae24cffdef58c3d84/decoder_joint-model.int8.onnx",
        "decoder_joint-model.int8.onnx",
        8998286,
        "a449f49acd68979d418651dd2dcb737cc0f1bf0225e009e29ee326354edbf7d3",
    ),
    file(
        "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/109a6cdeeff6c99d6d0e487ae24cffdef58c3d84/nemo128.onnx",
        "nemo128.onnx",
        139764,
        "a9fde1486ebfcc08f328d75ad4610c67835fea58c73ba57e3209a6f6cf019e9f",
    ),
    file(
        "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/109a6cdeeff6c99d6d0e487ae24cffdef58c3d84/vocab.txt",
        "vocab.txt",
        9384,
        "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d",
    ),
];

include!("runtime_files.rs");

/// What can be downloaded, each in its own folder under the models folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    /// Phi-4-mini, EditR's on-device AI.
    Phi,
    /// ONNX Runtime, its GenAI library and DirectML, which run Phi-4-mini and the embedder.
    Runtime,
    /// multilingual-e5-small, for search by meaning.
    Embedder,
    /// Parakeet, for dictation and Live.
    Speech,
}

impl Asset {
    pub const ALL: [Asset; 4] = [Asset::Phi, Asset::Runtime, Asset::Embedder, Asset::Speech];

    pub fn key(self) -> &'static str {
        match self {
            Asset::Phi => "phi",
            Asset::Runtime => "runtime",
            Asset::Embedder => "embedder",
            Asset::Speech => "speech",
        }
    }
    pub fn from_key(key: &str) -> Option<Asset> {
        Asset::ALL.into_iter().find(|a| a.key() == key)
    }
    fn folder(self) -> &'static str {
        match self {
            Asset::Phi => "phi-4-mini",
            Asset::Runtime => "runtime",
            Asset::Embedder => "e5-small",
            Asset::Speech => "parakeet-tdt-0.6b-v2",
        }
    }
    pub fn files(self) -> &'static [File] {
        match self {
            Asset::Phi => PHI,
            Asset::Runtime => RUNTIME,
            Asset::Embedder => EMBEDDER,
            Asset::Speech => SPEECH,
        }
    }
    pub fn dir(self, models: &Path) -> PathBuf {
        models.join(self.folder())
    }
    /// The bytes to download.
    pub fn size(self) -> u64 {
        self.files().iter().map(|f| f.size).sum()
    }
    /// What else it needs: Phi-4-mini and the embedder run on the runtime.
    pub fn needs(self) -> Option<Asset> {
        matches!(self, Asset::Phi | Asset::Embedder | Asset::Speech).then_some(Asset::Runtime)
    }
    /// The bytes still to fetch, with what it needs first: what an earlier try left counts.
    fn remaining(self, models: &Path) -> u64 {
        if self.installed(models) {
            return 0;
        }
        let dir = self.dir(models);
        let have = |name: String| std::fs::metadata(dir.join(name)).map_or(0, |m| m.len());
        let files: u64 = self
            .files()
            .iter()
            .map(|f| {
                let got = have(f.name.into()).max(have(format!("{}.part", f.name)));
                f.size.saturating_sub(got)
            })
            .sum();
        files + self.needs().map_or(0, |first| first.remaining(models))
    }
    /// Whether every file arrived and was checked.
    pub fn installed(self, models: &Path) -> bool {
        self.dir(models).join(COMPLETE).is_file()
    }
}

/// Written once every file of an asset is checked, so a start-up doesn't re-read 3 GB.
const COMPLETE: &str = ".complete";

/// Folders of models EditR no longer uses: Whisper, which Parakeet replaced for dictation.
const RETIRED: &[&str] = &["whisper"];

/// Delete what EditR downloaded before and no longer uses, to give the space back.
pub fn forget_retired(models: &Path) {
    for folder in RETIRED {
        let dir = models.join(folder);
        if dir.is_dir() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// The download's progress, for the window.
pub fn status(models: &Path) -> Value {
    forget_retired(models);
    let assets: Vec<Value> = Asset::ALL
        .iter()
        .map(|a| {
            json!({
                "key": a.key(), "size": a.size(), "installed": a.installed(models),
                "needs": a.needs().map(Asset::key),
            })
        })
        .collect();
    json!({"assets": assets, "folder": models})
}

/// Download one asset (and what it needs first), reporting `(done, total)` bytes as it goes.
/// Files already there are checked rather than fetched again. Stops when `stop` is set.
pub fn fetch(
    asset: Asset,
    models: &Path,
    stop: &AtomicBool,
    progress: &dyn Fn(Asset, u64, u64),
) -> Result<(), String> {
    // One download at a time, so two never write the same folder.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = asset.remaining(models);
    crate::disk::room("This download", bytes, models)?;
    fetch_one(asset, models, stop, progress)
}

fn fetch_one(
    asset: Asset,
    models: &Path,
    stop: &AtomicBool,
    progress: &dyn Fn(Asset, u64, u64),
) -> Result<(), String> {
    if let Some(first) = asset.needs()
        && !first.installed(models)
    {
        fetch_one(first, models, stop, progress)?;
    }
    if asset.installed(models) {
        return Ok(());
    }
    let dir = asset.dir(models);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let total = asset.size();
    let mut done = 0u64;
    for file in asset.files() {
        if file.extract.is_empty() {
            let target = dir.join(file.name);
            if !(target.is_file() && checked(&target, file)?) {
                let part = dir.join(format!("{}.part", file.name));
                curl(file, &part, stop, &|got| progress(asset, done + got, total))?;
                if !checked(&part, file)? {
                    let _ = std::fs::remove_file(&part);
                    return Err(format!(
                        "{} didn't match the expected file, so it wasn't kept. Try again.",
                        file.name
                    ));
                }
                std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
            }
        } else {
            // A package: fetch it into its own empty folder, check it, take out what's needed.
            let unpack = dir.join(format!("{}.unpack", file.name));
            let _ = std::fs::remove_dir_all(&unpack);
            std::fs::create_dir_all(&unpack).map_err(|e| e.to_string())?;
            let package = unpack.join(file.name);
            curl(file, &package, stop, &|got| {
                progress(asset, done + got, total)
            })?;
            if !checked(&package, file)? {
                let _ = std::fs::remove_dir_all(&unpack);
                return Err(format!(
                    "{} didn't match the expected package, so it wasn't kept. Try again.",
                    file.name
                ));
            }
            untar(&package, &unpack, file.extract)?;
            for inside in file.extract {
                let name = inside.rsplit('/').next().unwrap_or(inside);
                std::fs::rename(unpack.join(inside), dir.join(name)).map_err(|e| e.to_string())?;
            }
            let _ = std::fs::remove_dir_all(&unpack);
        }
        done += file.size;
        progress(asset, done, total);
    }
    std::fs::write(dir.join(COMPLETE), b"").map_err(|e| e.to_string())
}

/// Remove a downloaded asset, and the runtime when nothing downloaded needs it any more.
pub fn remove(asset: Asset, models: &Path) -> Result<(), String> {
    let dir = asset.dir(models);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| {
            format!("Couldn't remove it. Close anything using it, then try again. ({e})")
        })?;
    }
    let runtime_needed = Asset::ALL
        .iter()
        .any(|a| a.needs() == Some(Asset::Runtime) && a.installed(models));
    if asset != Asset::Runtime && !runtime_needed && Asset::Runtime.dir(models).exists() {
        // The runtime may still be loaded until EditR restarts; it goes then.
        let _ = std::fs::remove_dir_all(Asset::Runtime.dir(models));
    }
    Ok(())
}

/// Whether a file has the expected size and SHA-256.
fn checked(path: &Path, file: &File) -> Result<bool, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size != file.size {
        return Ok(false);
    }
    Ok(sha256(path)? == file.sha256)
}

pub fn sha256(path: &Path) -> Result<String, String> {
    let mut reader = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        context.update(&buffer[..n]);
    }
    Ok(context
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(name)
}

/// Fetch one URL into `part`, resuming what's there, reporting the bytes so far. Servers drop
/// long downloads now and then, so a try that got further is followed by another.
fn curl(file: &File, part: &Path, stop: &AtomicBool, progress: &dyn Fn(u64)) -> Result<(), String> {
    let size = || std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut stalled = 0;
    loop {
        let before = size();
        match curl_once(file, part, stop, progress) {
            Ok(()) => return Ok(()),
            Err(e) if stop.load(Ordering::SeqCst) => return Err(e),
            Err(e) => {
                stalled = if size() > before { 0 } else { stalled + 1 };
                if stalled >= 3 || size() >= file.size {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

fn curl_once(
    file: &File,
    part: &Path,
    stop: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let mut command = std::process::Command::new(system_tool("curl.exe"));
    command
        .args([
            "--location",
            "--fail",
            "--silent",
            "--show-error",
            "--retry",
            "3",
            // A connection that dies quietly would otherwise hang forever: give up after a
            // minute under 1 KB/s, and the loop above resumes from where it stopped.
            "--connect-timeout",
            "30",
            "--speed-limit",
            "1024",
            "--speed-time",
            "60",
        ])
        .args(["--continue-at", "-", "--output"])
        .arg(part)
        .arg(file.url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Windows' curl couldn't start: {e}"))?;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Stopped. The download picks up where it left off next time.".into());
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if status.success() {
                return Ok(());
            }
            let mut error = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                let _ = stderr.read_to_string(&mut error);
            }
            return Err(format!(
                "The download failed. Check the internet connection and try again. ({})",
                error.trim()
            ));
        }
        progress(std::fs::metadata(part).map(|m| m.len()).unwrap_or(0));
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Take named files out of a zip package with Windows' tar.
fn untar(package: &Path, into: &Path, files: &[&str]) -> Result<(), String> {
    let mut command = std::process::Command::new(system_tool("tar.exe"));
    command
        .arg("-xf")
        .arg(package)
        .arg("-C")
        .arg(into)
        .args(files);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "The package couldn't be unpacked: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_pinned_and_checked() {
        for asset in Asset::ALL {
            assert!(asset.size() > 0, "{asset:?}");
            for f in asset.files() {
                assert_eq!(f.sha256.len(), 64, "{}", f.name);
                assert!(f.url.starts_with("https://"), "{}", f.url);
                // Hugging Face files come from a commit, NuGet packages from a version.
                assert!(
                    !f.url.contains("/resolve/main/"),
                    "{} isn't pinned to a version",
                    f.url
                );
            }
        }
        assert_eq!(Asset::from_key("phi"), Some(Asset::Phi));
        assert_eq!(Asset::Phi.needs(), Some(Asset::Runtime));
        assert_eq!(Asset::Speech.needs(), Some(Asset::Runtime));
    }

    #[test]
    fn what_an_earlier_try_left_counts_towards_a_download() {
        let dir = tempfile::tempdir().unwrap();
        let all = Asset::Phi.remaining(dir.path());
        assert_eq!(all, Asset::Phi.size() + Asset::Runtime.size());
        let runtime = Asset::Runtime.dir(dir.path());
        std::fs::create_dir_all(&runtime).unwrap();
        std::fs::write(runtime.join(COMPLETE), b"").unwrap();
        assert_eq!(Asset::Phi.remaining(dir.path()), Asset::Phi.size());
        let phi = Asset::Phi.dir(dir.path());
        std::fs::create_dir_all(&phi).unwrap();
        std::fs::write(phi.join(format!("{}.part", PHI[0].name)), b"abc").unwrap();
        assert_eq!(Asset::Phi.remaining(dir.path()), Asset::Phi.size() - 3);
    }

    #[test]
    fn a_wrong_or_short_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, b"abc").unwrap();
        let good = File {
            url: "https://example.invalid/f",
            name: "f",
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            extract: &[],
        };
        assert!(checked(&path, &good).unwrap());
        let wrong_hash = File {
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            ..good
        };
        assert!(!checked(&path, &wrong_hash).unwrap());
        let wrong_size = File { size: 4, ..good };
        assert!(!checked(&path, &wrong_size).unwrap());
    }
}
