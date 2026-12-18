//! API 77: custom entity classes and arbitrary per-tick AI goals.
//! Legacy server worlds never mention this interface; the callback export is
//! optional and resolved by name, so older components keep instantiating.
use super::*;

mod bindings {
    wasmtime::component::bindgen!({
        path: "../horizon-mod-sdk/wit",
        world: "entity-ai-host",
        additional_derives: [PartialEq],
    });
}
use bindings::exports::horizon::mods::entity_ai_events::{Mob as AiMob, Rider as AiRider};
use bindings::horizon::mods::entity_ai;

pub use bindings::horizon::mods::entity_ai::{EntityClass, Goal};

/// At most this many classes per mod, goals per class, and goal callbacks per
/// mod per tick.
pub const ENTITY_AI_CLASSES: usize = 32;
pub const ENTITY_AI_GOALS: usize = 16;
pub const ENTITY_AI_CALLS: usize = 32;

const CATEGORIES: [&str; 8] = [
    "creature",
    "monster",
    "ambient",
    "axolotls",
    "underground_water_creature",
    "water_creature",
    "water_ambient",
    "misc",
];

fn class_name_ok(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

fn check_class(c: &EntityClass) -> Result<(), String> {
    if !class_name_ok(&c.name) {
        return Err("class name must be 1..=64 lowercase letters, digits, _ or -".into());
    }
    if !resource_id(&c.template) {
        return Err("class template must be a resource id".into());
    }
    if !(0.0625..=16.0).contains(&c.width)
        || !c.width.is_finite()
        || !(0.0625..=16.0).contains(&c.height)
        || !c.height.is_finite()
        || !c.eye_height.is_finite()
        || !(0.0..=c.height).contains(&c.eye_height)
    {
        return Err(
            "class size must be finite, width/height 0.0625..=16 and eye-height 0..=height".into(),
        );
    }
    if !CATEGORIES.contains(&c.category.as_str()) {
        return Err("class category is not a vanilla entity category".into());
    }
    if !(1.0..=1024.0).contains(&c.max_health) || !c.max_health.is_finite() {
        return Err("class max-health must be 1..=1024".into());
    }
    if !(0.0..=4.0).contains(&c.movement_speed) || !c.movement_speed.is_finite() {
        return Err("class movement-speed must be 0..=4".into());
    }
    if !(0.0..=1024.0).contains(&c.attack_damage) || !c.attack_damage.is_finite() {
        return Err("class attack-damage must be 0..=1024".into());
    }
    if !(1.0..=128.0).contains(&c.follow_range) || !c.follow_range.is_finite() {
        return Err("class follow-range must be 1..=128".into());
    }
    Ok(())
}

fn check_goals(goals: &[Goal]) -> Result<(), String> {
    if goals.len() > ENTITY_AI_GOALS {
        return Err(format!("at most {ENTITY_AI_GOALS} goals per class"));
    }
    let mut seen = std::collections::HashSet::new();
    for g in goals {
        if !class_name_ok(&g.name) {
            return Err("goal name must be 1..=64 lowercase letters, digits, _ or -".into());
        }
        if g.priority > 10 {
            return Err("goal priority must be 0..=10".into());
        }
        if g.flag_bits & !0x0f != 0 {
            return Err("goal flags must use only bits 0..=3".into());
        }
        if !seen.insert(g.name.as_str()) {
            return Err(format!("duplicate goal {}", g.name));
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(super) struct Class {
    pub def: EntityClass,
    pub goals: Vec<Goal>,
}

pub(super) struct EntityAiState {
    pub allowed: bool,
    pub classes: Vec<Class>,
    pub active: HashMap<(u32, String, String), bool>,
    pub calls: (Option<u64>, usize),
}

impl EntityAiState {
    pub fn new(allowed: bool) -> Self {
        Self {
            allowed,
            classes: Vec::new(),
            active: HashMap::new(),
            calls: (None, 0),
        }
    }
    pub fn owns(&self, mod_id: &str, kind: &str) -> bool {
        self.classes
            .iter()
            .any(|c| format!("{mod_id}:{}", c.def.name) == kind)
    }
}

#[derive(Default)]
pub(super) struct Callbacks {
    pub goal_tick: Option<TypedFunc<(AiMob, String, bool), (bool,)>>,
}

fn ai_mob(e: &ModEntity) -> AiMob {
    AiMob {
        id: e.id,
        kind: e.kind.clone(),
        dimension: e.dimension.clone(),
        x: e.x,
        y: e.y,
        z: e.z,
        yaw: e.yaw,
        health: e.health,
        max_health: e.max_health,
        on_ground: e.on_ground,
        target: e.target,
        target_player: e.target_player,
        scale: e.scale,
        data: e.data.clone(),
        age: e.age,
        animation: e.animation.clone(),
        texture: e.texture.clone(),
        rider: e.rider.as_ref().map(|r| AiRider {
            player: r.player.clone(),
            forward: r.forward,
            strafe: r.strafe,
            jumping: r.jumping,
            sprinting: r.sprinting,
            yaw: r.yaw,
            pitch: r.pitch,
        }),
    }
}

impl Callbacks {
    pub(super) fn new(
        store: &mut Store<State>,
        instance: &Instance,
        m: &Manifest,
        server: bool,
    ) -> Self {
        if !server || !m.capabilities.contains(&crate::Capability::EntityAi) {
            return Self::default();
        }
        let goal_tick = instance
            .get_export_index(&mut *store, None, "horizon:mods/entity-ai-events@0.1.0")
            .and_then(|interface| {
                instance.get_export_index(&mut *store, Some(&interface), "goal-tick")
            })
            .and_then(|index| instance.get_typed_func(&mut *store, index).ok());
        Self { goal_tick }
    }
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    entity_ai::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl entity_ai::Host for State {
    fn register_class(&mut self, class: EntityClass) -> Result<(), String> {
        if !self.server || !self.entity_ai.allowed {
            return Err("entity-ai needs capability entity-ai".into());
        }
        check_class(&class)?;
        let own_kind = format!("{}:{}", self.id, class.name);
        if class.template == own_kind {
            return Err("a class cannot use itself as its template".into());
        }
        let template_known = self.snapshot.entity_templates.is_empty()
            || self.snapshot.entity_templates.contains(&class.template)
            || self
                .entity_ai
                .classes
                .iter()
                .any(|c| format!("{}:{}", self.id, c.def.name) == class.template);
        if !template_known {
            return Err(format!("unknown template mob {}", class.template));
        }
        if let Some(existing) = self
            .entity_ai
            .classes
            .iter_mut()
            .find(|c| c.def.name == class.name)
        {
            existing.def = class.clone();
            let name = class.name.clone();
            self.entity_ai.active.retain(|(_, c, _), _| c != &name);
        } else {
            if self.entity_ai.classes.len() >= ENTITY_AI_CLASSES {
                return Err(format!("at most {ENTITY_AI_CLASSES} classes per mod"));
            }
            self.entity_ai.classes.push(Class {
                def: class.clone(),
                goals: Vec::new(),
            });
        }
        self.out.push(Output::EntityClass {
            mod_id: self.id.clone(),
            class,
        });
        Ok(())
    }

    fn remove_class(&mut self, name: String) -> Result<(), String> {
        if !self.server || !self.entity_ai.allowed {
            return Err("entity-ai needs capability entity-ai".into());
        }
        let Some(index) = self
            .entity_ai
            .classes
            .iter()
            .position(|c| c.def.name == name)
        else {
            return Err(format!("no class {name}"));
        };
        self.entity_ai.classes.remove(index);
        self.entity_ai.active.retain(|(_, c, _), _| c != &name);
        self.out.push(Output::EntityClassRemoved {
            mod_id: self.id.clone(),
            name,
        });
        Ok(())
    }

    fn set_goals(&mut self, class: String, goals: Vec<Goal>) -> Result<(), String> {
        if !self.server || !self.entity_ai.allowed {
            return Err("entity-ai needs capability entity-ai".into());
        }
        check_goals(&goals)?;
        let entry = self
            .entity_ai
            .classes
            .iter_mut()
            .find(|c| c.def.name == class)
            .ok_or_else(|| format!("no class {class}"))?;
        entry.goals = goals;
        let names: std::collections::HashSet<String> =
            entry.goals.iter().map(|g| g.name.clone()).collect();
        self.entity_ai
            .active
            .retain(|(_, c, g), _| c != &class || names.contains(g));
        Ok(())
    }

    fn goals(&mut self, class: String) -> Result<Vec<Goal>, String> {
        if !self.server || !self.entity_ai.allowed {
            return Err("entity-ai needs capability entity-ai".into());
        }
        self.entity_ai
            .classes
            .iter()
            .find(|c| c.def.name == class)
            .map(|c| c.goals.clone())
            .ok_or_else(|| format!("no class {class}"))
    }

    fn classes(&mut self) -> Vec<String> {
        if !self.server || !self.entity_ai.allowed {
            return Vec::new();
        }
        self.entity_ai
            .classes
            .iter()
            .map(|c| c.def.name.clone())
            .collect()
    }
}

impl Mods {
    /// API 77: run each capable server mod's goals for the loaded mobs of its
    /// custom classes. Ordered by priority; goals sharing a flag bit do not
    /// run together. At most 32 guest calls per mod per tick; a trap discards
    /// that callback's output and stops only that mod.
    pub(super) fn run_entity_ai_goals(&mut self) {
        let tick = self.snapshot.tick;
        let entities = self.snapshot.entities.clone();
        for i in 0..self.entries.len() {
            let (mod_id, classes, mut active, mut used, callback) =
                match self.entries[i].run.as_ref() {
                    Some(r) => {
                        let d = r.store.data();
                        if !d.entity_ai.allowed || d.entity_ai.classes.is_empty() {
                            continue;
                        }
                        let Some(callback) = r.entity_ai.goal_tick else {
                            continue;
                        };
                        (
                            d.id.clone(),
                            d.entity_ai.classes.clone(),
                            d.entity_ai.active.clone(),
                            if d.entity_ai.calls.0 == Some(tick) {
                                d.entity_ai.calls.1
                            } else {
                                0
                            },
                            callback,
                        )
                    }
                    None => continue,
                };
            let live: std::collections::HashSet<u32> = entities.iter().map(|e| e.id).collect();
            active.retain(|(id, _, _), _| live.contains(id));
            let mut stopped = false;
            for e in entities.iter() {
                let Some(class) = classes
                    .iter()
                    .find(|c| format!("{mod_id}:{}", c.def.name) == e.kind)
                else {
                    continue;
                };
                let mut goals = class.goals.clone();
                goals.sort_by(|a, b| {
                    a.priority
                        .cmp(&b.priority)
                        .then_with(|| a.name.cmp(&b.name))
                });
                let mut locked = 0u8;
                for g in goals {
                    if used >= ENTITY_AI_CALLS {
                        break;
                    }
                    let key = (e.id, class.def.name.clone(), g.name.clone());
                    let previous = active.get(&key).copied().unwrap_or(false);
                    if g.flag_bits & locked != 0 {
                        active.insert(key, false);
                        continue;
                    }
                    used += 1;
                    let outcome = self
                        .call(i, FUEL_EVENT, |run| {
                            let (keep,) = callback
                                .call(&mut run.store, (ai_mob(e), g.name.clone(), previous))?;
                            Ok(Some(keep))
                        })
                        .flatten();
                    match outcome {
                        Some(keep) => {
                            active.insert(key, keep);
                            if keep {
                                locked |= g.flag_bits;
                            }
                        }
                        None => {
                            stopped = true;
                            break;
                        }
                    }
                }
                if stopped {
                    break;
                }
            }
            if let Some(run) = self.entries[i].run.as_mut() {
                let data = run.store.data_mut();
                data.entity_ai.active = active;
                data.entity_ai.calls = (Some(tick), used);
            }
        }
    }
}
