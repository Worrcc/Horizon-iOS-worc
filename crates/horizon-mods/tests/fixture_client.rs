//! Client port contract checks; no reload callback exists to exercise.
use horizon_mods::{
    manifest::componentize, set_http_fetcher, set_http_request_fetcher, AtmosphereScene, EyeMedium,
    HttpRequest, ItemInfo, Mods, Output, Package, RawResponse, Snapshot, Status,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, OnceLock},
};

static HTTP_TEST_LOCK: Mutex<()> = Mutex::new(());

fn fixture() -> &'static Path {
    static HMOD: OnceLock<PathBuf> = OnceLock::new();
    HMOD.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let output = Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/client"))
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
            .env("CARGO_NET_OFFLINE", "true")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        target().join("horizon-mod/client.hmod")
    })
}

fn client_fx_fixture() -> &'static Path {
    static HMOD: OnceLock<PathBuf> = OnceLock::new();
    HMOD.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let output = Command::new(env!("CARGO"))
            .current_dir(root.join("fixtures/ports/client-fx66"))
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["-p", "cargo-horizon-mod", "--", "horizon-mod", "build"])
            .env("CARGO_NET_OFFLINE", "true")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        target().join("horizon-mod/client_fx66.hmod")
    })
}

fn target() -> PathBuf {
    PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").expect("set CARGO_TARGET_DIR"))
}

fn load(path: &Path) -> Mods {
    let mut mods = Mods::load(&[path.to_path_buf()], |_| true, |_| false);
    assert_eq!(mods.entries().len(), 1);
    assert_eq!(mods.entries()[0].status, Status::Running);
    assert!(mods.drain().is_empty());
    mods
}

#[test]
fn an_old_client_mod_still_instantiates_without_client_fx() {
    let mods = load(fixture());
    assert!(!mods.wants_client_fx());
}

#[test]
fn client_fx_actions_reach_the_host_particle_and_audio_engines() {
    let mut mods = load(client_fx_fixture());
    mods.set_snapshot(Snapshot {
        particle_sets: Arc::new(HashSet::from(["client_fx66:spark".into()])),
        sound_events: Arc::new(HashSet::from(["client_fx66:ping".into()])),
        atmosphere: Some(AtmosphereScene {
            rain: 0.0,
            thunder: 0.0,
            day_time: 0,
            moon_phase: 0,
            camera_x: 0.0,
            camera_y: 64.0,
            camera_z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            eye: EyeMedium::Air,
            sky_light: 15,
            block_light: 0,
            sky_visible: true,
        }),
        ..Snapshot::default()
    });

    assert!(mods.command("fx66"));
    let output = mods.drain();
    assert!(output.iter().any(|o| matches!(o,
        Output::ClientFxParticles { sprite_set, at, count, .. }
            if sprite_set == "client_fx66:spark" && *at == (4.0, 70.0, 4.0) && *count == 3
    )));
    let styled = output
        .iter()
        .find_map(|o| match o {
            Output::ClientFxParticles {
                sprite_set, style, ..
            } if sprite_set == "client_fx66:spark" && style.is_some() => style.as_ref(),
            _ => None,
        })
        .expect("the styled particle reached the host");
    assert_eq!(
        styled.animation,
        horizon_mods::ClientFxParticleAnimation::Loop
    );
    assert_eq!(styled.frame_ticks, Some(2));
    assert_eq!(styled.lifetime, Some(6));
    assert_eq!(styled.gravity, Some(-0.5));
    assert_eq!(styled.friction, Some(0.8));
    assert_eq!(styled.velocity, Some([0.0, 1.0, 0.0]));
    assert_eq!(styled.velocity_jitter, Some([0.1, 0.0, 0.1]));
    assert_eq!(styled.size, Some([0.2, 0.8]));
    assert_eq!(styled.alpha, Some([1.0, 0.0]));
    assert!(styled.full_bright);
    let mixer = output
        .iter()
        .find_map(|o| match o {
            Output::ClientFxMixer { mod_id, gains } if mod_id == "client_fx66" => Some(*gains),
            _ => None,
        })
        .expect("the mixer reached the host");
    let mut expected = [1.0; 11];
    expected[1] = 0.5;
    expected[7] = 1.5;
    assert_eq!(mixer, expected);
    assert!(output.iter().any(|o| matches!(o,
        Output::ClientFxSound { event, at: Some((4.0, 70.0, 4.0)), .. }
            if event == "client_fx66:ping"
    )));
    assert!(output.iter().any(|o| matches!(o,
        Output::ClientFxSound { event, at: None, .. } if event == "client_fx66:ping"
    )));
    assert!(output.iter().any(|o| matches!(o,
        Output::ClientFxAmbient { event: Some(event), volume, .. }
            if event == "client_fx66:ping" && *volume == 0.25
    )));
    let chats: Vec<&str> = output
        .iter()
        .filter_map(|o| match o {
            Output::Chat { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(chats.contains(&"renderer ok2 refused true"), "{chats:?}");
    assert!(chats.contains(&"mixer ok refused true"), "{chats:?}");
}

#[test]
fn client_fx_mixer_can_be_cleared_to_neutral_gains() {
    let mut mods = load(client_fx_fixture());
    mods.set_snapshot(Snapshot {
        particle_sets: Arc::new(HashSet::from(["client_fx66:spark".into()])),
        sound_events: Arc::new(HashSet::from(["client_fx66:ping".into()])),
        atmosphere: Some(AtmosphereScene {
            rain: 0.0,
            thunder: 0.0,
            day_time: 0,
            moon_phase: 0,
            camera_x: 0.0,
            camera_y: 64.0,
            camera_z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            eye: EyeMedium::Air,
            sky_light: 15,
            block_light: 0,
            sky_visible: true,
        }),
        ..Snapshot::default()
    });
    assert!(mods.command("fx66 clear"));
    let output = mods.drain();
    let mixers: Vec<[f32; 11]> = output
        .iter()
        .filter_map(|o| match o {
            Output::ClientFxMixer { gains, .. } => Some(*gains),
            _ => None,
        })
        .collect();
    assert_eq!(mixers.len(), 2);
    assert_eq!(mixers[1], [1.0; 11]);
}

#[test]
fn client_fx_requires_the_capability_in_the_manifest() {
    let package = Package::read(client_fx_fixture()).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ports/client-fx66");
    let manifest = std::fs::read_to_string(root.join("horizon-mod.toml")).unwrap();
    let mut lines: Vec<&str> = manifest
        .lines()
        .filter(|line| !line.starts_with("capabilities") && !line.starts_with("experimental"))
        .collect();
    lines.push("capabilities = [\"chat\"]");
    let manifest = format!("{}\n", lines.join("\n"));
    let path = target().join("horizon-mod/client-fx66-no-capability.hmod");
    std::fs::write(
        &path,
        Package::write(&manifest, package.wasm.as_deref().unwrap()).unwrap(),
    )
    .unwrap();
    let mods = Mods::load(&[path], |_| true, |_| false);
    assert_eq!(mods.entries().len(), 1);
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(reason) if reason.contains("capability client-fx")),
        "{:?}",
        mods.entries()[0].status
    );
}

#[test]
fn client_fx_trap_discards_queued_work_and_stops_only_its_mod() {
    let mut mods = load(client_fx_fixture());
    mods.set_snapshot(Snapshot {
        particle_sets: Arc::new(HashSet::from(["client_fx66:spark".into()])),
        sound_events: Arc::new(HashSet::from(["client_fx66:ping".into()])),
        atmosphere: Some(AtmosphereScene {
            rain: 0.0,
            thunder: 0.0,
            day_time: 0,
            moon_phase: 0,
            camera_x: 0.0,
            camera_y: 64.0,
            camera_z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            eye: EyeMedium::Air,
            sky_light: 15,
            block_light: 0,
            sky_visible: true,
        }),
        ..Snapshot::default()
    });
    assert!(mods.command("fx66 trap"));
    let output = mods.drain();
    assert!(
        matches!(output.as_slice(), [Output::Stopped { name, .. }] if name == "Client fx 66 fixture")
    );
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

fn item(id: &str) -> ItemInfo {
    ItemInfo {
        item: id.into(),
        count: 3,
        display_name: String::new(),
        lore: vec![],
        components: String::new(),
    }
}

fn chat(mods: &mut Mods, command: &str) -> Vec<String> {
    assert!(mods.command(command));
    mods.drain()
        .into_iter()
        .map(|o| match o {
            Output::Chat { text, .. } => text,
            other => panic!("unexpected output: {other:?}"),
        })
        .collect()
}

#[test]
fn tooltip_known_unknown_and_unicode_bounds() {
    let mut mods = load(fixture());
    assert!(mods.wants_tooltips());
    assert_eq!(
        mods.tooltip_lines(&item("minecraft:diamond")),
        ["client diamond x3"]
    );
    for id in ["missing:unregistered", "minecraft:unregistered", "bad id"] {
        assert!(mods.tooltip_lines(&item(id)).is_empty());
        assert!(mods.drain().is_empty());
        assert_eq!(mods.entries()[0].status, Status::Running);
    }
    let lines = mods.tooltip_lines(&item("minecraft:book"));
    assert_eq!(lines.len(), 8);
    for (i, line) in lines.iter().enumerate() {
        assert_eq!(line, &format!("{i}{}", "é".repeat(255)));
        assert_eq!(line.chars().count(), 256);
    }
    assert!(mods.drain().is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn touch_controller_focus_context_and_removal() {
    let mut mods = load(fixture());
    let key = &mods.keys_of(0)[0];
    assert_eq!(
        (&*key.name, &*key.key, &*key.default_key),
        ("focus", "key.keyboard.r", "key.keyboard.r")
    );
    assert!(key.touch_context.is_none());
    assert!(!key.auto_shown);
    assert!(chat(&mut mods, "client_context").is_empty());
    let context = mods.keys_of(0)[0].touch_context.as_ref().unwrap();
    assert!(context.matches(Some("minecraft:horse"), Some("minecraft:diamond")));
    assert!(!context.matches(None, Some("minecraft:diamond")));
    assert!(!context.matches(Some("minecraft:horse"), Some("minecraft:stick")));
    assert!(chat(&mut mods, "client_button").is_empty());
    let (owner, name, button, pressed) = mods.touch_buttons().next().unwrap();
    assert_eq!(
        (owner, name, &*button.label, button.size, pressed),
        (0, "focus", "Port", 24.0, false)
    );
    mods.touch_key(0, "focus", true);
    mods.controller_key(0, "focus", true);
    mods.touch_key(0, "focus", false);
    assert_eq!(chat(&mut mods, "client_poll"), ["down focus"]);
    mods.controller_key(0, "focus", false);
    assert_eq!(chat(&mut mods, "client_poll"), ["up focus"]);
    // One press however many devices hold the key, and a screen opening
    // (`release_keys`) lets a touch/controller-held key go, with one fresh
    // press after; `touch-active` follows the touch controls, not focus.
    mods.controller_key(0, "focus", true);
    mods.touch_key(0, "focus", true);
    assert_eq!(chat(&mut mods, "client_poll"), ["down focus"]);
    mods.set_snapshot(Snapshot {
        touch_active: true,
        ..Default::default()
    });
    assert_eq!(
        chat(&mut mods, "client_touch_active"),
        ["touch-active true"]
    );
    mods.release_keys();
    assert!(!mods.touch_key_down(0, "focus"));
    assert_eq!(chat(&mut mods, "client_poll"), ["up focus"]);
    assert_eq!(
        chat(&mut mods, "client_touch_active"),
        ["touch-active true"]
    );
    mods.controller_key(0, "focus", false);
    mods.touch_key(0, "focus", false);
    assert!(chat(&mut mods, "client_poll").is_empty());
    mods.set_snapshot(Snapshot::default());
    assert_eq!(
        chat(&mut mods, "client_touch_active"),
        ["touch-active false"]
    );
    mods.touch_key(0, "focus", true);
    assert_eq!(chat(&mut mods, "client_poll"), ["down focus"]);
    assert!(chat(&mut mods, "client_remove").is_empty());
    assert_eq!(chat(&mut mods, "client_poll"), ["up focus"]);
    assert_eq!(mods.touch_buttons().count(), 0);
    assert!(!mods.touch_key_down(0, "focus"));
    assert!(mods.keys_of(0)[0].touch_context.is_none());
    assert!(!mods.keys_of(0)[0].auto_shown);
    assert_eq!(mods.keys_of(0)[0].key, "key.keyboard.r");
    mods.key("key.keyboard.r", true);
    mods.key("key.keyboard.r", false);
    assert_eq!(chat(&mut mods, "client_poll"), ["down focus", "up focus"]);
}

#[test]
fn input_focus_query_tracks_gameplay_and_discards_trapped_output() {
    let mut mods = load(fixture());
    assert_eq!(chat(&mut mods, "client_focus"), ["input-focused false"]);
    mods.set_snapshot(Snapshot {
        input_focused: true,
        ..Default::default()
    });
    assert_eq!(chat(&mut mods, "client_focus"), ["input-focused true"]);
    mods.registered_touch_key(0, "focus", true);
    assert_eq!(chat(&mut mods, "client_poll"), ["down focus"]);
    mods.controller_key(0, "focus", true);
    mods.set_snapshot(Snapshot::default());
    mods.release_keys();
    assert_eq!(chat(&mut mods, "client_poll"), ["up focus"]);

    assert!(mods.command("client_focus_trap"));
    let output = mods.drain();
    assert!(
        output
            .iter()
            .any(|item| matches!(item, Output::Stopped { .. }))
    );
    assert!(!output.iter().any(
        |item| matches!(item, Output::Chat { text, .. } if text == "discard trapped focus output")
    ));
}

#[test]
fn focus_query_requires_input_capability_and_old_mod_still_loads() {
    let manifest = horizon_mods::Manifest::parse(
        "id = \"focus\"\nname = \"Focus\"\nversion = \"1\"\napi = \"0.1\"\ncapabilities = []\n",
    )
    .unwrap();
    assert!(
        manifest
            .check_code_imports(["horizon:mods/input@0.1.0"], &["input.focused".into()],)
            .is_err()
    );
    assert_eq!(load(fixture()).entries()[0].status, Status::Running);
}

#[test]
fn audio_mix_mirrors_options() {
    let mut mods = load(fixture());
    mods.set_snapshot(Snapshot {
        audio_mix: Some(horizon_mods::AudioMix {
            master: 0.9,
            music: 0.8,
            sound: 0.7,
            ambient: 0.6,
            weather: 0.5,
        }),
        ..Default::default()
    });
    assert_eq!(
        chat(&mut mods, "client_audio_mix"),
        ["mix 0.90 0.80 0.70 0.60 0.50"]
    );
    mods.set_snapshot(Snapshot::default());
    assert_eq!(chat(&mut mods, "client_audio_mix"), ["mix none"]);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn audio_query_trap_stops_mod_and_discards_outputs() {
    let mut mods = load(fixture());
    assert!(mods.command("client_audio_trap"));
    let outputs = mods.drain();
    assert!(outputs
        .iter()
        .any(|out| matches!(out, Output::Stopped { .. })));
    assert!(!outputs.iter().any(
        |out| matches!(out, Output::Chat { text, .. } if text == "discard trapped audio output")
    ));
    assert_eq!(
        mods.entries()[0].status,
        Status::Failed("it took too long (an endless loop?)".into())
    );
}

fn variant(name: &str, core: &[u8]) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ports/client");
    let manifest = std::fs::read_to_string(root.join("horizon-mod.toml")).unwrap();
    let path = target().join(format!("horizon-mod/{name}.hmod"));
    std::fs::write(
        &path,
        Package::write(&manifest, &componentize(core).unwrap()).unwrap(),
    )
    .unwrap();
    path
}

#[test]
fn no_tooltip_export_is_optional() {
    fixture();
    let core = std::fs::read(target().join("wasm32-unknown-unknown/release/client.wasm")).unwrap();
    let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
    let interfaces = &metadata.resolve.interfaces;
    let exports = &mut metadata.resolve.worlds[metadata.world].exports;
    let before = exports.len();
    exports.retain(|_, item| {
        !matches!(item, wit_parser::WorldItem::Interface {id, ..}
        if interfaces[*id].name.as_deref() == Some("tooltip-events"))
    });
    assert_eq!(exports.len(), before - 1);
    let mut core = stripped.unwrap();
    wit_component::embed_component_metadata(
        &mut core,
        &metadata.resolve,
        metadata.world,
        wit_component::StringEncoding::UTF8,
    )
    .unwrap();
    let mut mods = load(&variant("client-no-listener", &core));
    assert!(!mods.wants_tooltips());
    assert!(mods.tooltip_lines(&item("minecraft:diamond")).is_empty());
    assert!(chat(&mut mods, "client_poll").is_empty());
    assert_eq!(mods.entries()[0].status, Status::Running);
}

fn fixture_http_response(url: &str) -> Option<RawResponse> {
    (url == "https://example.com/result").then(|| RawResponse {
        status: 200,
        gzip: false,
        wire: b"fixture body".to_vec(),
        location: None,
    })
}

fn fixture_http_request(request: &HttpRequest) -> Option<RawResponse> {
    match request.url.as_str() {
        "https://example.com/result" => Some(RawResponse {
            status: 200,
            gzip: false,
            wire: b"fixture body".to_vec(),
            location: None,
        }),
        "https://example.com/chunk" => Some(RawResponse {
            status: 200,
            gzip: false,
            wire: b"chunk body".to_vec(),
            location: None,
        }),
        "https://example.com/method" if request.method == "PATCH" => Some(RawResponse {
            status: 307,
            gzip: false,
            wire: Vec::new(),
            location: Some("/method-final".to_owned()),
        }),
        "https://example.com/method-final" => {
            let auth = request
                .headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case("authorization"))
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            let agent = request
                .headers
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case("user-agent"))
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            Some(RawResponse {
                status: 200,
                gzip: false,
                wire: format!(
                    "{}|{}|{}|{}",
                    request.method,
                    auth,
                    agent,
                    String::from_utf8_lossy(request.body.as_deref().unwrap_or_default())
                )
                .into_bytes(),
                location: None,
            })
        }
        _ => None,
    }
}

fn fixture_chunk_request(request: &HttpRequest) -> Option<RawResponse> {
    match request.url.as_str() {
        "https://example.com/chunk" => Some(RawResponse {
            status: 200,
            gzip: false,
            wire: b"chunk body".to_vec(),
            location: None,
        }),
        "https://example.com/result" => Some(RawResponse {
            status: 200,
            gzip: false,
            wire: b"fixture body".to_vec(),
            location: None,
        }),
        _ => None,
    }
}

#[test]
fn http_response_export_receives_async_fixture_result() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(Some(fixture_http_response));
    let mut mods = load(fixture());
    assert!(mods.command("client_http"));
    assert!(mods.drain().is_empty());
    let response = (0..200).find_map(|tick| {
        std::thread::sleep(std::time::Duration::from_millis(5));
        mods.tick(tick);
        let output = mods.drain();
        output.into_iter().map(|item| match item {
            Output::Chat { text, .. } => text,
            other => panic!("unexpected HTTP output: {other:?}"),
        })
        .next()
    });
    set_http_fetcher(None);
    assert_eq!(response.as_deref(), Some("http 1 fixture body"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn http_response_export_is_optional() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    fixture();
    let core = std::fs::read(target().join("wasm32-unknown-unknown/release/client.wasm")).unwrap();
    let (stripped, mut metadata) = wit_component::metadata::decode(&core).unwrap();
    let interfaces = &metadata.resolve.interfaces;
    let exports = &mut metadata.resolve.worlds[metadata.world].exports;
    let before = exports.len();
    exports.retain(|_, item| {
        !matches!(item, wit_parser::WorldItem::Interface {id, ..}
        if interfaces[*id].name.as_deref() == Some("http-events"))
    });
    assert_eq!(exports.len(), before - 1);
    let mut core = stripped.unwrap();
    wit_component::embed_component_metadata(
        &mut core,
        &metadata.resolve,
        metadata.world,
        wit_component::StringEncoding::UTF8,
    )
    .unwrap();
    set_http_fetcher(Some(fixture_http_response));
    let mut mods = load(&variant("client-no-http-listener", &core));
    assert!(mods.command("client_http"));
    assert!(mods.drain().is_empty());
    for tick in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        mods.tick(tick);
        assert!(mods.drain().is_empty());
    }
    set_http_fetcher(None);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn http_response_trap_stops_mod_and_discards_callback_output() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(Some(fixture_http_response));
    let mut mods = load(fixture());
    assert!(mods.command("client_http_trap"));
    let mut outputs = Vec::new();
    for tick in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        mods.tick(tick);
        outputs.extend(mods.drain());
        if mods.entries()[0].status != Status::Running {
            break;
        }
    }
    set_http_fetcher(None);
    assert!(!outputs
        .iter()
        .any(|item| matches!(item, Output::Chat { .. })));
    assert!(outputs
        .iter()
        .any(|item| matches!(item, Output::Stopped { .. })));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn http_chunk_fetch_streams_and_read_returns_the_slice() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(None);
    set_http_request_fetcher(Some(fixture_chunk_request));
    let mut mods = load(fixture());
    assert!(mods.command("client_http_chunk"));
    let responses = (0..200)
        .find_map(|tick| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            mods.tick(tick);
            let output = mods.drain();
            let chats: Vec<_> = output
                .into_iter()
                .map(|item| match item {
                    Output::Chat { text, .. } => text,
                    other => panic!("unexpected HTTP output: {other:?}"),
                })
                .collect();
            (!chats.is_empty()).then_some(chats)
        })
        .expect("chunk callback ran");
    set_http_request_fetcher(None);
    assert_eq!(responses.len(), 1);
    assert!(responses[0].starts_with("chunk 1 0 10 true "));
    assert!(responses[0].contains("chunk body"));
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn http_chunk_trap_stops_mod_and_discards_chunk_output() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(None);
    set_http_request_fetcher(Some(fixture_chunk_request));
    let mut mods = load(fixture());
    assert!(mods.command("client_http_chunk_trap"));
    let mut outputs = Vec::new();
    for tick in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        mods.tick(tick);
        outputs.extend(mods.drain());
        if mods.entries()[0].status != Status::Running {
            break;
        }
    }
    set_http_request_fetcher(None);
    assert!(!outputs
        .iter()
        .any(|item| matches!(item, Output::Chat { .. })));
    assert!(outputs
        .iter()
        .any(|item| matches!(item, Output::Stopped { .. })));
    assert!(matches!(mods.entries()[0].status, Status::Failed(_)));
}

#[test]
fn http_send_applies_method_headers_redirects_and_tls_options() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(None);
    set_http_request_fetcher(Some(fixture_http_request));
    let mut mods = load(fixture());
    assert!(mods.command("client_http_send"));
    let response = (0..200)
        .find_map(|tick| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            mods.tick(tick);
            mods.drain().into_iter().map(|item| match item {
                Output::Chat { text, .. } => text,
                other => panic!("unexpected HTTP output: {other:?}"),
            })
            .next()
        })
        .expect("send callback ran");
    set_http_request_fetcher(None);
    assert!(response.contains("chunk 1 0 "));
    assert!(
        response.contains("PATCH|Bearer guest|guest-agent|payload"),
        "{response}"
    );
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn http_send_invalid_tls_options_fail_without_network() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    set_http_fetcher(None);
    set_http_request_fetcher(Some(fixture_http_request));
    let mut mods = load(fixture());
    assert_eq!(
        chat(&mut mods, "client_http_send_bad_tls"),
        ["send error HttpError::TlsFailed"]
    );
    for tick in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        mods.tick(tick);
        assert!(mods.drain().is_empty());
    }
    set_http_request_fetcher(None);
    assert_eq!(mods.entries()[0].status, Status::Running);
}

#[test]
fn http_capability_is_required_for_guest_calls() {
    let _guard = HTTP_TEST_LOCK.lock().unwrap();
    fixture();
    let core = std::fs::read(target().join("wasm32-unknown-unknown/release/client.wasm")).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ports/client");
    let manifest = std::fs::read_to_string(root.join("horizon-mod.toml")).unwrap();
    let manifest = manifest
        .replace(", \"http\"", "")
        .replace("http-hosts = [\"example.com\"]\n", "");
    let path = target().join("horizon-mod/client-no-http-cap.hmod");
    std::fs::write(
        &path,
        Package::write(&manifest, &componentize(&core).unwrap()).unwrap(),
    )
    .unwrap();
    let mods = Mods::load(&[path], |_| true, |_| false);
    assert_eq!(mods.entries().len(), 1);
    assert_eq!(
        mods.entries()[0].status,
        Status::Failed("uses capability http, missing from horizon-mod.toml".into())
    );
}

fn leb(mut n: usize, out: &mut Vec<u8>) {
    loop {
        let byte = (n & 127) as u8;
        n >>= 7;
        out.push(byte | if n == 0 { 0 } else { 128 });
        if n == 0 {
            break;
        }
    }
}

#[test]
fn malformed_tooltip_return_pointer_is_bounded() {
    use wasmparser::{Parser, Payload, TypeRef};
    fixture();
    let core = std::fs::read(target().join("wasm32-unknown-unknown/release/client.wasm")).unwrap();
    let mut imported = 0;
    let mut function = None;
    let mut sections = Vec::new();
    let mut bodies = Vec::new();
    for payload in Parser::new(0).parse_all(&core) {
        let payload = payload.unwrap();
        if let Some(section) = payload.as_section() {
            sections.push(section);
        }
        match payload {
            Payload::ImportSection(reader) => {
                for import in reader.into_imports() {
                    if matches!(import.unwrap().ty, TypeRef::Func(_)) {
                        imported += 1;
                    }
                }
            }
            Payload::ExportSection(reader) => {
                for export in reader {
                    let export = export.unwrap();
                    if export.name.contains("tooltip-events") && export.name.ends_with("lines") {
                        function = Some(export.index as usize);
                    }
                }
            }
            Payload::CodeSectionEntry(body) => bodies.push(body.range()),
            _ => {}
        }
    }
    let broken = function.expect("tooltip lines export") - imported;
    let mut code = Vec::new();
    leb(bodies.len(), &mut code);
    for (i, range) in bodies.into_iter().enumerate() {
        // Return an out-of-memory pointer to the canonical ABI's list record.
        let body = if i == broken {
            &[0, 0x41, 0x7c, 0x0b][..]
        } else {
            &core[range]
        };
        leb(body.len(), &mut code);
        code.extend_from_slice(body);
    }
    let mut malformed = core[..8].to_vec();
    for (id, range) in sections {
        let bytes = if id == 10 { &code[..] } else { &core[range] };
        malformed.push(id);
        leb(bytes.len(), &mut malformed);
        malformed.extend_from_slice(bytes);
    }
    let mut mods = load(&variant("client-malformed", &malformed));
    assert!(mods.wants_tooltips());
    assert!(mods.tooltip_lines(&item("minecraft:diamond")).is_empty());
    assert!(
        matches!(&mods.entries()[0].status, Status::Failed(reason) if reason.contains("out of bounds")),
        "{:?}",
        mods.entries()[0].status
    );
}
