//! API 67: typed packet names on the negotiated channel transport.
use super::*;
mod bindings {
    wasmtime::component::bindgen!({ path: "../horizon-mod-sdk/wit", world: "messaging-host" });
}
use bindings::horizon::mods::messaging;
pub(super) type Field = messaging::PacketField;
pub(super) type Side = messaging::Side;
pub(super) struct PacketDef {
    pub(super) direction: messaging::Side,
    pub(super) fields: Vec<Field>,
}
pub(super) fn action_name_ok(name: &str) -> bool {
    matches!(
        name,
        "player-action" | "interact" | "use-item-on" | "use-item" | "attack"
    )
}

pub(super) fn callback(
    store: &mut Store<State>,
    instance: &Instance,
) -> Option<TypedFunc<(u64, String, Vec<u8>), ()>> {
    let interface =
        instance.get_export_index(&mut *store, None, "horizon:mods/messaging-events@0.1.0")?;
    let function = instance.get_export_index(&mut *store, Some(&interface), "message")?;
    instance.get_typed_func(store, function).ok()
}
pub(super) fn outgoing_callback(
    store: &mut Store<State>,
    instance: &Instance,
) -> Option<TypedFunc<(String,), (bool,)>> {
    let interface =
        instance.get_export_index(&mut *store, None, "horizon:mods/messaging-events@0.1.0")?;
    let function = instance.get_export_index(&mut *store, Some(&interface), "outgoing")?;
    instance.get_typed_func(store, function).ok()
}

pub(super) fn add_to_linker(linker: &mut Linker<State>) -> wasmtime::Result<()> {
    messaging::add_to_linker::<State, HasSelf<State>>(linker, |s| s)
}

impl messaging::Host for State {
    fn define_packet(
        &mut self,
        name: String,
        direction: messaging::Side,
        fields: Vec<messaging::PacketField>,
    ) -> Result<(), String> {
        if !channel_host::name_ok(&name) || fields.len() > 32 {
            return Err("invalid packet name or more than 32 fields".into());
        }
        if fields.iter().any(|f| {
            f.name.is_empty()
                || f.name.len() > 64
                || !f
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
        }) {
            return Err("invalid packet field name".into());
        }
        let mut unique = std::collections::HashSet::new();
        if fields.iter().any(|f| !unique.insert(f.name.clone())) {
            return Err("duplicate packet field name".into());
        }
        if !self.packet_names.contains(&name) && self.packet_names.len() >= 16 {
            return Err("at most 16 packet names per mod".into());
        }
        self.packet_names.insert(name.clone());
        self.packet_schemas
            .insert(name, PacketDef { direction, fields });
        Ok(())
    }

    fn subscribe(&mut self, names: Vec<String>) -> Result<(), String> {
        if names.len() > 16 || names.iter().any(|n| !self.packet_names.contains(n)) {
            return Err(
                "subscribe only accepts this mod's registered packet names (at most 16)".into(),
            );
        }
        self.packet_subscriptions = names.into_iter().collect();
        Ok(())
    }

    fn send(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        let schema = self
            .packet_schemas
            .get(&name)
            .ok_or("packet name is not registered by this mod")?;
        if schema.direction
            != if self.server {
                messaging::Side::Server
            } else {
                messaging::Side::Client
            }
        {
            return Err("packet direction does not match this side".into());
        }
        if data.len() > channel_host::CHANNEL_DATA || !valid_payload(&schema.fields, &data) {
            return Err("payload does not match packet schema or exceeds 65536 bytes".into());
        }
        if self.server {
            // Only peers on the channel can receive, so only they can mismatch.
            // With none, every player is checked and the mod gets the reason.
            let mut peers = self
                .snapshot
                .channel_peers
                .get(&self.id)
                .cloned()
                .unwrap_or_default();
            if peers.is_empty() {
                peers = self.snapshot.players.iter().map(|p| p.id.clone()).collect();
            }
            for peer in &peers {
                self.require_schema_version(peer)?;
            }
            return self.channel_broadcast(name, data);
        }
        self.require_schema_version("")?;
        self.channel_send(None, name, data)
    }

    fn send_to(&mut self, player: String, name: String, data: Vec<u8>) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        let schema = self
            .packet_schemas
            .get(&name)
            .ok_or("packet name is not registered by this mod")?;
        if schema.direction != messaging::Side::Server {
            return Err("send-to requires a server-origin packet".into());
        }
        if data.len() > channel_host::CHANNEL_DATA || !valid_payload(&schema.fields, &data) {
            return Err("payload does not match packet schema or exceeds 65536 bytes".into());
        }
        let player = self
            .snapshot
            .players
            .iter()
            .find(|p| p.id == player || p.name == player)
            .ok_or("unknown or offline player")?
            .id
            .clone();
        self.require_schema_version(&player)?;
        self.channel_send(Some(player), name, data)
    }

    fn cancel(&mut self, packet: u64) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        if let Some((active, cancelled)) = &mut self.active_action
            && *active == packet {
                *cancelled = true;
                return Ok(());
            }
        Err("no cancellable packet is active".into())
    }
}

/// Payload format: optional values start with a 0/1 byte; repeated values
/// start with a big-endian u16 count; variable-width values use a u32 length.
pub(super) fn valid_payload(fields: &[Field], data: &[u8]) -> bool {
    let mut at = 0usize;
    for field in fields {
        let count = if field.optional {
            let Some(present) = data.get(at) else {
                return false;
            };
            at += 1;
            if *present == 0 {
                continue;
            } else if *present != 1 {
                return false;
            } else {
                1
            }
        } else if field.repeated {
            let Some(n) = data.get(at..at + 2) else {
                return false;
            };
            at += 2;
            u16::from_be_bytes([n[0], n[1]]) as usize
        } else {
            1
        };
        for _ in 0..count {
            let fixed = match field.kind {
                messaging::FieldKind::Byte
                | messaging::FieldKind::SignedByte
                | messaging::FieldKind::Boolean => Some(1),
                messaging::FieldKind::Short | messaging::FieldKind::SignedShort => Some(2),
                messaging::FieldKind::Int
                | messaging::FieldKind::SignedInt
                | messaging::FieldKind::Float => Some(4),
                messaging::FieldKind::Long
                | messaging::FieldKind::SignedLong
                | messaging::FieldKind::Double => Some(8),
                messaging::FieldKind::Uuid => Some(16),
                messaging::FieldKind::Text | messaging::FieldKind::RawBytes => None,
            };
            if let Some(size) = fixed {
                if data.get(at..at + size).is_none() {
                    return false;
                }
                if field.kind == messaging::FieldKind::Boolean && data[at] > 1 {
                    return false;
                }
                at += size;
            } else {
                let Some(n) = data.get(at..at + 4) else {
                    return false;
                };
                at += 4;
                let size = u32::from_be_bytes(n.try_into().unwrap()) as usize;
                let Some(value) = data.get(at..at.saturating_add(size)) else {
                    return false;
                };
                if field.kind == messaging::FieldKind::Text && std::str::from_utf8(value).is_err() {
                    return false;
                }
                at += size;
            }
        }
    }
    at == data.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payload_schema_rejects_truncation_bad_presence_and_trailing_bytes() {
        use messaging::FieldKind::*;
        let fields = vec![
            Field {
                name: "count".into(),
                kind: SignedInt,
                repeated: false,
                optional: false,
            },
            Field {
                name: "label".into(),
                kind: Text,
                repeated: false,
                optional: true,
            },
        ];
        assert!(valid_payload(
            &fields,
            &[0, 0, 0, 5, 1, 0, 0, 0, 2, b'o', b'k']
        ));
        assert!(valid_payload(&fields, &[0, 0, 0, 5, 0]));
        assert!(!valid_payload(&fields, &[0, 0, 0, 5, 2]));
        assert!(!valid_payload(
            &fields,
            &[0, 0, 0, 5, 1, 0, 0, 0, 3, b'o', b'k']
        ));
        assert!(!valid_payload(&fields, &[0, 0, 0, 5, 0, 1]));
    }

    #[test]
    fn action_callback_only_names_the_documented_action_packets() {
        assert!(action_name_ok("use-item-on"));
        assert!(action_name_ok("attack"));
        assert!(!action_name_ok("move"));
        assert!(!action_name_ok("chat"));
    }

    fn player(id: &str) -> crate::runtime::ServerPlayer {
        crate::runtime::ServerPlayer {
            id: id.into(),
            name: id.into(),
            dimension: "minecraft:overworld".into(),
            x: 0.0,
            y: 64.0,
            z: 0.0,
            game_mode: crate::runtime::GameMode::Survival,
            health: 20.0,
        }
    }

    #[test]
    fn server_broadcast_skips_incapable_peers_and_counts_once_against_the_send_budget() {
        let mut s = super::super::entity_tests::state();
        s.server = true;
        s.id = "chatty".into();
        let mut players = vec![
            player("alice"),
            player("bob"),
            player("carol"),
            player("vanilla"),
        ];
        // bob and vanilla never negotiated the channel.
        let mut peers = vec!["alice".to_string(), "carol".into()];
        let mut versions = vec![
            ("alice".to_string(), 1),
            ("bob".into(), 1),
            ("carol".into(), 1),
            ("vanilla".into(), 1),
        ];
        for i in 0..36 {
            let id = format!("p{i}");
            players.push(player(&id));
            peers.push(id.clone());
            versions.push((id, 1));
        }
        s.snapshot = std::sync::Arc::new(crate::runtime::Snapshot {
            tick: 1,
            players,
            channel_peers: [("chatty".to_string(), peers)].into(),
            messaging_versions: [("chatty".to_string(), versions)].into(),
            ..Default::default()
        });
        s.packet_schemas.insert(
            "ping".into(),
            PacketDef {
                direction: messaging::Side::Server,
                fields: vec![],
            },
        );
        let receivers = |s: &mut State| {
            s.out
                .drain(..)
                .filter_map(|o| match o {
                    Output::Channel { player, .. } => player,
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        messaging::Host::send(&mut s, "ping".into(), vec![]).unwrap();
        let got = receivers(&mut s);
        assert_eq!(got.len(), 38, "alice, carol and p0..p35: {got:?}");
        assert!(got.contains(&"alice".into()));
        assert!(got.contains(&"carol".into()));
        assert!(!got.contains(&"bob".into()));
        assert!(!got.contains(&"vanilla".into()));
        assert!(got.contains(&"p35".into()));
        // 31 more broadcasts (32 total) each reach every capable peer.
        for _ in 0..31 {
            messaging::Host::send(&mut s, "ping".into(), vec![]).unwrap();
            assert_eq!(receivers(&mut s).len(), 38);
        }
        assert!(
            messaging::Host::send(&mut s, "ping".into(), vec![]).is_err(),
            "a broadcast counts once, so the 33rd send is over budget"
        );
        assert!(receivers(&mut s).is_empty());
    }
}
