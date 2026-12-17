//! API 62: shared tanks use ordinary block-entity NBT persistence.
use super::Game;
use horizon_client::{containers::BlockEntity, world::World};
use horizon_mods::{FluidChange, FluidKey, FluidStats};
use horizon_world::nbt::{Compound, JavaString, Tag};
use std::collections::HashMap;

pub(super) type FluidSnapshot = HashMap<FluidKey, FluidStats>;
pub(super) fn fluid_of(entity: &BlockEntity) -> Option<FluidStats> {
    let BlockEntity::Mod(m) = entity else {
        return None;
    };
    let Some(tag) = m.nbt.get(&JavaString::from("horizon:fluids")) else {
        return Some(FluidStats {
            fluid: None,
            amount: 0,
            capacity: 0,
        });
    };
    let Tag::Compound(c) = tag else {
        return None;
    };
    let (Some(Tag::Int(amount)), Some(Tag::Int(capacity))) = (
        c.get(&JavaString::from("amount")),
        c.get(&JavaString::from("capacity")),
    ) else {
        return None;
    };
    if *amount < 0 || *capacity < *amount || *capacity > 1_000_000 {
        return None;
    }
    let fluid = match c.get(&JavaString::from("fluid")) {
        None if *amount == 0 => None,
        Some(Tag::String(id)) if *amount > 0 => Some(id.to_string_lossy()),
        _ => return None,
    };
    Some(FluidStats {
        fluid,
        amount: *amount as u32,
        capacity: *capacity as u32,
    })
}
fn fluid_tag(state: FluidStats) -> Tag {
    let mut c = Compound::new();
    c.insert(JavaString::from("amount"), Tag::Int(state.amount as i32));
    c.insert(
        JavaString::from("capacity"),
        Tag::Int(state.capacity as i32),
    );
    if let Some(id) = state.fluid {
        c.insert(
            JavaString::from("fluid"),
            Tag::String(JavaString::from(id.as_str())),
        );
    }
    Tag::Compound(c)
}
impl Game<'_> {
    pub(super) fn mod_fluid_snapshot(&self) -> FluidSnapshot {
        let mut out = HashMap::new();
        let mut add = |dim: &str, world: &World| {
            for (&(x, y, z), entity) in &world.block_entities {
                if world.chunks.contains_key(&(x >> 4, z >> 4))
                    && let Some(state) = fluid_of(entity)
                {
                    out.insert((dim.to_owned(), x, y, z), state);
                }
            }
        };
        add(self.dim.id(), &self.world);
        for (dim, world) in self.levels.all_parked_worlds() {
            add(dim.id(), world);
        }
        out
    }
    pub(super) fn apply_mod_fluid(&mut self, plan: FluidChange) -> Result<(), String> {
        let read = |key: &FluidKey| {
            if key.0 != self.dim.id() || !self.world.chunks.contains_key(&(key.1 >> 4, key.3 >> 4))
            {
                return Err("fluid endpoint unloaded");
            }
            self.world
                .block_entities
                .get(&(key.1, key.2, key.3))
                .and_then(fluid_of)
                .ok_or("fluid store missing or malformed")
        };
        let mut source = read(&plan.from)?;
        let mut target = plan.to.as_ref().map(read).transpose()?;
        plan.apply(&mut source, target.as_mut())?;
        let writes = std::iter::once((plan.from, source)).chain(plan.to.zip(target));
        for (key, state) in writes {
            let pos = (key.1, key.2, key.3);
            if let Some(BlockEntity::Mod(m)) = self.world.block_entities.get_mut(&pos) {
                m.nbt
                    .insert(JavaString::from("horizon:fluids"), fluid_tag(state));
            }
            self.container_changed(pos);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::chunk::block_entity::ModBlockEntity;
    #[test]
    fn fluid_nbt_round_trip_and_corruption_preserves_saved_data() {
        let state = FluidStats {
            fluid: Some("minecraft:water".into()),
            amount: 750,
            capacity: 1000,
        };
        let tag = fluid_tag(state.clone());
        let bytes = horizon_world::nbt::write_network(&tag, Default::default()).unwrap();
        let (restored, used) =
            horizon_world::nbt::read_network(&bytes, Default::default()).unwrap();
        assert_eq!(used, bytes.len());
        let mut m = ModBlockEntity::default();
        m.nbt.insert(JavaString::from("horizon:fluids"), restored);
        let mut entity = BlockEntity::Mod(Box::new(m));
        assert_eq!(fluid_of(&entity), Some(state));
        if let BlockEntity::Mod(m) = &mut entity {
            m.nbt
                .insert(JavaString::from("horizon:fluids"), Tag::Int(-1));
        }
        assert_eq!(fluid_of(&entity), None);
        let BlockEntity::Mod(m) = entity else {
            unreachable!()
        };
        assert_eq!(
            m.nbt.get(&JavaString::from("horizon:fluids")),
            Some(&Tag::Int(-1))
        );
    }
}
