//! API 47: use the same player context and award/revoke paths as commands.
use horizon_client::advancements::Tree;

fn advancement_index(tree: &Tree, id: &str, criterion: Option<&str>) -> Result<usize, String> {
    let index = *tree.by_id.get(id).ok_or("unknown advancement id")?;
    if criterion.is_some_and(|name| !tree.list[index].criteria.iter().any(|c| c.name == name)) {
        return Err("unknown advancement criterion".into());
    }
    Ok(index)
}

#[cfg(feature = "mods")]
impl super::Game<'_> {
    pub(super) fn wasm_advancement(
        &mut self,
        request: horizon_mods::AdvancementRequest,
        host: Option<&mut super::lan::LanHost>,
    ) -> Result<horizon_mods::AdvancementReply, String> {
        use super::{commands::Target, server_mods::run::uuid_string};
        if self.remote.is_some() || self.world_root.as_os_str().is_empty() {
            return Err("server world unavailable".into());
        }
        let acting = self.lan_acting_uuid.map(uuid_string);
        if acting.as_deref() == Some(&request.player) {
            return self.wasm_advancement_here(request.operation);
        }
        if self.lan_acting.is_some() {
            return Err("another player's context is active".into());
        }
        let lookup = |host: &super::lan::LanHost| {
            host.hub
                .guests
                .iter()
                .find(|g| g.placed && uuid_string(g.uuid) == request.player)
                .map(|g| (g.conn, super::Dim::from_id(&g.dimension)))
        };
        if let Some(host) = host {
            let (conn, dimension) = lookup(host).ok_or("player is not online")?;
            let back = self.dim;
            self.enter_level(Some(host), dimension)
                .map_err(|e| format!("{e:?}"))?;
            let result = self
                .as_guest_messaged(host, conn, |game| {
                    game.wasm_advancement_here(request.operation)
                })
                .ok_or_else(|| "player unavailable".to_owned())
                .and_then(|r| r);
            self.enter_level(Some(host), back)
                .map_err(|e| format!("{e:?}"))?;
            result
        } else {
            let (conn, _) = self
                .lan
                .as_ref()
                .and_then(lookup)
                .ok_or("player is not online")?;
            self.for_player(Target::Guest(conn), |game| {
                game.wasm_advancement_here(request.operation)
            })
            .ok_or_else(|| "player unavailable".to_owned())?
        }
    }

    fn wasm_advancement_here(
        &mut self,
        operation: horizon_mods::AdvancementOperation,
    ) -> Result<horizon_mods::AdvancementReply, String> {
        use horizon_mods::{
            AdvancementOperation as Op, AdvancementProgress, AdvancementReply as Reply,
        };
        self.load_advancements();
        let tree = self.advancement_tree();
        Ok(match operation {
            Op::Award { id, criterion } => {
                let index = advancement_index(&tree, &id, Some(&criterion))?;
                Reply::Changed(self.grant_advancement(index, Some(&criterion)))
            }
            Op::Revoke { id, criterion } => {
                let index = advancement_index(&tree, &id, Some(&criterion))?;
                Reply::Changed(self.revoke_advancement(index, Some(&criterion)))
            }
            Op::Has { id } => {
                let index = advancement_index(&tree, &id, None)?;
                Reply::Changed(self.adv.progress.done(&tree.list[index]))
            }
            Op::List { offset, limit } => {
                if !(1..=horizon_mods::API47_PAGE_SIZE).contains(&limit) {
                    return Err("page limit must be 1..128".into());
                }
                Reply::Progress(
                    tree.list
                        .iter()
                        .skip(offset as usize)
                        .take(limit as usize)
                        .map(|a| AdvancementProgress {
                            id: a.id.clone(),
                            done: self.adv.progress.done(a),
                        })
                        .collect(),
                )
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::advancements::{Advancement, Criterion, Progress, Rewards};

    #[test]
    fn api47_custom_advancement_lookup_and_progress() {
        let mut tree = Tree::default();
        tree.list.push(Advancement {
            id: "example:custom".into(),
            parent: None,
            display: None,
            criteria: vec![Criterion {
                name: "first".into(),
                trigger: "minecraft:impossible".into(),
                conditions: serde_json::Value::Null.into(),
            }],
            requirements: vec![vec!["first".into()]],
            rewards: Rewards::default(),
        });
        tree.by_id.insert("example:custom".into(), 0);
        assert_eq!(
            advancement_index(&tree, "example:custom", Some("first")),
            Ok(0)
        );
        assert!(advancement_index(&tree, "example:missing", None).is_err());
        assert!(advancement_index(&tree, "example:custom", Some("missing")).is_err());
        let mut progress = Progress::default();
        assert!(!progress.done(&tree.list[0]));
        assert!(progress.grant("example:custom", "first", "2026-12-01 00:00:00 +0000"));
        assert!(progress.done(&tree.list[0]));
        assert!(progress.revoke("example:custom", "first"));
        assert!(!progress.done(&tree.list[0]));
    }
}
