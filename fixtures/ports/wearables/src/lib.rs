use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};
use horizon_mod_sdk::wearables;

struct Fixture;

fn fmt_stack(stack: &wearables::Stack) -> String {
    let components = stack
        .components
        .as_ref()
        .map(|bytes| format!("{}:{}", bytes.len(), bytes.first().copied().unwrap_or(0)))
        .unwrap_or_else(|| "-".into());
    format!("{} x{} {}", stack.item, stack.count, components)
}

fn fmt_synced(slots: &[wearables::SyncedSlot]) -> String {
    slots
        .iter()
        .map(|slot| {
            let stack = slot
                .stack
                .as_ref()
                .map(fmt_stack)
                .unwrap_or_default();
            let mods = slot
                .modifiers
                .iter()
                .map(|m| format!("{}={}:{}", m.attribute, m.amount, m.operation))
                .collect::<Vec<_>>()
                .join(",");
            format!("{}:{}={}[{}]", slot.kind, slot.index, stack, mods)
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn fmt_slots(slots: &[wearables::Slot]) -> String {
    slots
        .iter()
        .map(|slot| match &slot.stack {
            Some(stack) => format!("{}:{}={}", slot.kind, slot.index, fmt_stack(stack)),
            None => format!("{}:{}=", slot.kind, slot.index),
        })
        .collect::<Vec<_>>()
        .join(";")
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        let command = if cfg!(feature = "trap") {
            "weartrap"
        } else {
            "wear"
        };
        Ok((Self, Registration::new().command(command)))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let mut parts = args.text().split_whitespace();
        let reply = match parts.next() {
            Some("trapwear") => {
                let _ = wearables::register_slot(&wearables::SlotKind {
                    name: "trapcharm".into(),
                    slots: 1,
                    tags: Vec::new(),
                    order: 0,
                });
                let _ = wearables::equip("alice", "trapcharm", 0, "minecraft:diamond_helmet", 1);
                players::broadcast("trap output");
                if cfg!(feature = "trap") {
                    panic!("wearables trap");
                }
                "ok:no trap".to_owned()
            }
            Some("trap") => {
                players::broadcast("trap output");
                if cfg!(feature = "trap") {
                    panic!("wearables trap");
                }
                "ok:no trap".to_owned()
            }
            Some("register-demo") => {
                match wearables::register_slot(&wearables::SlotKind {
                    name: "charm".into(),
                    slots: 2,
                    tags: vec!["minecraft:head_armor".into()],
                    order: 1,
                }) {
                    Ok(id) => format!("ok:{id}"),
                    Err(e) => format!("err:{e}"),
                }
            }
            Some("register") => {
                let name = parts.next().unwrap_or("").to_owned();
                let slots = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let tags = parts.next().unwrap_or("");
                let tags = if tags == "none" || tags.is_empty() {
                    Vec::new()
                } else {
                    tags.split(',').map(str::to_owned).collect()
                };
                let order = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                match wearables::register_slot(&wearables::SlotKind {
                    name,
                    slots,
                    tags,
                    order,
                }) {
                    Ok(id) => format!("ok:{id}"),
                    Err(e) => format!("err:{e}"),
                }
            }
            Some("unregister") => {
                let name = parts.next().unwrap_or("").to_owned();
                match wearables::unregister_slot(&name) {
                    Ok(()) => "ok".to_owned(),
                    Err(e) => format!("err:{e}"),
                }
            }
            Some("slots") => match wearables::slots("alice") {
                Ok(slots) => format!("ok:{}", fmt_slots(&slots)),
                Err(e) => format!("err:{e}"),
            },
            Some("synced") => match wearables::synced_slots("alice") {
                Ok(slots) => format!("ok:{}", fmt_synced(&slots)),
                Err(e) => format!("err:{e}"),
            },
            Some("equip") => {
                let kind = parts.next().unwrap_or("").to_owned();
                let index = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let item = parts.next().unwrap_or("").to_owned();
                let count = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                match wearables::equip("alice", &kind, index, &item, count) {
                    Ok(stack) => format!("ok:{}", fmt_stack(&stack)),
                    Err(e) => format!("err:{e}"),
                }
            }
            Some("unequip") => {
                let kind = parts.next().unwrap_or("").to_owned();
                let index = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let count = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                match wearables::unequip("alice", &kind, index, count) {
                    Ok(stack) => format!("ok:{}", fmt_stack(&stack)),
                    Err(e) => format!("err:{e}"),
                }
            }
            _ => "err:unknown".to_owned(),
        };
        Ok(Some(reply))
    }
}

horizon_mod_sdk::export_wearables_mod!(Fixture);
