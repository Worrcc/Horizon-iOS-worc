//! Compile the real SDK fixture for runtime and engine tests.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target"))
        .join("server-entity-travel-attack-fixture")
}

pub fn build_wasm(dir: &str, features: Option<&str>) -> Vec<u8> {
    let root = root();
    let target = target_dir();
    let mut cmd = Command::new(env!("CARGO"));
    cmd.current_dir(&root)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", &target)
        .args([
            "build",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(root.join(dir).join("Cargo.toml"));
    if let Some(features) = features {
        cmd.args(["--features", features]);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "building {dir} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let crate_name = format!(
        "port_{}.wasm",
        dir.rsplit('/').next().unwrap().replace('-', "_")
    );
    let path = target
        .join("wasm32-unknown-unknown/release")
        .join(crate_name);
    fs::read(path).unwrap()
}
