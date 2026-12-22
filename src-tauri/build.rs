use std::{env, fs, path::PathBuf};

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("waifu2x.zip");
    let archive = PathBuf::from(format!("target/waifu2x/20250915-{target_os}.zip"));
    println!("cargo:rerun-if-changed=target/waifu2x");
    let supported = matches!(
        (target_os.as_str(), arch.as_str()),
        ("windows" | "linux" | "macos", "x86_64") | ("macos", "aarch64")
    );
    if supported && archive.is_file() {
        fs::copy(archive, output).expect("copy Waifu2x bundle");
    } else {
        fs::write(output, []).expect("create empty Waifu2x bundle");
    }
    tauri_build::build();
}
