use std::{
    env, fs,
    path::{Path, PathBuf},
};

include!("../common/rsrc_coff.rs");

fn stage_payload(out_dir: &Path, out_name: &str, real_src: Option<PathBuf>) {
    let dst = out_dir.join(out_name);
    if let Some(src) = real_src {
        println!("cargo:rerun-if-changed={}", src.display());
        let bytes = fs::read(&src)
            .unwrap_or_else(|e| panic!("failed to read installer payload {}: {e}", src.display()));
        assert!(
            bytes.len() > 4096 && bytes.starts_with(b"MZ"),
            "invalid Windows PE payload: {}",
            src.display()
        );
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 6);
        fs::write(&dst, compressed)
            .unwrap_or_else(|e| panic!("failed to stage payload {}: {e}", dst.display()));
    } else {
        // Placeholder used during `cargo check` / `clippy` / `test` before release payloads exist.
        fs::write(&dst, b"TYPEPILOT_PAYLOAD_PLACEHOLDER")
            .unwrap_or_else(|e| panic!("failed to write placeholder {}: {e}", dst.display()));
    }
}

fn main() {
    emit_windows_exe_resources(ExeResourceMeta {
        ico_rel_path: "../assets/TypePilot.ico",
        file_description: "TypePilot Setup",
        internal_name: "typepilot-setup",
        original_filename: "TypePilot-win-Setup.exe",
    });

    println!("cargo:rerun-if-env-changed=TYPEPILOT_PAYLOAD_DIR");
    println!("cargo:rerun-if-changed=../assets/TypePilot.ico");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let ico_src = manifest_dir.join("../assets/TypePilot.ico");
    fs::copy(&ico_src, out_dir.join("payload_icon.ico"))
        .unwrap_or_else(|e| panic!("failed to stage TypePilot.ico: {e}"));

    let payload_dir = env::var("TYPEPILOT_PAYLOAD_DIR")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    stage_payload(
        &out_dir,
        "payload_core.zlib",
        payload_dir.as_ref().map(|d| d.join("typepilot.exe")),
    );
    stage_payload(
        &out_dir,
        "payload_panel.zlib",
        payload_dir.as_ref().map(|d| d.join("typepilot-panel.exe")),
    );
}
