use super::*;
use horizon_mods::{
    AttributeModifier, AttributeOperation, MobAttributes, RegistryReadData, ServerRegistries,
};

const ID: &str = "test_api20_server";
fn player() -> ServerPlayer {
    ServerPlayer {
        id: "alice".into(),
        name: "Alice".into(),
        x: 0.,
        y: 64.,
        z: 0.,
        dimension: "minecraft:overworld".into(),
        game_mode: GameMode::Survival,
        health: 20.,
    }
}
fn modifier(id: &str) -> AttributeModifier {
    AttributeModifier {
        attribute: "max_health".into(),
        id: id.into(),
        amount: 1.0,
        operation: AttributeOperation::AddValue,
    }
}
fn setup(tick: u64) -> Mods {
    let mut mods = load("api50.hmod");
    assert!(mods.is_running(), "{:?}", mods.entries()[0].status);
    mods.set_server_registries(ServerRegistries {
        items: RegistryReadData::default(),
        loot_tables: ["minecraft:chests/a".to_owned()].into(),
        max_stacks: [
            ("minecraft:diamond".to_owned(), 64),
            ("minecraft:saddle".to_owned(), 1),
            ("minecraft:bone".to_owned(), 64),
        ]
        .into(),
        ..Default::default()
    });
    mods.set_snapshot(Snapshot {
        tick,
        players: vec![player()],
        mob_attributes: vec![MobAttributes {
            mob: 7,
            values: vec![("max_health".into(), 20.0)],
            modifiers: vec![modifier(&format!("{ID}:m0")), modifier("other_mod:m0")],
        }]
        .into(),
        ..Default::default()
    });
    mods.drain();
    mods
}
fn run(mods: &mut Mods, mode: &str) -> Vec<Output> {
    assert!(mods.server_command(&player(), &format!("api50 {mode}")));
    let out = mods.drain();
    assert!(
        out.iter()
            .any(|o| matches!(o, Output::Reply { text, error: false, .. } if text == "api50 ok")),
        "{mode}: {out:?}"
    );
    assert!(mods.is_running());
    out
}

#[test]
fn api50_loot_edits_are_handed_out_once_and_go_with_the_mod() {
    let mut mods = setup(1);
    // A fresh Mods always answers, even with no edits yet.
    assert_eq!(mods.take_loot_edits(), Some(vec![]));
    assert_eq!(mods.take_loot_edits(), None);
    run(&mut mods, "loot");
    let edits = mods.take_loot_edits().unwrap();
    assert_eq!(edits.len(), 1);
    let (table, edit) = &edits[0];
    assert_eq!(table, "minecraft:chests/a");
    assert_eq!(edit.remove, ["minecraft:bone"]);
    assert_eq!(
        (
            edit.add[0].item.as_str(),
            edit.add[0].count,
            edit.add[0].chance
        ),
        ("minecraft:diamond", 3, 0.5)
    );
    assert_eq!(mods.take_loot_edits(), None);
    run(&mut mods, "loot-clear");
    assert_eq!(mods.take_loot_edits(), Some(vec![]));
    run(&mut mods, "loot");
    assert_eq!(mods.take_loot_edits().map(|e| e.len()), Some(1));
    // A trap stops the mod: its edits and attribute ownership go.
    assert_eq!(mods.attribute_owners(), [ID]);
    assert!(mods.server_command(&player(), "api50 trap"));
    assert!(!mods.is_running());
    assert_eq!(mods.take_loot_edits(), Some(vec![]));
    assert!(mods.attribute_owners().is_empty());
    assert!(!mods.wants_attributes());
}

#[test]
fn api50_loot_calls_are_capped_per_tick() {
    let mut mods = setup(1);
    run(&mut mods, "loot-cap");
}

#[test]
fn api50_attribute_reads_and_prefixed_modifier_writes() {
    let mut mods = setup(1);
    assert!(mods.wants_attributes());
    let out = run(&mut mods, "attributes");
    let writes: Vec<_> = out
        .into_iter()
        .filter_map(|o| match o {
            Output::AttributeModifier {
                mob,
                attribute,
                id,
                change,
            } => Some((mob, attribute, id, change)),
            _ => None,
        })
        .collect();
    assert_eq!(
        writes,
        [
            (
                7,
                "max_health".into(),
                format!("{ID}:boost"),
                Some((0.5, AttributeOperation::AddMultipliedBase))
            ),
            (7, "max_health".into(), format!("{ID}:m0"), None),
        ]
    );
}
