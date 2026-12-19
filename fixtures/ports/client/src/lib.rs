use horizon_mod_sdk::{HttpEventOutcome, Mod, Registration, audio_mix, chat, game, http, input};
use std::sync::atomic::{AtomicBool, Ordering};

static TRAP_HTTP_RESPONSE: AtomicBool = AtomicBool::new(false);
static TRAP_HTTP_CHUNK: AtomicBool = AtomicBool::new(false);

struct Client;

impl Mod for Client {
    fn init() -> Result<(Self, Registration), String> {
        game::set_tooltip_hook(true);
        input::register_key("focus", "Port focus", "key.keyboard.r")?;
        input::register_key("click", "Port click", "key.mouse.right")?;
        Ok((
            Self,
            Registration::new()
                .command("client_context")
                .command("client_button")
                .command("client_remove")
                .command("client_poll")
                .command("client_claim_wheel")
                .command("client_touch_active")
                .command("client_focus")
                .command("client_focus_trap")
                .command("client_audio_mix")
                .command("client_audio_trap")
                .command("client_http")
                .command("client_http_trap")
                .command("client_http_chunk")
                .command("client_http_chunk_trap")
                .command("client_http_send")
                .command("client_http_send_bad_tls"),
        ))
    }

    fn command(&mut self, name: &str, _args: &str) -> Result<Option<String>, String> {
        match name {
            "client_context" => input::set_touch_button_context(
                "focus",
                Some(&input::TouchContext {
                    riding: vec!["minecraft:*".into()],
                    holding: vec!["minecraft:diamond".into()],
                }),
            )?,
            "client_button" => input::set_touch_button(
                "focus",
                Some(&input::TouchButton {
                    label: "Port".into(),
                    icon: None,
                    anchor: input::Corner::BottomRight,
                    dx: 24.0,
                    dy: 24.0,
                    size: 24.0,
                    lit: false,
                }),
            )?,
            "client_remove" => {
                input::set_touch_button("focus", None)?;
                input::set_touch_button_context("focus", None)?;
            }
            "client_claim_wheel" => input::claim_wheel(true),
            "client_touch_active" => {
                chat::show(&format!("touch-active {}", input::touch_active()));
            }
            "client_focus" => chat::show(&format!("input-focused {}", input::focused())),
            "client_focus_trap" => {
                let _ = input::focused();
                chat::show("discard trapped focus output");
                panic!("focus query trap");
            }
            "client_audio_mix" => match audio_mix::current() {
                Some(mix) => chat::show(&format!(
                    "mix {:.2} {:.2} {:.2} {:.2} {:.2}",
                    mix.master, mix.music, mix.sound, mix.ambient, mix.weather
                )),
                None => chat::show("mix none"),
            },
            "client_audio_trap" => {
                let _ = audio_mix::current();
                chat::show("discard trapped audio output");
                loop {
                    core::hint::spin_loop();
                }
            }
            "client_poll" => {
                for event in input::poll() {
                    match event {
                        input::Event::KeyDown(name) => chat::show(&format!("down {name}")),
                        input::Event::KeyUp(name) => chat::show(&format!("up {name}")),
                        input::Event::Wheel(steps) => chat::show(&format!("wheel {steps}")),
                        _ => {}
                    }
                }
            }
            "client_http" => {
                http::get("https://example.com/result", 0).map_err(|e| format!("{e:?}"))?;
            }
            "client_http_trap" => {
                TRAP_HTTP_RESPONSE.store(true, Ordering::Relaxed);
                http::get("https://example.com/result", 0).map_err(|e| format!("{e:?}"))?;
            }
            "client_http_chunk" => {
                http::fetch(
                    &http::Request {
                        method: http::Method::Post,
                        url: "https://example.com/chunk".into(),
                        headers: vec![("Content-Type".into(), "text/plain".into())],
                        body: Some(b"abc".to_vec()),
                    },
                    0,
                )
                .map_err(|e| format!("{e:?}"))?;
            }
            "client_http_chunk_trap" => {
                TRAP_HTTP_CHUNK.store(true, Ordering::Relaxed);
                http::fetch(
                    &http::Request {
                        method: http::Method::Get,
                        url: "https://example.com/chunk".into(),
                        headers: vec![],
                        body: None,
                    },
                    0,
                )
                .map_err(|e| format!("{e:?}"))?;
            }
            "client_http_send" => {
                http::send(
                    &http::SendRequest {
                        method: "PATCH".into(),
                        url: "https://example.com/method".into(),
                        headers: vec![
                            ("Authorization".into(), "Bearer guest".into()),
                            ("User-Agent".into(), "guest-agent".into()),
                            ("Content-Type".into(), "text/plain".into()),
                        ],
                        body: Some(b"payload".to_vec()),
                        redirects: http::RedirectPolicy::ListedHosts,
                        max_redirects: 3,
                        tls: Some(http::TlsOptions {
                            extra_roots: vec![],
                            client_certificate: vec![],
                            client_key: None,
                            min_version: Some(http::TlsVersion::Tls13),
                        }),
                    },
                    0,
                )
                .map_err(|e| format!("{e:?}"))?;
            }
            "client_http_send_bad_tls" => {
                let outcome = http::send(
                    &http::SendRequest {
                        method: "GET".into(),
                        url: "https://example.com/result".into(),
                        headers: vec![],
                        body: None,
                        redirects: http::RedirectPolicy::None,
                        max_redirects: 0,
                        tls: Some(http::TlsOptions {
                            extra_roots: vec![vec![0, 0, 0]],
                            client_certificate: vec![],
                            client_key: None,
                            min_version: None,
                        }),
                    },
                    0,
                );
                match outcome {
                    Ok(_) => chat::show("send accepted bad tls"),
                    Err(e) => chat::show(&format!("send error {e:?}")),
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn tooltip_lines(&mut self, item: &game::ItemInfo) -> Vec<String> {
        match item.item.as_str() {
            "minecraft:diamond" => vec![format!("client diamond x{}", item.count)],
            // Deliberately exceed both host limits, including multibyte text.
            "minecraft:book" => (0..10).map(|i| format!("{i}{}", "é".repeat(300))).collect(),
            _ => vec![],
        }
    }

    fn http_response(&mut self, id: u32, outcome: HttpEventOutcome) {
        if let HttpEventOutcome::Ok(response) = outcome {
            chat::show(&format!(
                "http {id} {}",
                String::from_utf8_lossy(&response.body)
            ));
            if TRAP_HTTP_RESPONSE.swap(false, Ordering::Relaxed) {
                panic!("fixture HTTP callback trap");
            }
        }
    }

    fn http_chunk(&mut self, id: u32, from: u32, data: &[u8], done: bool) {
        if TRAP_HTTP_CHUNK.swap(false, Ordering::Relaxed) {
            panic!("fixture HTTP chunk callback trap");
        }
        let read = http::read(id, from, 64 * 1024).unwrap_or_default();
        chat::show(&format!(
            "chunk {id} {from} {} {done} {} {}",
            data.len(),
            String::from_utf8_lossy(&read),
            String::from_utf8_lossy(data)
        ));
    }
}

horizon_mod_sdk::export_mod!(Client);
