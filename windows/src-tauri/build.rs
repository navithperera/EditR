use std::path::{Path, PathBuf};

fn main() {
    tauri_build::build();
    place_engine();
}

/// Put the bundled engine beside the app in `target\<profile>`, where `engine::locate` looks for
/// it in development builds. tauri-build works this folder out from `OUT_DIR` with a fixed
/// number of steps up, which lands in `target\<profile>\build` with Cargo's newer build-directory
/// layout. The installer is unaffected: it takes the engine from `binaries\` directly.
fn place_engine() {
    let source = Path::new("binaries/editr-engine-x86_64-pc-windows-msvc.exe");
    println!("cargo:rerun-if-changed={}", source.display());
    let (Some(out), Ok(profile)) = (std::env::var_os("OUT_DIR"), std::env::var("PROFILE")) else {
        return;
    };
    let Some(folder) = PathBuf::from(out)
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == profile.as_str()))
        .map(Path::to_path_buf)
    else {
        return;
    };
    if source.exists() {
        std::fs::copy(source, folder.join("editr-engine.exe"))
            .expect("could not copy the engine beside the app");
    }
}
