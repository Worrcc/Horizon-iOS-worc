//! API 47: checked synchronous calls into the server's existing advancement code.
use super::*;
use server_bindings::horizon::mods::advancements;

pub use advancements::ProgressEntry as AdvancementProgress;
pub const API47_CALLS: usize = 64;
pub const API47_PAGE_SIZE: u32 = 128;

#[derive(Clone, Debug)]
pub enum AdvancementOperation {
    Award { id: String, criterion: String },
    Revoke { id: String, criterion: String },
    Has { id: String },
    List { offset: u32, limit: u32 },
}
#[derive(Clone, Debug)]
pub struct AdvancementRequest {
    pub player: String,
    pub operation: AdvancementOperation,
}
#[derive(Debug)]
pub enum AdvancementReply {
    Changed(bool),
    Progress(Vec<AdvancementProgress>),
}

pub(super) fn page_limit(limit: u32) -> Result<(), String> {
    if (1..=API47_PAGE_SIZE).contains(&limit) {
        Ok(())
    } else {
        Err("page limit must be 1..128".into())
    }
}
pub(super) fn criterion_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
        Err("criterion must be 1..256 bytes without controls".into())
    } else {
        Ok(())
    }
}
impl Mods {
    pub fn wants_advancements(&self) -> bool {
        self.entries.iter().any(|e| {
            e.status == Status::Running
                && e.manifest
                    .as_ref()
                    .is_some_and(|m| m.capabilities.contains(&crate::Capability::Advancements))
        })
    }
}
impl State {
    pub(super) fn api47_call(&mut self, advancements: bool) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        let budget = if advancements {
            &mut self.advancement_budget
        } else {
            &mut self.registry_budget
        };
        if !channel_host::allowance(budget, self.snapshot.tick, API47_CALLS) {
            return Err("at most 64 calls per interface per mod per tick".into());
        }
        Ok(())
    }
    fn advancement_request(
        &mut self,
        player: String,
        operation: AdvancementOperation,
    ) -> Result<AdvancementReply, String> {
        self.api47_call(true)?;
        if player.len() != 36
            || !player.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
        {
            return Err("player must be a hyphenated UUID".into());
        }
        if !self.snapshot.players.iter().any(|p| p.id == player) {
            return Err("player is not online".into());
        }
        match &operation {
            AdvancementOperation::Award { id, criterion }
            | AdvancementOperation::Revoke { id, criterion } => {
                if !resource_id(id) {
                    return Err("invalid advancement id".into());
                }
                criterion_name(criterion)?;
            }
            AdvancementOperation::Has { id } if !resource_id(id) => {
                return Err("invalid advancement id".into());
            }
            AdvancementOperation::List { limit, .. } => page_limit(*limit)?,
            _ => (),
        }
        match self.server_request(ServerRequest::Advancement(AdvancementRequest {
            player,
            operation,
        }))? {
            ServerReply::Advancement(reply) => Ok(reply),
            _ => Err("unexpected advancement reply".into()),
        }
    }
    fn advancement_bool(
        &mut self,
        player: String,
        operation: AdvancementOperation,
    ) -> Result<bool, String> {
        match self.advancement_request(player, operation)? {
            AdvancementReply::Changed(value) => Ok(value),
            _ => Err("unexpected advancement reply".into()),
        }
    }
}

impl advancements::Host for State {
    fn award_criterion(
        &mut self,
        player: String,
        id: String,
        criterion: String,
    ) -> Result<bool, String> {
        self.advancement_bool(player, AdvancementOperation::Award { id, criterion })
    }
    fn revoke_criterion(
        &mut self,
        player: String,
        id: String,
        criterion: String,
    ) -> Result<bool, String> {
        self.advancement_bool(player, AdvancementOperation::Revoke { id, criterion })
    }
    fn has_advancement(&mut self, player: String, id: String) -> Result<bool, String> {
        self.advancement_bool(player, AdvancementOperation::Has { id })
    }
    fn list_progress(
        &mut self,
        player: String,
        offset: u32,
        limit: u32,
    ) -> Result<Vec<AdvancementProgress>, String> {
        match self.advancement_request(player, AdvancementOperation::List { offset, limit })? {
            AdvancementReply::Progress(progress) => Ok(progress),
            _ => Err("unexpected advancement reply".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn api47_validators_and_call_caps() {
        assert!(page_limit(0).is_err());
        assert!(page_limit(128).is_ok());
        assert!(page_limit(129).is_err());
        assert!(criterion_name("").is_err());
        assert!(criterion_name("a\n").is_err());
        assert!(criterion_name(&"é".repeat(128)).is_ok());
        assert!(criterion_name(&"é".repeat(129)).is_err());
        let mut state = super::super::entity_tests::state();
        state.server = true;
        for tick in [0, 1] {
            state.snapshot = Arc::new(Snapshot {
                tick,
                ..Default::default()
            });
            for _ in 0..API47_CALLS {
                assert!(state.api47_call(true).is_ok());
                assert!(state.api47_call(false).is_ok());
            }
            assert!(state.api47_call(true).is_err());
            assert!(state.api47_call(false).is_err());
        }
        state.server = false;
        assert_eq!(state.api47_call(true).unwrap_err(), "server only");
    }
}
