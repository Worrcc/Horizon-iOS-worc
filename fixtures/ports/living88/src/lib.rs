use horizon_mod_sdk::living::{AmountDecision, Decision, LivingConfig};
use horizon_mod_sdk::server::{Args, Player, Registration, ServerMod, players};

struct Fixture;

fn trap() -> bool {
    cfg!(feature = "trap")
}

fn none() -> LivingConfig {
    LivingConfig {
        knockback: false,
        falling: false,
        healing: false,
        breathe: false,
        shield: false,
        totem: false,
        equipment: false,
        mob_effects: false,
        critical: false,
        sweep: false,
        arrows: false,
        projectiles: false,
        target: false,
    }
}

fn all() -> LivingConfig {
    LivingConfig {
        knockback: true,
        falling: true,
        healing: true,
        breathe: true,
        shield: true,
        totem: true,
        equipment: true,
        mob_effects: true,
        critical: true,
        sweep: true,
        arrows: true,
        projectiles: true,
        target: true,
    }
}

/// `all` selects every family, `none` none, and a family name only that one.
fn apply(text: &str) {
    let config = match text.trim() {
        "all" => all(),
        "none" => none(),
        name => {
            let mut config = none();
            match name {
                "knockback" => config.knockback = true,
                "fall" => config.falling = true,
                "heal" => config.healing = true,
                "breathe" => config.breathe = true,
                "shield" => config.shield = true,
                "totem" => config.totem = true,
                "equipment" => config.equipment = true,
                "effects" => config.mob_effects = true,
                "crit" => config.critical = true,
                "sweep" => config.sweep = true,
                "arrows" => config.arrows = true,
                "projectiles" => config.projectiles = true,
                "target" => config.target = true,
                _ => {}
            }
            config
        }
    };
    horizon_mod_sdk::living::subscribe(config);
}

/// The shared veto body: `cancel` vetoes, `replace` rewrites the amount,
/// a trap panics, `quiet` stays silent and everything else observes.
fn veto(kind: &str, what: &str, fields: String) -> Decision {
    if kind == "minecraft:quiet" && !trap() {
        return Decision::Allow;
    }
    if trap() || kind == "minecraft:trap" {
        players::broadcast("trap output");
        panic!("{what} trap");
    }
    players::broadcast(&format!("living88 {what} {fields}"));
    match kind {
        "minecraft:cancel" => Decision::Cancel,
        _ => Decision::Allow,
    }
}

fn amount_step(kind: &str, what: &str, fields: String, replace: f32) -> AmountDecision {
    if kind == "minecraft:quiet" && !trap() {
        return AmountDecision::Allow;
    }
    if trap() || kind == "minecraft:trap" {
        players::broadcast("trap output");
        panic!("{what} trap");
    }
    players::broadcast(&format!("living88 {what} {fields}"));
    match kind {
        "minecraft:cancel" => AmountDecision::Cancel,
        "minecraft:replace" => AmountDecision::Replace(replace),
        _ => AmountDecision::Allow,
    }
}

fn observe(kind: &str, what: &str, fields: String) {
    if kind == "minecraft:quiet" && !trap() {
        return;
    }
    if trap() || kind == "minecraft:trap" {
        players::broadcast("trap output");
        panic!("{what} trap");
    }
    players::broadcast(&format!("living88 {what} {fields}"));
}

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        horizon_mod_sdk::living::subscribe(all());
        Ok((Self, Registration::new().command("living88")))
    }

    fn command(&mut self, _: &Player, _: &str, args: &Args) -> Result<Option<String>, String> {
        let text = args.text().trim().to_owned();
        apply(&text);
        Ok(Some(format!("living88 {text}")))
    }

    fn knockback(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        attacker: Option<i32>,
        strength: f32,
    ) -> Decision {
        veto(
            kind,
            "knockback",
            format!(
                "{dimension} {entity} {kind} {} {strength}",
                attacker.unwrap_or(-1)
            ),
        )
    }

    fn falling(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        distance: f32,
    ) -> AmountDecision {
        amount_step(
            kind,
            "falling",
            format!("{dimension} {entity} {kind} {distance}"),
            0.5,
        )
    }

    fn healing(&mut self, dimension: &str, entity: i32, kind: &str, amount: f32) -> AmountDecision {
        amount_step(
            kind,
            "healing",
            format!("{dimension} {entity} {kind} {amount}"),
            1.0,
        )
    }

    fn breathe(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        air: i32,
        max_air: i32,
        drowning: bool,
    ) {
        observe(
            kind,
            "breathe",
            format!("{dimension} {entity} {kind} {air}/{max_air} {drowning}"),
        )
    }

    fn shield_block(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        attacker: Option<i32>,
        blocked: f32,
    ) -> Decision {
        let decision = veto(
            kind,
            "shield-block",
            format!(
                "{dimension} {entity} {kind} {} {blocked}",
                attacker.unwrap_or(-1)
            ),
        );
        if attacker == Some(88) {
            Decision::Cancel
        } else {
            decision
        }
    }

    fn totem_used(&mut self, dimension: &str, entity: i32, kind: &str, item: &str) {
        observe(
            kind,
            "totem-used",
            format!("{dimension} {entity} {kind} {item}"),
        )
    }

    fn equipment_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        slot: &str,
        previous: &str,
        current: &str,
    ) {
        observe(
            kind,
            "equipment-changed",
            format!("{dimension} {entity} {kind} {slot} {previous}->{current}"),
        )
    }

    fn mob_effect_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        effect: &str,
        added: bool,
    ) {
        observe(
            kind,
            "mob-effect-changed",
            format!("{dimension} {entity} {kind} {effect} {added}"),
        )
    }

    fn critical_hit(
        &mut self,
        dimension: &str,
        attacker: Option<i32>,
        entity: i32,
        kind: &str,
    ) -> Decision {
        veto(
            kind,
            "critical-hit",
            format!("{dimension} {} {entity} {kind}", attacker.unwrap_or(-1)),
        )
    }

    fn sweep_attack(
        &mut self,
        dimension: &str,
        attacker: Option<i32>,
        entity: i32,
        kind: &str,
    ) -> Decision {
        veto(
            kind,
            "sweep-attack",
            format!("{dimension} {} {entity} {kind}", attacker.unwrap_or(-1)),
        )
    }

    fn arrow_nocked(&mut self, player: &str, item: &str) {
        if item == "minecraft:quiet" && !trap() {
            return;
        }
        if trap() || item == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("arrow-nocked trap");
        }
        players::broadcast(&format!("living88 arrow-nocked {player} {item}"));
    }

    fn arrow_loosed(&mut self, player: &str, item: &str, power: f32) {
        if item == "minecraft:quiet" && !trap() {
            return;
        }
        if trap() || item == "minecraft:trap" {
            players::broadcast("trap output");
            panic!("arrow-loosed trap");
        }
        players::broadcast(&format!("living88 arrow-loosed {player} {item} {power}"));
    }

    fn projectile_impact(
        &mut self,
        dimension: &str,
        projectile: i32,
        kind: &str,
        hit_entity: Option<i32>,
        hit_block: Option<(i32, i32, i32)>,
    ) -> Decision {
        let decision = veto(
            kind,
            "projectile-impact",
            format!(
                "{dimension} {projectile} {kind} {} {}",
                hit_entity.unwrap_or(-1),
                hit_block.map_or("-".into(), |(x, y, z)| format!("{x},{y},{z}"))
            ),
        );
        if hit_block == Some((0, 65, 2)) {
            Decision::Cancel
        } else {
            decision
        }
    }

    fn target_changed(
        &mut self,
        dimension: &str,
        entity: i32,
        kind: &str,
        previous: Option<i32>,
        to: Option<i32>,
    ) -> Decision {
        veto(
            kind,
            "target-changed",
            format!(
                "{dimension} {entity} {kind} {} {}",
                previous.unwrap_or(-1),
                to.unwrap_or(-1)
            ),
        )
    }
}

horizon_mod_sdk::export_living_mod!(Fixture);
