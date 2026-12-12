//! Config layer on a server mod: the `config` command (SDK `config`, storage
//! only, no host function). Host test: tests/config/mod.rs.
use horizon_mod_sdk::config::{self, Config, Entry, Kind, Scope};
use horizon_mod_sdk::server::Args;

const ENTRIES: &[Entry] = &[
    Entry {
        name: "enabled",
        comment: "Turn the thing on.",
        kind: Kind::Bool(false),
    },
    Entry {
        name: "radius",
        comment: "Blocks.\nThe second line.",
        kind: Kind::Int {
            default: 5,
            min: 1,
            max: 16,
            step: 1,
        },
    },
    Entry {
        name: "scale",
        comment: "Multiplier.",
        kind: Kind::Float {
            default: 1.5,
            min: 0.5,
            max: 2.0,
            step: 0.5,
        },
    },
    Entry {
        name: "motd",
        comment: "Shown on the page only.",
        kind: Kind::Text("hello"),
    },
    Entry {
        name: "mode",
        comment: "Pick one.",
        kind: Kind::Choice {
            default: "easy",
            choices: &["easy", "hard"],
        },
    },
];

fn load() -> Config {
    config::load(Scope::Server, 100, ENTRIES)
}

fn summary(c: &Config) -> String {
    format!(
        "{} {} {} {} {}",
        c.flag("enabled"),
        c.int("radius"),
        c.float("scale"),
        c.text("motd"),
        c.choice("mode")
    )
}

pub fn run(args: &Args) -> Result<Option<String>, String> {
    let reply = match args.text().trim() {
        "defaults" => summary(&load()),
        // A click on each of the first two widgets, then the file is saved.
        "change" => {
            let mut c = load();
            c.click(100);
            c.click(101);
            c.click(101);
            c.save()?;
            format!("saved {}", summary(&c))
        }
        // A hand-edited file with bad values: they fall back or clamp.
        "corrupt" => {
            horizon_mod_sdk::storage::set(
                "config.server",
                b"enabled = maybe\nradius = 99\nscale = NaN\nmode = nope\nmotd = hi\nnot a line\n",
            )?;
            summary(&load())
        }
        other => return Err(format!("unknown mode {other}")),
    };
    Ok(Some(reply))
}
