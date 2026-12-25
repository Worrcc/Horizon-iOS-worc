//! `server-bags` (API 125): `/bag <call> <place> <arguments>` makes one call
//! for the player typing it and replies with its result.
use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod};
use horizon_mod_sdk::server_bags::{self as bags, Amount, Filter, Place};

struct Fixture;

fn num<T: std::str::FromStr>(word: &str) -> Result<T, String> {
    word.parse().map_err(|_| format!("not a number: {word}"))
}
fn place(word: &str) -> Result<Place, String> {
    Ok(match word {
        "main" => Place::MainHand,
        "off" => Place::OffHand,
        "worn" => Place::Worn,
        n => Place::Inventory(num(n)?),
    })
}
/// `*` is everything, `-` nothing.
fn filter(word: &str) -> Filter {
    Filter {
        items: list(word),
        deny: word == "*",
    }
}
fn list(word: &str) -> Vec<String> {
    let ids = word.split(',').filter(|w| w.contains(':'));
    ids.map(str::to_owned).collect()
}
/// `minecraft:stone=4,minecraft:dirt=1`
fn amounts(word: &str) -> Result<Vec<Amount>, String> {
    let parts = word.split(',').filter_map(|w| w.split_once('='));
    parts
        .map(|(item, n)| {
            Ok(Amount {
                item: item.to_owned(),
                count: num(n)?,
            })
        })
        .collect()
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new().command("bag")))
    }
    fn command(&mut self, player: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let me = player.id.as_str();
        let words: Vec<&str> = args.text().split_whitespace().collect();
        if let ["carried"] = words.as_slice() {
            let all = bags::carried(me)?;
            let line = |b: &bags::Bag| {
                let ups: Vec<_> = b.upgrades.iter().map(|u| u.item.as_str()).collect();
                format!("{:?} x{} [{}]", b.place, b.multiplier, ups.join(","))
            };
            return Ok(Some(all.iter().map(line).collect::<Vec<_>>().join("; ")));
        }
        let [call, at, rest @ ..] = words.as_slice() else {
            return Err("call place ...".into());
        };
        let at = place(at)?;
        match (*call, rest) {
            ("stacks", []) => {
                let all = bags::stacks(me, at)?;
                let line = |s: &bags::BagStack| format!("{}:{}={}", s.slot, s.item, s.count);
                return Ok(Some(all.iter().map(line).collect::<Vec<_>>().join(",")));
            }
            ("open", []) => bags::open(me, at, "Bag")?,
            ("collect", [radius, accept, destroy]) => {
                bags::collect(me, at, num(radius)?, &filter(accept), &list(destroy))?
            }
            ("exchange", [take, give]) => {
                bags::exchange(me, at, &amounts(take)?, &amounts(give)?)?
            }
            ("take", [slot, accept, max]) => {
                bags::take(me, at, num(slot)?, &filter(accept), num(max)?)?
            }
            ("store", [slot, max]) => bags::store(me, at, num(slot)?, num(max)?)?,
            ("block", [x, y, z, into, accept]) => {
                let pos = (num(x)?, num(y)?, num(z)?);
                bags::move_block(me, at, pos, *into == "in", &filter(accept))?
            }
            ("eat", [slot]) => bags::eat(me, at, num(slot)?)?,
            _ => return Err("unknown call".into()),
        }
        Ok(Some("ok".into()))
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
