//! Villager professions registered by server mods, beside vanilla's fifteen.
//!
//! A mob keeps its profession in a `u8`: vanilla's indexes into
//! `render::PROFESSIONS` first, then one code for each other profession id
//! this process has met, never reused. Saves hold the id, not the code, so a
//! villager keeps its profession while its mod is away. The network and the
//! renderer know vanilla's only: there a custom profession is `none`.
use super::{render::PROFESSIONS, villager::job_site_profession};
use std::sync::{
    PoisonError, RwLock, RwLockReadGuard,
    atomic::{AtomicU64, Ordering},
};

const FIRST: usize = PROFESSIONS.len();
/// Codes left for custom professions.
const CODES: usize = u8::MAX as usize + 1 - FIRST;
/// Codes an unknown id read from a save may take, so that no save can use up
/// those the running mods need.
const SAVED_CODES: usize = CODES / 2;

/// A custom profession as a mod registers it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Role {
    pub id: String,
    /// What the villager is called, as literal text.
    pub name: String,
    /// Its job site block, or empty: then no villager takes it up by itself.
    pub work_block: String,
    /// Only villagers of this biome's type take it up; empty for all.
    pub biome: String,
}

struct Active {
    code: u8,
    /// The `Poi::Job` its work block is: vanilla's profession for one of
    /// vanilla's job sites, else the first role's with that block.
    site: Option<u8>,
    /// `VillagerType.byBiome` of its biome.
    kind: Option<u8>,
    role: Role,
}
struct Roles {
    /// Every id met, by code.
    ids: Vec<String>,
    /// The registered roles, in id order.
    active: Vec<Active>,
}
static ROLES: RwLock<Roles> = RwLock::new(Roles {
    ids: Vec::new(),
    active: Vec::new(),
});
/// Counts the changes of the registered roles; 0 before there were any.
static EPOCH: AtomicU64 = AtomicU64::new(0);

fn roles() -> RwLockReadGuard<'static, Roles> {
    ROLES.read().unwrap_or_else(PoisonError::into_inner)
}
impl Roles {
    fn code(&mut self, id: &str, limit: usize) -> Option<u8> {
        let i = match self.ids.iter().position(|known| known == id) {
            Some(i) => i,
            None if self.ids.len() < limit => {
                self.ids.push(id.to_owned());
                self.ids.len() - 1
            }
            None => return None,
        };
        Some((FIRST + i) as u8)
    }
    fn active(&self, code: u8) -> Option<&Active> {
        self.active.iter().find(|a| a.code == code)
    }
}

/// Changes whenever the registered roles, and so the job site blocks, do.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}
/// Replaces every registered role.
pub fn set(mut registered: Vec<Role>) {
    let mut roles = ROLES.write().unwrap_or_else(PoisonError::into_inner);
    registered.sort_by(|a, b| a.id.cmp(&b.id));
    if registered.iter().eq(roles.active.iter().map(|a| &a.role)) {
        return;
    }
    let mut active: Vec<Active> = Vec::new();
    for role in registered {
        let Some(code) = roles.code(&role.id, CODES) else {
            log::warn!("no villager profession code is left for {}", role.id);
            continue;
        };
        let site = (!role.work_block.is_empty()).then(|| {
            job_site_profession(&role.work_block)
                .or_else(|| {
                    let same = active.iter().find(|a| a.role.work_block == role.work_block);
                    same.and_then(|a| a.site)
                })
                .unwrap_or(code)
        });
        let kind = (!role.biome.is_empty()).then(|| super::finalize::villager_type(&role.biome));
        active.push(Active {
            code,
            site,
            kind,
            role,
        });
    }
    roles.active = active;
    EPOCH.fetch_add(1, Ordering::Release);
}

/// The vanilla profession a client shows for `code`: `none` for a custom one.
pub fn vanilla_name(code: u8) -> &'static str {
    PROFESSIONS.get(code as usize).copied().unwrap_or("none")
}
/// The profession id of `code`, as saves write it.
pub fn id(code: u8) -> String {
    match (code as usize).checked_sub(FIRST) {
        Some(i) => roles().ids.get(i).cloned(),
        None => None,
    }
    .unwrap_or_else(|| format!("minecraft:{}", vanilla_name(code)))
}
/// The code of a saved profession id: a custom one's whether or not its mod
/// runs, and `none`'s for an id that is neither that nor vanilla's.
pub fn code(id: &str) -> u8 {
    match horizon_world::datafix::identifier(id) {
        Some((namespace, path)) if namespace == "minecraft" => {
            PROFESSIONS.iter().position(|p| *p == path).unwrap_or(0) as u8
        }
        Some((namespace, path)) => ROLES
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .code(&format!("{namespace}:{path}"), SAVED_CODES)
            .unwrap_or(super::villager::NONE),
        None => super::villager::NONE,
    }
}
/// The name a registered role gives its villagers, by profession id.
pub fn name(id: &str) -> Option<String> {
    let roles = roles();
    let role = roles.active.iter().find(|a| a.role.id == id)?;
    Some(role.role.name.clone())
}

/// The `Poi::Job` that is `profession`'s job site.
pub fn site(profession: u8) -> Option<u8> {
    if (profession as usize) < FIRST {
        return Some(profession);
    }
    roles().active(profession)?.site
}
/// The `Poi::Job` of a block that only custom roles work at.
pub fn block_site(block: &str) -> Option<u8> {
    if epoch() == 0 {
        return None;
    }
    let roles = roles();
    let role = roles.active.iter().find(|a| a.role.work_block == block)?;
    role.site
}
/// The profession an unemployed villager of type `kind` takes up at a job
/// site: the first registered role that wants it, else vanilla's.
pub fn profession_at(site: u8, kind: u8) -> Option<u8> {
    let vanilla = ((site as usize) < FIRST).then_some(site);
    if epoch() == 0 {
        return vanilla;
    }
    let roles = roles();
    let role = roles
        .active
        .iter()
        .find(|a| a.site == Some(site) && a.kind.is_none_or(|k| k == kind));
    role.map(|a| a.code).or(vanilla)
}
/// Whether `ResetProfession` leaves `profession` alone: a custom one with no
/// job site to lose, or whose mod is away.
pub fn keeps_without_site(profession: u8) -> bool {
    profession as usize >= FIRST && site(profession).is_none()
}

/// The roles are the process's: tests that register some take turns.
#[cfg(test)]
pub(crate) static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, work_block: &str, biome: &str) -> Role {
        Role {
            id: id.into(),
            name: format!("The {id}"),
            work_block: work_block.into(),
            biome: biome.into(),
        }
    }

    #[test]
    fn roles_share_job_sites_by_biome_and_leave_vanilla_the_rest() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        set(vec![
            role("roletest:b_any", "minecraft:target", ""),
            role("roletest:a_desert", "minecraft:target", "minecraft:desert"),
            role("roletest:c_farm", "minecraft:composter", "minecraft:taiga"),
            role("roletest:d_idle", "", ""),
        ]);
        let of = |id| code(id);
        let site_of_target = block_site("minecraft:target").unwrap();
        assert_eq!(site(of("roletest:a_desert")), Some(site_of_target));
        assert_eq!(site(of("roletest:b_any")), Some(site_of_target));
        let (plains, desert, taiga) = (0, 1, 6);
        assert_eq!(
            profession_at(site_of_target, desert),
            Some(of("roletest:a_desert"))
        );
        assert_eq!(
            profession_at(site_of_target, plains),
            Some(of("roletest:b_any"))
        );
        // The composter stays a farmer's outside the taiga.
        assert_eq!(profession_at(5, taiga), Some(of("roletest:c_farm")));
        assert_eq!(profession_at(5, plains), Some(5));
        assert!(keeps_without_site(of("roletest:d_idle")));
        assert!(!keeps_without_site(of("roletest:b_any")));
        assert!(!keeps_without_site(5));

        // Without its mod a role keeps its id and code but has no job site.
        let (gone, before) = (of("roletest:b_any"), epoch());
        set(Vec::new());
        assert_ne!(epoch(), before);
        assert_eq!(id(gone), "roletest:b_any");
        assert_eq!(code("roletest:b_any"), gone);
        assert_eq!((site(gone), name("roletest:b_any")), (None, None));
        assert_eq!(block_site("minecraft:target"), None);
        assert_eq!(profession_at(5, taiga), Some(5));
    }

    #[test]
    fn profession_ids_round_trip_and_bad_ones_are_none() {
        for (i, name) in PROFESSIONS.iter().enumerate() {
            assert_eq!(code(&format!("minecraft:{name}")), i as u8);
            assert_eq!(code(name), i as u8);
            assert_eq!(id(i as u8), format!("minecraft:{name}"));
        }
        for bad in ["minecraft:baker", "baker", "Bad Id:x", ""] {
            assert_eq!(code(bad), 0, "{bad:?}");
        }
        assert_eq!(vanilla_name(u8::MAX), "none");
    }
}
