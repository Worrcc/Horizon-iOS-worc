//! `cargo horizon-mod port-report <file.hmod|.hnmod> [--intake <intake.json>]
//! [--out <report.json>]`: one reproducible JSON object for a porting job:
//! the artifact's [`crate::check`] report (the authority: sha256, size, API
//! level, capabilities, side, imports, game), the intake file from
//! `horizon-port-pack` when given, the provenance of the host and SDK, and
//! what a port must map by hand. Nothing from the intake is executed, and no
//! unknown is guessed: every one is the explicit string `"unknown"`.
use crate::check::{self, Report};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

/// What the subcommand runs. A `.hnmod` is allowed but never executed; the
/// check reads it.
pub fn main(args: &[String]) -> Result<(), String> {
    let file = args.first().filter(|a| !a.starts_with("--")).ok_or(
        "cargo horizon-mod port-report <file.hmod|.hnmod> [--intake <intake.json>] [--out <report.json>]",
    )?;
    let path = Path::new(file);
    let kind = check::kind_of(path)
        .ok_or("port-report takes a .hmod or .hnmod: the extension doesn't say")?;
    let report = check::check(path, kind, None, None)?;
    let mut out = json!({
        "schema": 1,
        "artifact": report.json(),
    });
    match flag(args, "--intake") {
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
            let intake =
                serde_json::from_str::<Value>(&text).map_err(|e| format!("{p}: not JSON: {e}"))?;
            out["unmapped"] = unmapped(&intake);
            out["intake"] = intake;
        }
        None => {
            out["intake"] = Value::Null;
            out["intake_status"] = "absent".into();
            out["unmapped"] = json!([]);
        }
    }
    out["provenance"] = provenance(path, &report);
    if let Some(to) = flag(args, "--out") {
        let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
        std::fs::write(to, text + "\n").map_err(|e| format!("{to}: {e}"))?;
    }
    println!("{out}");
    Ok(())
}

/// Where the report was made: the host repo, the SDK the mod was built
/// against, this CLI, and the artifact's own claims.
fn provenance(path: &Path, report: &Report) -> Value {
    let (git_rev, dirty) = git_provenance(Path::new("."));
    json!({
        "host_source": {"git_rev": git_rev, "dirty": dirty},
        "sdk": sdk_provenance(path),
        "cli": {"version": env!("CARGO_PKG_VERSION"), "build_rev": env!("HORIZON_BUILD_REV")},
        "toolchain": {"rustc": rustc_version(), "target": "wasm32-unknown-unknown"},
        "declared_capabilities": serde_json::to_value(&report.facts.capabilities).unwrap_or(json!([])),
        "package_sha256": report.sha256,
        "minimum_api_level": report.facts.api_level.map(|l| json!(l)).unwrap_or(json!("unknown")),
    })
}

/// `git` in `dir`: the revision and whether the tree has changes. Not a repo,
/// git missing, a bare HEAD: `("unknown", "unknown")`, never a failure.
fn git_provenance(dir: &Path) -> (String, Value) {
    let run = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let rev = run(&["rev-parse", "HEAD"]).unwrap_or_default();
    if rev.chars().all(|c| c.is_ascii_hexdigit()) && !rev.is_empty() {
        let dirty = run(&["status", "--porcelain"])
            .map(|out| json!(!out.is_empty()))
            .unwrap_or(json!("unknown"));
        (rev, dirty)
    } else {
        ("unknown".into(), json!("unknown"))
    }
}

/// The mod crate's `horizon-mod-sdk` dependency: the raw spec and the
/// revision or path it pins. No `Cargo.toml` above the artifact, or no SDK
/// line in it: both `"unknown"`. The `# horizon-sdk-pin:` comment `new`
/// writes is the fallback spec.
fn sdk_provenance(path: &Path) -> Value {
    let unknown = json!({"spec": "unknown", "rev_or_path": "unknown"});
    let Some(mut dir) = path.parent().map(Path::to_path_buf) else {
        return unknown;
    };
    let text = loop {
        match std::fs::read_to_string(dir.join("Cargo.toml")) {
            Ok(text) => break text,
            Err(_) if dir.pop() => continue,
            Err(_) => return unknown,
        }
    };
    let dep = text
        .lines()
        .find(|l| l.trim_start().starts_with("horizon-mod-sdk"))
        .and_then(|l| l.split_once('='))
        .map(|(_, value)| value.trim().to_string());
    let spec = dep.or_else(|| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix("# horizon-sdk-pin: "))
            .map(|p| p.trim().to_string())
    });
    match spec {
        Some(spec) if !spec.is_empty() => {
            let pin = |key: &str| {
                text.lines()
                    .find(|l| l.contains(&format!("{key} = \"")))
                    .and_then(|l| l.split(&format!("{key} = \"")).nth(1))
                    .map(|v| v.split('"').next().unwrap_or("").to_string())
                    .filter(|v| !v.is_empty())
            };
            // The pin comment names the rev or path on its own line.
            let pinned = text
                .lines()
                .find_map(|l| l.trim().strip_prefix("# horizon-sdk-pin: "))
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty());
            json!({
                "spec": spec,
                "rev_or_path": pinned.or_else(|| pin("rev")).or_else(|| pin("path")).unwrap_or("unknown".into()),
            })
        }
        _ => unknown,
    }
}

/// `rustc --version`, or `"unknown"`.
fn rustc_version() -> String {
    Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

/// What a port must map by hand: one entry per mixin config in the intake
/// (its injection targets live in class annotations the intake never reads,
/// and no Horizon hook is claimed), and one for the entrypoints. The intake
/// is data: nothing here runs it.
fn unmapped(intake: &Value) -> Value {
    let mut out = Vec::new();
    if let Some(configs) = intake.get("mixin_configs").and_then(Value::as_array) {
        for config in configs {
            let name = config
                .get("file")
                .or_else(|| config.get("package"))
                .and_then(Value::as_str)
                .unwrap_or("unnamed");
            out.push(json!({
                "kind": "mixin_config",
                "name": name,
                "reason": "its injection targets are unread and no Horizon hook is claimed: map it by hand against docs/api/hook-catalog.md",
            }));
        }
    }
    if let Some(entrypoints) = intake.get("entrypoints").and_then(Value::as_array)
        && !entrypoints.is_empty()
    {
        out.push(json!({
            "kind": "entrypoints",
            "name": entrypoints.len(),
            "reason": "the intake's entrypoints have no Horizon hook mapping: map them by hand against docs/api/hook-catalog.md",
        }));
    }
    json!(out)
}

/// The value after `flag` in `args` (main.rs holds the other one).
fn flag<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == flag)?;
    args.get(i + 1).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provenance_unknown_fields_are_explicit() {
        let report = Report {
            kind: horizon_mods::index::Kind::Modpack,
            facts: Default::default(),
            sha256: "abc".into(),
            size: 1,
            signed: false,
            code: false,
            datapacks: vec![],
            imports: vec![],
            commands: vec![],
            output: vec![],
        };
        let p = provenance(Path::new("nowhere.hmod"), &report);
        assert_eq!(p["toolchain"]["target"], "wasm32-unknown-unknown");
        // No Cargo.toml above `nowhere.hmod` in a temp dir: the SDK is unknown.
        let dir = std::env::temp_dir().join(format!("horizon-mod-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = provenance(&dir.join("x.hmod"), &report);
        assert_eq!(
            p["sdk"],
            json!({"spec": "unknown", "rev_or_path": "unknown"})
        );
        std::fs::remove_dir_all(&dir).unwrap();
        // No panic in a folder no git repo holds, and explicit unknowns.
        let (rev, dirty) = git_provenance(&std::env::temp_dir());
        assert_eq!(rev, "unknown");
        assert_eq!(dirty, json!("unknown"));
    }

    #[test]
    fn unmapped_entries_come_from_the_intake() {
        let intake: Value = serde_json::from_str(
            r#"{
                "mod_id": "widgets",
                "mixin_configs": [
                    {"file": "widgets.mixins.json", "package": "com.x", "client": [], "server": [], "common": [], "targets": "unread"},
                    {"file": "core.mixins.json", "package": "com.x", "client": [], "server": [], "common": [], "targets": "unread"}
                ],
                "entrypoints": [{"kind": "main", "class": "com.x.Widgets"}]
            }"#,
        )
        .unwrap();
        let entries = unmapped(&intake);
        let entries = entries.as_array().unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0]["name"], "widgets.mixins.json");
        assert_eq!(entries[1]["name"], "core.mixins.json");
        assert!(
            entries[0]["reason"]
                .as_str()
                .unwrap()
                .contains("injection targets are unread")
        );
        assert_eq!(entries[2]["kind"], "entrypoints");
        // Nothing to map: an empty unmapped.
        assert_eq!(
            unmapped(&json!({"mixin_configs": [], "entrypoints": []})),
            json!([])
        );
    }

    #[test]
    fn the_sdk_dependency_near_the_artifact_is_read() {
        let dir = std::env::temp_dir().join(format!("horizon-mod-sdk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("mod/target")).unwrap();
        std::fs::write(
            dir.join("mod/Cargo.toml"),
            "[dependencies]\nhorizon-mod-sdk = { git = \"https://github.com/Worrcc/Horizon-iOS-worc\", rev = \"aaaabbbb\" }\n",
        )
        .unwrap();
        let p = provenance(
            &dir.join("mod/target/w.hmod"),
            &crate::check::Report {
                kind: horizon_mods::index::Kind::Modpack,
                facts: Default::default(),
                sha256: String::new(),
                size: 0,
                signed: false,
                code: false,
                datapacks: vec![],
                imports: vec![],
                commands: vec![],
                output: vec![],
            },
        );
        assert_eq!(
            p["sdk"]["spec"],
            "{ git = \"https://github.com/Worrcc/Horizon-iOS-worc\", rev = \"aaaabbbb\" }"
        );
        assert_eq!(p["sdk"]["rev_or_path"], "aaaabbbb");
        // The pin comment alone also reads.
        std::fs::write(dir.join("mod/Cargo.toml"), "# horizon-sdk-pin: ccccdddd\n").unwrap();
        let p = provenance(
            &dir.join("mod/target/w.hmod"),
            &crate::check::Report {
                kind: horizon_mods::index::Kind::Modpack,
                facts: Default::default(),
                sha256: String::new(),
                size: 0,
                signed: false,
                code: false,
                datapacks: vec![],
                imports: vec![],
                commands: vec![],
                output: vec![],
            },
        );
        assert_eq!(p["sdk"]["rev_or_path"], "ccccdddd");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
