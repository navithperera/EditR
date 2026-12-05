//! Download or check the models EditR runs on this PC, with the app's own downloader:
//! `cargo run --example models -- phi` (or runtime, embedder, whisper). Files go to
//! `%LOCALAPPDATA%\EditR\Models`, or `EDITR_MODELS_DIR` when set.
use editr_app::local::{download, models_dir};
use std::sync::atomic::AtomicBool;

fn main() {
    let key = std::env::args().nth(1).unwrap_or_else(|| "phi".into());
    let asset = download::Asset::from_key(&key).expect("phi, runtime, embedder or whisper");
    let stop = AtomicBool::new(false);
    let last = std::sync::Mutex::new(0u64);
    let result = download::fetch(asset, &models_dir(), &stop, &|a, done, total| {
        let mut last = last.lock().unwrap();
        // A line every 100 MB, and at the end.
        if done / 100_000_000 != *last / 100_000_000 || done == total {
            println!(
                "{} {} of {} MB",
                a.key(),
                done / 1_000_000,
                total / 1_000_000
            );
        }
        *last = done;
    });
    match result {
        Ok(()) => println!("{key} ready in {}", asset.dir(&models_dir()).display()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
