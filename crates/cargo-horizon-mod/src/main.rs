//! `cargo horizon-mod`: make sandboxed WASM, content and native Horizon mods.
//! WASM mods use the SDK; native mods use the pinned trait API.
//!
//! - `new <path> [--name "Name"] [--sdk-path <dir>]`: a WASM mod; use
//!   `--template content` for content only, or
//!   `--template native [--horizon <commit>]`, a native trait mod's bundle.
//! - `build`: the `.hmod` in `target/horizon-mod/`, with the mod's `assets/`
//!   and `data/`.
//! - `run [--game <horizon-client>] [-- <game args>]`: build, then play with
//!   the mod.
//! - `test [--debug] [--hmod <file>] [<name>]`: sandbox scripts, without a game.
//! - `check <file> [--json]`: what the registry checks of a submission
//!   (`.hmod`, `.hnmod`, `.hpack`, resource pack `.zip`, `.hshader`).
//! - `port-report <file.hmod|.hnmod> [--intake <intake.json>]
//!   [--out <report.json>]`: one reproducible JSON port report: the
//!   artifact's check, the intake file when given, provenance, and what a
//!   port must map by hand.
//! - `registry build|review|check|list`: the registry repository's CI.
use horizon_mods::{
    Capability, Content, Manifest, Package,
    manifest::{MANIFEST, component_imports, componentize},
    testing::{Script, TestGame},
};
mod check;
mod port_report;
mod registry;

use std::{
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

const TARGET: &str = "wasm32-unknown-unknown";
// Upstream removed the SDK; the fork serves API levels 9–16. A new mod pins
// the SDK revision this CLI itself was built from (build.rs embeds it), so
// the SDK and the tools that build for it move together.
const SDK_GIT_URL: &str = "https://github.com/Worrcc/Horizon-iOS-worc";

fn main() -> ExitCode {
    // Cargo runs `cargo-horizon-mod horizon-mod <args>`.
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "horizon-mod") {
        args.remove(0);
    }
    let result = match args.first().map(String::as_str) {
        Some("new") => new(&args[1..]),
        Some("build") => build(!args.iter().any(|a| a == "--debug")).map(|p| {
            println!("Built {}", p.display());
        }),
        Some("run") => run(&args[1..]),
        Some("test") => test(&args[1..]),
        Some("check") => check(&args[1..]),
        Some("port-report") => port_report::main(&args[1..]),
        Some("registry") => registry::main(&args[1..]),
        _ => Err("usage: cargo horizon-mod new <path> [--name \"Name\"] [--sdk-path <dir>] [--sdk-rev <sha>] [--template code|content|native [--horizon <commit>]] | build [--debug] | test [--debug] [--hmod <file>] [<name>] | run [--game <horizon-client>] [-- <game args>] | check <file> [--kind <kind>] [--key <public key> --signature <file.minisig>] [--json] | port-report <file.hmod|.hnmod> [--intake <intake.json>] [--out <report.json>] | registry build|review|check|list".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The value after `flag` in `args`.
fn flag<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let i = args.iter().position(|a| a == flag)?;
    args.get(i + 1).map(String::as_str)
}

fn new(args: &[String]) -> Result<(), String> {
    let path = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("cargo horizon-mod new <path>")?;
    let dir = Path::new(path);
    if dir.exists() {
        return Err(format!("{} already exists", dir.display()));
    }
    let base = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the path needs a folder name")?;
    let id: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let name = flag(args, "--name").map_or_else(|| base.replace(['-', '_'], " "), str::to_string);
    // Only a code mod has an SDK dependency: a content mod has no code, and
    // a native mod's API crate pins Horizon itself.
    let template = flag(args, "--template").unwrap_or("code");
    let (sdk, pin) = if template == "code" {
        sdk_spec(args)?
    } else {
        (String::new(), String::new())
    };
    let fill = |t: &str| {
        t.replace("{crate}", &id.replace('_', "-"))
            .replace("{id}", &id)
            .replace("{name}", &name)
            .replace("{sdk}", &sdk)
    };
    if template == "native" {
        return new_native(dir, &id, flag(args, "--horizon"), fill);
    }
    let code = [
        ("Cargo.toml", include_str!("../template/Cargo.toml.in")),
        (MANIFEST, include_str!("../template/horizon-mod.toml")),
        ("src/lib.rs", include_str!("../template/src/lib.rs")),
        (".gitignore", include_str!("../template/gitignore")),
        (
            "tests/hello.toml",
            include_str!("../template/tests/hello.toml"),
        ),
    ];
    // A block copying a vanilla one, with its model, name, loot, recipe and tag.
    let content = [
        (
            MANIFEST,
            include_str!("../template/content/horizon-mod.toml"),
        ),
        (
            "data/{id}/horizon/block/glowing_amethyst.json",
            include_str!("../template/content/block.json"),
        ),
        (
            "assets/{id}/blockstates/glowing_amethyst.json",
            include_str!("../template/content/blockstate.json"),
        ),
        (
            "assets/{id}/models/block/glowing_amethyst.json",
            include_str!("../template/content/model.json"),
        ),
        (
            "assets/{id}/items/glowing_amethyst.json",
            include_str!("../template/content/item.json"),
        ),
        (
            "assets/{id}/lang/en_us.json",
            include_str!("../template/content/lang.json"),
        ),
        (
            "data/{id}/loot_table/blocks/glowing_amethyst.json",
            include_str!("../template/content/loot.json"),
        ),
        (
            "data/{id}/recipe/glowing_amethyst.json",
            include_str!("../template/content/recipe.json"),
        ),
        (
            "data/minecraft/tags/block/mineable/pickaxe.json",
            include_str!("../template/content/pickaxe.json"),
        ),
        (".gitignore", include_str!("../template/gitignore")),
    ];
    let files: &[(&str, &str)] = match template {
        "code" => &code,
        "content" => &content,
        _ => return Err("--template is code, content or native".into()),
    };
    for (file, text) in files {
        let file = fill(file);
        let file = file.as_str();
        let to = dir.join(file);
        std::fs::create_dir_all(to.parent().expect("a file in the mod"))
            .map_err(|e| e.to_string())?;
        std::fs::write(&to, fill(text)).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    // Record the SDK choice, so `port-report` reads it back (see port_report.rs).
    if template == "code" {
        let mut cargo = std::fs::read_to_string(dir.join("Cargo.toml")).map_err(|e| e.to_string())?;
        if !cargo.ends_with('\n') {
            cargo.push('\n');
        }
        cargo.push_str(&format!("# horizon-sdk-pin: {pin}\n"));
        std::fs::write(dir.join("Cargo.toml"), cargo).map_err(|e| e.to_string())?;
    }
    let manifest =
        Manifest::parse(&std::fs::read_to_string(dir.join(MANIFEST)).map_err(|e| e.to_string())?)?;
    Content::read(dir, &manifest)?;
    println!(
        "Created {} (mod id {id}). Next: cd {path} && cargo horizon-mod run",
        dir.display()
    );
    Ok(())
}

/// The SDK dependency a new mod's Cargo.toml gets, and the pin the report
/// reads back: `--sdk-path` wins, then `--sdk-rev <sha>`, then this CLI's own
/// build revision. No embedded revision: an error, never a guess.
fn sdk_spec(args: &[String]) -> Result<(String, String), String> {
    if let (Some(_), Some(_)) = (flag(args, "--sdk-path"), flag(args, "--sdk-rev")) {
        return Err("--sdk-path and --sdk-rev are alternatives".into());
    }
    if let Some(p) = flag(args, "--sdk-path") {
        let p = std::fs::canonicalize(p).map_err(|e| format!("--sdk-path {p}: {e}"))?;
        let p = p.display().to_string();
        return Ok((format!("{{ path = {p:?} }}"), p));
    }
    let rev = match flag(args, "--sdk-rev") {
        Some(rev) => rev.to_string(),
        None => {
            let rev = env!("HORIZON_BUILD_REV");
            if rev == "unknown" {
                return Err(
                    "this CLI has no SDK revision embedded (built outside a git repo): pass --sdk-path <dir> or --sdk-rev <sha>"
                        .into(),
                );
            }
            rev.to_string()
        }
    };
    Ok((
        format!("{{ git = \"{SDK_GIT_URL}\", rev = \"{rev}\" }}"),
        rev,
    ))
}

/// A native trait mod's bundle in `dir` (docs/native-mods.md, "Trait mods"): its
/// `horizon-mixin.toml` and an `[api]` crate with one hook. It is what the launcher
/// builds (`native-build <dir>`) and packs as `mixins/<id>/` of a `.hnmod`
/// (docs/api/mod-files.md). `horizon` pins the Horizon commit it is made for.
fn new_native(
    dir: &Path,
    id: &str,
    horizon: Option<&str>,
    fill: impl Fn(&str) -> String,
) -> Result<(), String> {
    // `[mod] id`, as `horizon-native.json` needs it: the template keeps to its characters.
    if id.len() > 64 {
        return Err(format!("mod id {id}: 64 characters at most"));
    }
    let (compatibility, rev) = match horizon {
        Some(commit) if horizon_mods::index::native::revision(commit) => (
            format!("[compatibility]\nhorizon_revision = \"{commit}\"\n"),
            format!(", rev = \"{commit}\""),
        ),
        Some(commit) => {
            return Err(format!(
                "--horizon {commit}: a Horizon commit is 40 lowercase hex digits"
            ));
        }
        // Unpinned, it builds on the instance's own Horizon.
        None => (
            "# The Horizon commit it is made for; unpinned, it builds on the instance's own.\n\
             # [compatibility]\n# horizon_revision = \"<40 hex digits>\"\n"
                .to_owned(),
            String::new(),
        ),
    };
    let files = [
        (
            "horizon-mixin.toml",
            include_str!("../template/native/horizon-mixin.toml"),
        ),
        (
            "api/Cargo.toml",
            include_str!("../template/native/api.toml"),
        ),
        ("api/src/lib.rs", include_str!("../template/native/lib.rs")),
        (".gitignore", include_str!("../template/gitignore")),
    ];
    for (file, text) in files {
        let to = dir.join(file);
        std::fs::create_dir_all(to.parent().expect("a file in the mod"))
            .map_err(|e| e.to_string())?;
        let text = fill(text)
            .replace("{compatibility}", &compatibility)
            .replace("{rev}", &rev);
        std::fs::write(&to, text).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    println!(
        "Created {} (native mod id {id}). Next: horizon-launcher native-build {} --instance <instance> --trust-native-code",
        dir.display(),
        dir.display()
    );
    Ok(())
}

/// Builds the mod in the current folder and packs `target/horizon-mod/<id>.hmod`:
/// the manifest, the crate's component (none without a `Cargo.toml`: a
/// content mod) and the files in `assets/` and `data/`.
fn build(release: bool) -> Result<PathBuf, String> {
    build_in(Path::new("."), release)
}

fn build_in(root: &Path, release: bool) -> Result<PathBuf, String> {
    let manifest_text = std::fs::read_to_string(root.join(MANIFEST))
        .map_err(|e| format!("{MANIFEST}: {e} (run this in a mod's folder)"))?;
    let manifest = Manifest::parse(&manifest_text)?;
    let (wasm, target_dir) = if root.join("Cargo.toml").exists() {
        let (wasm, target) = compile(root, release)?;
        // The game refuses a component importing capabilities the manifest lacks.
        manifest.check_code_imports(
            component_imports(&wasm)?.iter().map(String::as_str),
            &horizon_mods::api_level::imports(&wasm)?,
        )?;
        (Some(wasm), target)
    } else if manifest.capabilities.contains(&Capability::Registries)
        || !manifest.datapacks.is_empty()
    {
        (None, root.join("target"))
    } else {
        return Err(format!(
            "no Cargo.toml: only a content mod (capability registries) or a mod listing datapacks in {MANIFEST} has no code"
        ));
    };
    // The same checks as the game's, and the files in the order it lists them.
    let content = Content::read(root, &manifest)?;
    let mut reader = content.reader()?;
    let mut files = Vec::with_capacity(content.files.len());
    for name in &content.files {
        files.push((name.as_str(), reader.read(name)?));
    }
    // The data packs, checked as the game does, in path order.
    horizon_mods::datapacks::check(root, &manifest)?;
    let mut pack_files = Vec::new();
    if !manifest.datapacks.is_empty() {
        let mut names = Vec::new();
        collect(root, &root.join("datapacks"), &mut names)?;
        names.sort();
        for name in names {
            let bytes = std::fs::read(root.join(&name)).map_err(|e| format!("{name}: {e}"))?;
            pack_files.push((name, bytes));
        }
    }
    let mut files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    files.extend(pack_files.iter().map(|(n, b)| (n.as_str(), b.as_slice())));
    let dir = target_dir.join("horizon-mod");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.hmod", manifest.id));
    // Write then rename, so a running game never reads half a file.
    let partial = path.with_extension("hmod.partial");
    let bytes = Package::write_files(&manifest_text, wasm.as_deref(), &files)?;
    std::fs::write(&partial, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The files under `dir` as `/`-separated paths from `root`.
fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            collect(root, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// Builds the crate for WebAssembly: its component, and Cargo's target folder.
fn compile(root: &Path, release: bool) -> Result<(Vec<u8>, PathBuf), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.current_dir(root).args([
        "build",
        "--lib",
        "--target",
        TARGET,
        "--message-format=json-render-diagnostics",
    ]);
    if release {
        cmd.arg("--release");
    }
    let out = cmd
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "cargo build failed (is the target installed? rustup target add {TARGET})"
        ));
    }
    let core = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|f| f.as_str().map(PathBuf::from))
        .rfind(|f| f.extension().is_some_and(|e| e == "wasm"))
        .ok_or("the build made no .wasm: is the crate a cdylib?")?;
    let wasm = componentize(&std::fs::read(&core).map_err(|e| e.to_string())?)?;
    let target = core.ancestors().nth(3).ok_or("unexpected target folder")?;
    Ok((wasm, target.to_path_buf()))
}

/// `check <file>`: the registry's checks of a submission, printed; fails
/// when one does.
fn check(args: &[String]) -> Result<(), String> {
    let file = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("cargo horizon-mod check <file>")?;
    let path = Path::new(file);
    let kind = match flag(args, "--kind") {
        Some(k) => horizon_mods::index::Kind::from(k.to_string()),
        None => check::kind_of(path)
            .ok_or("pass --kind mod|modpack|resourcepack: the extension doesn't say")?,
    };
    let signature = flag(args, "--signature")
        .map(|p| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}")))
        .transpose()?;
    let report = check::check(path, kind, flag(args, "--key"), signature.as_deref());
    if args.iter().any(|a| a == "--json") {
        let json = match &report {
            Ok(r) => serde_json::json!({"ok": true, "report": r.json()}),
            Err(e) => serde_json::json!({"ok": false, "error": e}),
        };
        println!("{json}");
    }
    let report = report?;
    if !args.iter().any(|a| a == "--json") {
        print!("{}", report.text());
    }
    Ok(())
}

/// `test`: every `tests/*.toml` script (those whose name holds `<name>`)
/// against the built mod, or the `.hmod` given with `--hmod`.
fn test(args: &[String]) -> Result<(), String> {
    let hmod = match flag(args, "--hmod") {
        Some(p) => PathBuf::from(p),
        None => build(!args.iter().any(|a| a == "--debug"))?,
    };
    let filter = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--hmod"))
        .map(|(_, a)| a.as_str());
    let mut scripts: Vec<PathBuf> = std::fs::read_dir("tests")
        .map_err(|e| {
            format!(
                "tests/: {e} (a mod's tests are tests/<name>.toml: docs/mods.md, \"Testing a mod\")"
            )
        })?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .filter(|p| filter.is_none_or(|f| p.to_string_lossy().contains(f)))
        .collect();
    scripts.sort();
    if scripts.is_empty() {
        return Err("no tests/*.toml to run".into());
    }
    println!(
        "running {} scripts against {}",
        scripts.len(),
        hmod.display()
    );
    let mut failed = 0;
    for path in &scripts {
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| Script::parse(&text))
            .and_then(|script| {
                let mut game = TestGame::load(&hmod)?;
                script.run(&mut game)?;
                Ok(script.steps.len())
            });
        match result {
            Ok(steps) => println!("test {} ... ok ({steps} steps)", path.display()),
            Err(e) => {
                failed += 1;
                println!("test {} ... FAILED\n  {e}", path.display());
            }
        }
    }
    let passed = scripts.len() - failed;
    if failed > 0 {
        return Err(format!("{failed} failed, {passed} passed"));
    }
    println!("test result: ok. {passed} passed");
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let path = build(true)?;
    let game = flag(args, "--game")
        .map(str::to_string)
        .or_else(|| std::env::var("HORIZON_CLIENT").ok())
        .unwrap_or_else(|| "horizon-client".into());
    let extra = args.iter().skip_while(|a| *a != "--").skip(1);
    println!(
        "Starting {game} with {} (rebuild with `cargo horizon-mod build` to reload it)",
        path.display()
    );
    let status = Command::new(&game)
        .arg("--dev-mod")
        .arg(&path)
        .args(extra)
        .status()
        .map_err(|e| {
            format!("{game}: {e} (pass --game <path to horizon-client> or set HORIZON_CLIENT)")
        })?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("the game exited with {status}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in SDK revision the tests pass explicitly.
    const REV: &str = "aaaabbbbccccdddd000011112222333344445555";

    #[test]
    fn the_template_is_a_valid_mod() {
        let dir = std::env::temp_dir().join(format!("horizon-mod-new-{}", std::process::id()));
        let path = dir.join("My-Mod");
        // The default SDK pin is this CLI's own build revision; built outside
        // a git repo there is none, and the default is an error, never a guess.
        let rev = env!("HORIZON_BUILD_REV");
        let mut args = vec![
            path.display().to_string(),
            "--name".into(),
            "My Mod".into(),
        ];
        if rev == "unknown" {
            assert!(new(&args).unwrap_err().contains("--sdk-rev"));
            args.push("--sdk-rev".into());
            args.push(REV.into());
        }
        new(&args).unwrap();
        let manifest =
            Manifest::parse(&std::fs::read_to_string(path.join(MANIFEST)).unwrap()).unwrap();
        assert_eq!(
            (manifest.id.as_str(), manifest.name.as_str()),
            ("my_mod", "My Mod")
        );
        // The chosen SDK pin is recorded for `port-report`.
        let cargo = std::fs::read_to_string(path.join("Cargo.toml")).unwrap();
        assert!(cargo.contains("name = \"my-mod\"") && cargo.contains("horizon-mod-sdk"));
        assert!(
            cargo.contains(&format!(
                "# horizon-sdk-pin: {}",
                if rev == "unknown" { REV } else { rev }
            )),
            "{cargo}"
        );
        // An explicit --sdk-rev is the pin, verbatim.
        let pinned = dir.join("Pinned");
        new(&[
            pinned.display().to_string(),
            "--sdk-rev".into(),
            REV.into(),
        ])
        .unwrap();
        let cargo = std::fs::read_to_string(pinned.join("Cargo.toml")).unwrap();
        assert!(cargo.contains(&format!("# horizon-sdk-pin: {REV}")), "{cargo}");
        // Both flags together: no.
        assert!(
            new(&[
                dir.join("Both").display().to_string(),
                "--sdk-path".into(),
                ".".into(),
                "--sdk-rev".into(),
                REV.into(),
            ])
            .unwrap_err()
            .contains("alternatives")
        );
        let script = std::fs::read_to_string(path.join("tests/hello.toml")).unwrap();
        assert_eq!(Script::parse(&script).unwrap().steps.len(), 3);
        assert!(
            new(&[path.display().to_string()]).is_err(),
            "never overwrites"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_content_template_builds_and_checks_with_no_code() {
        let dir = std::env::temp_dir().join(format!("horizon-mod-content-{}", std::process::id()));
        let path = dir.join("gems");
        let new_args = [
            path.display().to_string(),
            "--template".into(),
            "content".into(),
        ];
        new(&new_args).unwrap();
        assert!(!path.join("Cargo.toml").exists());
        let hmod = build_in(&path, true).unwrap();
        assert_eq!(hmod, path.join("target/horizon-mod/gems.hmod"));
        let package = Package::read(&hmod).unwrap();
        assert!(package.wasm.is_none());
        let content = Content::read(&hmod, &package.manifest).unwrap();
        assert!(
            content
                .files
                .contains(&"data/gems/horizon/block/glowing_amethyst.json".into())
        );
        assert_eq!(content.files.len(), 8, "{:?}", content.files);
        let report = check::check(&hmod, check::kind_of(&hmod).unwrap(), None, None).unwrap();
        assert!(!report.code);
        assert!(
            report.text().contains("no code: content only"),
            "{}",
            report.text()
        );
        // Without registries, a mod needs code.
        let manifest = std::fs::read_to_string(path.join(MANIFEST)).unwrap();
        let manifest = manifest.replace("[\"registries\"]", "[]");
        std::fs::write(path.join(MANIFEST), manifest).unwrap();
        assert!(build_in(&path, true).unwrap_err().contains("no Cargo.toml"));
        assert!(
            new(&[
                dir.join("x").display().to_string(),
                "--template".into(),
                "lua".into()
            ])
            .is_err()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_data_pack_only_mod_builds_and_checks() {
        let dir = std::env::temp_dir().join(format!("horizon-mod-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pack = dir.join("datapacks/p/data/minecraft/worldgen/noise");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(
            dir.join(MANIFEST),
            "id = \"packs\"\nname = \"Packs\"\nversion = \"1\"\napi = \"0.2\"\ndatapacks = [\"p\"]\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("datapacks/p/pack.mcmeta"),
            r#"{"pack":{"description":"P"}}"#,
        )
        .unwrap();
        std::fs::write(pack.join("n.json"), "{}").unwrap();
        let hmod = build_in(&dir, true).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&hmod).unwrap()).unwrap();
        let names: Vec<String> = (0..zip.len())
            .map(|i| zip.by_index_raw(i).unwrap().name().unwrap().into_owned())
            .collect();
        assert!(
            names.contains(&"datapacks/p/pack.mcmeta".to_owned()),
            "{names:?}"
        );
        let report = check::check(&hmod, check::kind_of(&hmod).unwrap(), None, None).unwrap();
        assert_eq!(report.datapacks, ["p"]);
        assert!(
            report.text().contains("no code: data packs only"),
            "{}",
            report.text()
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_native_template_packs_into_an_hnmod_the_registry_accepts() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("horizon-mod-native-{}", std::process::id()));
        let path = dir.join("machine-mod");
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let args = [
            path.display().to_string(),
            "--template".into(),
            "native".into(),
            "--horizon".into(),
            commit.into(),
        ];
        new(&args).unwrap();
        let api = std::fs::read_to_string(path.join("api/Cargo.toml")).unwrap();
        assert!(api.contains(&format!("rev = \"{commit}\"")), "{api}");
        // Packed as the launcher packs a mod folder: the manifest, then the bundle under
        // `mixins/<id>/` (docs/api/mod-files.md).
        let manifest = serde_json::json!({
            "schema": 1, "id": "machine_mod", "version": "0.1.0", "game": "26.3",
            "horizon": commit, "mixins": "b".repeat(40),
        });
        let hnmod = dir.join("machine_mod.hnmod");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&hnmod).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("horizon-native.json", options).unwrap();
        zip.write_all(manifest.to_string().as_bytes()).unwrap();
        for file in [
            "horizon-mixin.toml",
            "api/Cargo.toml",
            "api/src/lib.rs",
            ".gitignore",
        ] {
            assert!(horizon_mods::index::native::allowed(file), "{file}");
            zip.start_file(format!("mixins/machine_mod/{file}"), options)
                .unwrap();
            zip.write_all(&std::fs::read(path.join(file)).unwrap())
                .unwrap();
        }
        zip.finish().unwrap();
        let report = check::check(&hnmod, check::kind_of(&hnmod).unwrap(), None, None).unwrap();
        assert!(report.text().contains("machine_mod"), "{}", report.text());
        // A pin that is not a commit is refused; with none, the folder builds on the
        // instance's Horizon.
        let bad = [
            dir.join("bad").display().to_string(),
            "--template".into(),
            "native".into(),
            "--horizon".into(),
            "main".into(),
        ];
        assert!(new(&bad).unwrap_err().contains("40 lowercase hex"));
        let free = dir.join("free");
        new(&[
            free.display().to_string(),
            "--template".into(),
            "native".into(),
        ])
        .unwrap();
        let mixin = std::fs::read_to_string(free.join("horizon-mixin.toml")).unwrap();
        assert!(!mixin.contains("\nhorizon_revision"), "{mixin}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
