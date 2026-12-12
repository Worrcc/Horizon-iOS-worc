use horizon_mod_sdk::server::{
    CommandDecision as C, DamageDecision as D, DeathStack, Decision, EventConfig, Player, players,
    server_hooks,
};

pub fn enable(family: &str) {
    server_hooks::set_event_hooks(EventConfig {
        player_damage: family == "damage" || family == "all",
        command_executing: family == "command" || family == "all",
        item_dropped: family == "drop" || family == "all",
        entity_died: family == "death" || family == "all",
        ..Default::default()
    });
}
fn fault(value: &str) {
    if value == "test:trap" {
        panic!("events48 trap");
    }
    if value == "test:spin" {
        loop {
            core::hint::spin_loop();
        }
    }
}
pub fn damage(player: &Player, attacker: Option<i32>, amount: f32, source: &str) -> D {
    fault(source);
    players::tell(
        &player.id,
        &format!("damage {attacker:?} {amount} {source}"),
    );
    match source {
        "test:cancel" => D::Cancel,
        "test:replace" => D::Replace(amount / 2.0),
        "test:nan" => D::Replace(f32::NAN),
        "test:infinite" => D::Replace(f32::INFINITY),
        "test:negative" => D::Replace(-1.0),
        _ => D::Allow,
    }
}
pub fn command(player: Option<&Player>, text: &str) -> C {
    fault(text);
    players::broadcast(&format!(
        "command {} {text}",
        player.map_or("console", |p| p.id.as_str())
    ));
    match text {
        "veto" => C::Veto(None),
        "message" => C::Veto(Some("denied".into())),
        "large" => C::Veto(Some("x".repeat(257))),
        "control" => C::Veto(Some("bad\nreply".into())),
        _ => C::Allow,
    }
}
pub fn drop(player: &Player, stack: &DeathStack) -> Decision {
    fault(&stack.item);
    assert_eq!(stack.count, 3);
    assert_eq!(stack.components.as_deref(), Some(&[1, 2, 3][..]));
    players::tell(&player.id, &stack.item);
    if stack.item == "test:cancel" {
        Decision::Cancel
    } else {
        Decision::Allow
    }
}
pub fn death(dimension: &str, id: i32, kind: &str) {
    fault(kind);
    players::broadcast(&format!("death {dimension} {id} {kind}"));
}
