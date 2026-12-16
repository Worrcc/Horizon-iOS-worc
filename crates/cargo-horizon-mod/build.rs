//! Embeds the CLI's own build revision as `HORIZON_BUILD_REV`, for the SDK
//! pin of `cargo horizon-mod new` and the provenance of `port-report`. Not a
//! git repo (a release tarball, a vendored copy): the explicit `"unknown"`.
use std::process::Command;

fn main() {
    // A new commit, or a checkout swap, changes the revision.
    println!("cargo:rerun-if-changed=.git/HEAD");
    let rev = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|rev| rev.chars().all(|c| c.is_ascii_hexdigit()) && !rev.is_empty())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=HORIZON_BUILD_REV={rev}");
}
