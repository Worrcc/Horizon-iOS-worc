//! `server-entity-control` (API 122): `/ec <call> <arguments>` makes one call
//! for the player typing it and replies with its result. A `charm` worn in an
//! extra slot is used up in place of a death.
use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod};
use horizon_mod_sdk::server_entity_control::{self as control, ModifierOperation, Point};
use horizon_mod_sdk::server_living_extra::{LivingExtraDecision, LivingExtraEvent, subscribe};
use horizon_mod_sdk::wearables;

struct Fixture;

fn num<T: std::str::FromStr>(word: &str) -> Result<T, String> {
    word.parse().map_err(|_| format!("not a number: {word}"))
}
fn point(words: &[&str]) -> Result<Point, String> {
    let [x, y, z] = words else {
        return Err("x y z".into());
    };
    Ok(Point {
        x: num(x)?,
        y: num(y)?,
        z: num(z)?,
    })
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        wearables::register_slot(&wearables::SlotKind {
            name: "charm".into(),
            slots: 1,
            tags: vec![],
            order: 0,
        })?;
        Ok((Self, Registration::new().command("ec")))
    }

    fn living_extra(&mut self, _: &str, event: LivingExtraEvent) -> LivingExtraDecision {
        if let LivingExtraEvent::Death((victim, _, _)) = event
            && let Some(player) = victim.player
        {
            if control::consume_worn(&player, "charm", 0, 1) == Ok(1) {
                return LivingExtraDecision::Cancel;
            }
        }
        LivingExtraDecision::Allow
    }

    fn command(&mut self, player: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let me = player.id.as_str();
        let words: Vec<&str> = args.text().split_whitespace().collect();
        let done = |r: Result<(), String>| r.map(|()| Some("ok".to_owned()));
        match words.as_slice() {
            ["hurt", mob, amount, kind] => {
                done(control::hurt_mob(me, num(mob)?, num(amount)?, kind))
            }
            ["ignite", mob, ticks] => done(control::ignite_mob(num(mob)?, num(ticks)?)),
            ["bolt", at @ ..] => done(control::lightning(me, point(at)?)),
            ["items", radius] => {
                let at = Point {
                    x: player.x,
                    y: player.y,
                    z: player.z,
                };
                let items = control::items_near(&player.dimension, at, num(radius)?);
                Ok(Some(format!("{items:?}")))
            }
            ["push", item, v @ ..] => done(control::push_item(num(item)?, point(v)?)),
            ["state"] => Ok(Some(format!("{:?}", control::state(me)))),
            ["modify", attribute, id, amount] => done(control::set_modifier(
                me,
                attribute,
                id,
                num(amount)?,
                ModifierOperation::AddMultipliedBase,
            )),
            ["restore", attribute, id] => done(control::remove_modifier(me, attribute, id)),
            ["enchant", id, levels] => done(control::set_enchantment_bonus(me, id, num(levels)?)),
            ["shield", ticks] => done(control::set_invulnerability_bonus(me, num(ticks)?)),
            ["foods"] => Ok(Some(format!("{:?}", control::foods_eaten()))),
            ["equip", item] => wearables::equip(me, "charm", 0, item, 1).map(|s| Some(s.item)),
            ["unequip"] => wearables::unequip(me, "charm", 0, 1).map(|s| Some(s.item)),
            ["flood"] => {
                let ok = (0..2000)
                    .filter(|_| control::set_invulnerability_bonus(me, 0).is_ok())
                    .count();
                Ok(Some(ok.to_string()))
            }
            ["trap"] => panic!("asked to"),
            _ => Err("unknown call".into()),
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, living_extra);
