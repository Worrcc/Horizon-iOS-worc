//! One sandbox command for API 52's `text.format` and `players.tell-rich`,
//! plus their bounds. Host test: tests/text52/mod.rs.
use horizon_mod_sdk::server::{Args, players, text};

const RICH: &str = r#"{"text":"Hi ","extra":[{"text":"Alice","color":"gold","bold":true,"click_event":{"action":"run_command","command":"/msg"},"hover_event":{"action":"show_text","value":"there"}}]}"#;

fn vars(n: usize) -> Vec<(String, String)> {
    (0..n).map(|i| (format!("v{i}"), i.to_string())).collect()
}

pub fn run(args: &Args) -> Result<Option<String>, String> {
    let pairs = [
        ("name".to_string(), "Alice".to_string()),
        ("n".to_string(), "7".to_string()),
    ];
    let reply = match args.text().trim() {
        "format" => text::format("Hi %name%, ${n} and %x% and ${name}", &pairs)?,
        "format_many" => match text::format("x", &vars(65)) {
            Ok(_) => "accepted".into(),
            Err(_) => "refused".into(),
        },
        "rich" => match players::tell_rich("alice", RICH) {
            Ok(true) => "rich ok".into(),
            Ok(false) => "rich offline".into(),
            Err(e) => format!("rich err {e}"),
        },
        "rich_deep" => {
            let deep = format!("{}\"x\"{}", "{\"extra\":[".repeat(9), "]}".repeat(9));
            match players::tell_rich("alice", &deep) {
                Ok(_) => "accepted".into(),
                Err(e) => format!("rich err {e}"),
            }
        }
        "rich_url" => {
            let bad =
                r#"{"text":"x","click_event":{"action":"open_url","url":"javascript:alert(1)"}}"#;
            match players::tell_rich("alice", bad) {
                Ok(_) => "accepted".into(),
                Err(e) => format!("rich err {e}"),
            }
        }
        // 65 text calls in one tick: the last one is refused.
        "calls" => {
            let mut ok = 0;
            for _ in 0..65 {
                if text::format("x", &[]).is_ok() {
                    ok += 1;
                }
            }
            format!("calls {ok}")
        }
        other => return Err(format!("unknown mode {other}")),
    };
    Ok(Some(reply))
}
