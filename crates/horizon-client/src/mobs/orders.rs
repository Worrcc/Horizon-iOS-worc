//! Orders server mods give content mods' mobs (capability `entities`, docs/mods.md): where to
//! walk and look, ahead of the mob's own goals, and which of its own animations it plays.
use super::{
    Mob,
    goals::{Cx, Goal, LOOK, MOVE},
};
use horizon_world::nbt::{Compound, Tag};
use std::{collections::BTreeMap, sync::Arc};

/// The most `set-data` entries a mob keeps.
pub const DATA_ENTRIES: usize = 32;
/// The save's keys: Horizon's own, beside vanilla's.
const DATA: &str = "horizon:data";
const ANIMATION: &str = "horizon:animation";
const TEXTURE: &str = "horizon:texture";

/// A living entity's box touches the hurt-area/strike ball. Looking only at
/// its feet would miss a tall or wide mob whose body is inside the ball.
pub fn area_reaches(center: [f64; 3], radius: f64, feet: [f64; 3], half: f64, height: f64) -> bool {
    let lo = [feet[0] - half, feet[1], feet[2] - half];
    let hi = [feet[0] + half, feet[1] + height, feet[2] + half];
    (0..3)
        .map(|i| (center[i].clamp(lo[i], hi[i]) - center[i]).powi(2))
        .sum::<f64>()
        <= radius * radius
}

/// A mob's standing orders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Orders {
    /// Walk to this point at this multiple of its speed.
    pub walk: Option<([f64; 3], f64)>,
    /// Keep its head turned to this point.
    pub look: Option<[f64; 3]>,
    /// Explicit player target, by UUID; a transient AI order, not saved.
    pub target_player: Option<[i32; 4]>,
    /// The animation an order plays (mobs/geo.rs `animate`), and the age (ticks) it started at:
    /// elapsed ticks are `age.wrapping_sub(start)`, so a start before the age a loaded mob
    /// begins at (0) still counts right.
    pub animation: Option<(Arc<str>, u32)>,
    /// A loaded mod's texture override, saved and sent to players.
    pub texture: Option<Arc<str>>,
    /// Where a server mod seats its rider (`mount`): height above the feet and distance
    /// ahead of the middle along the body's yaw. Not saved: riders get off at a save.
    pub seat: Option<(f32, f32)>,
    /// What server mods stored on the mob (`set-data`, `spawn`): kept in its save.
    pub data: BTreeMap<String, String>,
}

/// Writes the mob's data and ordered animation into its save, or takes them out.
pub fn write_nbt(m: &Mob, map: &mut Compound) {
    map.remove(&DATA.into());
    map.remove(&ANIMATION.into());
    map.remove(&TEXTURE.into());
    if let Some(texture) = &m.orders.texture {
        map.insert(TEXTURE.into(), Tag::String((&**texture).into()));
    }
    if !m.orders.data.is_empty() {
        let data = m.orders.data.iter();
        let data = data.map(|(k, v)| (k.as_str(), Tag::String(v.as_str().into())));
        map.insert(DATA.into(), Tag::compound(data));
    }
    if let Some((name, start)) = &m.orders.animation {
        let ticks = m.age.wrapping_sub(*start).min(i32::MAX as u32) as i32;
        let animation = [
            ("name", Tag::String((&**name).into())),
            ("ticks", Tag::Int(ticks)),
        ];
        map.insert(ANIMATION.into(), Tag::compound(animation));
    }
}

/// Reads what [`write_nbt`] saved: the animation goes on where it was.
pub fn read_nbt(m: &mut Mob, tag: &Tag) {
    if let Some(Tag::String(texture)) = tag.get(TEXTURE) {
        m.orders.texture = Some(Arc::from(texture.to_string_lossy()));
    }
    if let Some(Tag::Compound(data)) = tag.get(DATA) {
        let strings = data.iter().filter_map(|(k, v)| match v {
            Tag::String(s) => Some((k.to_string_lossy(), s.to_string_lossy())),
            _ => None,
        });
        m.orders.data = strings.take(DATA_ENTRIES).collect();
    }
    if let Some(a) = tag.get(ANIMATION)
        && let Some(Tag::String(name)) = a.get("name")
    {
        let ticks = match a.get("ticks") {
            Some(Tag::Int(t)) => (*t).max(0) as u32,
            _ => 0,
        };
        let start = m.age.wrapping_sub(ticks);
        m.orders.animation = Some((Arc::from(name.to_string_lossy()), start));
    }
}

/// API 50: one server mod's modifiers on one mob, at most (`entity-attributes`).
pub const MOD_MODIFIERS: usize = 16;
/// API 50: a checked server mod's modifier `<mod id>:<id>` added (`Some`) or removed.
pub fn mod_modifier(
    m: &mut Mob,
    name: &str,
    id: String,
    change: Option<(f64, super::finalize::Op)>,
) {
    use super::finalize::{self, Attr};
    let Some(a) = Attr::from_name(name) else {
        return;
    };
    match change {
        Some((amount, op)) => {
            // The host's per-mob cap sees one hook; this one holds across a tick's hooks.
            let prefix = id.split_once(':').map_or("", |p| p.0).to_owned() + ":";
            let mods = m
                .extra
                .attributes
                .as_ref()
                .map_or(&[][..], |s| &s.modifiers);
            let own = mods.iter().filter(|x| x.id.starts_with(&prefix)).count();
            if !finalize::has_modifier(m, a, &id) && own >= MOD_MODIFIERS {
                return;
            }
            finalize::add_modifier(m, a, id, amount, op)
        }
        None => finalize::remove_modifier(m, a, &id),
    }
    m.health = m.health.min(finalize::max_health(m));
}

/// API 50: a stopped server mod's modifiers (ids in its namespace) leave the mob.
pub fn strip_mod_modifiers(m: &mut Mob, mod_id: &str) {
    let prefix = format!("{mod_id}:");
    let gone: Vec<_> = (m.extra.attributes.iter())
        .flat_map(|s| &s.modifiers)
        .filter(|x| x.id.starts_with(&prefix))
        .map(|x| (x.attr, x.id.to_string()))
        .collect();
    for (a, id) in &gone {
        super::finalize::remove_modifier(m, *a, id);
    }
    if !gone.is_empty() {
        m.health = m.health.min(super::finalize::max_health(m));
    }
}

/// A checked server-mod attribute order, through the mob's normal attribute instances.
pub fn attribute(m: &mut Mob, name: &str, value: f64) {
    use super::finalize::{self, Attr};
    let Some(a) = Attr::from_name(name) else {
        return;
    };
    finalize::set_base(m, a, value);
    if a == Attr::MaxHealth {
        m.health = m.health.min(finalize::max_health(m));
    }
}

/// The priority of [`Obey`]: ahead of every vanilla goal (0 is the first vanilla uses).
pub const PRIORITY: i32 = -1;

/// Carries out walk and look orders while there are any; the mob's own goals that move or
/// look wait meanwhile. Registered on every content mod's mob (`ai::register`).
#[derive(Clone, Debug, Default)]
pub struct Obey {
    /// The point its path leads to now, and the speed it was ordered at.
    heading: Option<([f64; 3], f64)>,
}
impl Goal for Obey {
    fn flags(&self) -> u8 {
        MOVE | LOOK
    }
    fn can_use(&mut self, m: &mut Mob, _: &mut Cx) -> bool {
        m.orders.walk.is_some() || m.orders.look.is_some()
    }
    fn every_tick(&self) -> bool {
        true
    }
    fn start(&mut self, _: &mut Mob, _: &mut Cx) {
        self.heading = None;
    }
    fn stop(&mut self, m: &mut Mob, _: &mut Cx) {
        if self.heading.take().is_some() {
            m.ai.nav.stop();
        }
    }
    fn tick(&mut self, m: &mut Mob, cx: &mut Cx) {
        match m.orders.walk {
            Some(walk) if self.heading != Some(walk) => {
                self.heading = Some(walk);
                let (to, speed) = walk;
                if !m.nav_move_to(cx.w, to, speed) {
                    // No path: the order is spent.
                    m.orders.walk = None;
                }
            }
            Some(_) if m.ai.nav.is_done() => {
                m.orders.walk = None;
                self.heading = None;
            }
            Some(_) => {}
            None if self.heading.take().is_some() => m.ai.nav.stop(),
            None => {}
        }
        if let Some(at) = m.orders.look {
            m.look_at(at);
        } else if let Some((to, _)) = self.heading {
            m.look_at([to[0], m.position.y + m.eye_height(), to[2]]);
        }
    }
    fn box_clone(&self) -> Box<dyn Goal> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strike_ball_reaches_living_boxes_at_edges_and_above_feet() {
        assert!(area_reaches(
            [0.0, 65.0, 0.0],
            1.0,
            [1.3, 64.0, 0.0],
            0.3,
            1.8
        ));
        assert!(!area_reaches(
            [0.0, 65.0, 0.0],
            1.0,
            [1.301, 64.0, 0.0],
            0.3,
            1.8
        ));
        assert!(area_reaches(
            [0.0, 66.8, 0.0],
            1.0,
            [0.0, 64.0, 0.0],
            0.3,
            1.8
        ));
        assert!(!area_reaches(
            [0.0, 66.801, 0.0],
            1.0,
            [0.0, 64.0, 0.0],
            0.3,
            1.8
        ));
        assert!(area_reaches(
            [0.0, 65.0, 0.0],
            0.0,
            [0.0, 64.0, 0.0],
            0.3,
            1.8
        ));
    }
}
