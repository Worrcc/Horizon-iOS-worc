//! API 85: the host's extra-slot client sync protocol.
//!
//! A server host builds a [`WearablesSync`] for a player from every running
//! `wearables` mod's registered kinds and stored stacks, with the attribute
//! modifiers each worn stack contributes. The game sends it to the player's
//! client over [`CHANNEL`] and draws the extra-slot UI from it. Mods without
//! the capability contribute nothing and existing components are untouched.
use serde::{Deserialize, Serialize};

/// Custom payload channel carrying a [`WearablesSync`] server-to-client.
pub const CHANNEL: &str = "horizon:wearables";
/// Largest encoded payload in bytes.
pub const MAX_PAYLOAD: usize = 1 << 20;
/// Largest number of synced slots in one player snapshot.
pub const MAX_SLOTS: usize = 2048;
/// Largest number of attribute modifiers on one synced stack.
pub const MAX_MODIFIERS: usize = 64;
/// Protocol version inside the envelope.
pub const VERSION: u32 = 1;

/// One stack as the client draws it, with its full component patch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncedStack {
    pub item: String,
    pub count: u32,
    pub components: Option<Vec<u8>>,
}

/// One attribute modifier a worn stack adds while in its extra slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncedModifier {
    pub attribute: String,
    pub amount: f64,
    pub operation: String,
}

/// One player-facing extra slot, as synced to the owning client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncedSlot {
    /// Mod that registered the kind.
    pub mod_id: String,
    /// Kind id returned by `register-slot`.
    pub kind: u32,
    /// Mod-qualified display name, `<mod id>:<kind>`.
    pub name: String,
    /// Slot index within the kind.
    pub index: u32,
    /// Stored stack, or none for an empty slot.
    pub stack: Option<SyncedStack>,
    /// Decoded attributes the worn stack adds; empty for an empty slot.
    pub modifiers: Vec<SyncedModifier>,
}

/// A player's whole extra-slot view, as the server sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WearablesSync {
    /// Canonical player id the snapshot belongs to.
    pub player: String,
    /// Every slot of every running wearables mod, ordered by kind then index.
    pub slots: Vec<SyncedSlot>,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    player: String,
    slots: Vec<SyncedSlot>,
}

/// Encode a snapshot for the client sync channel, checking the protocol caps.
pub fn encode(sync: &WearablesSync) -> Result<Vec<u8>, String> {
    validate(sync)?;
    let envelope = Envelope {
        version: VERSION,
        player: sync.player.clone(),
        slots: sync.slots.clone(),
    };
    let bytes = serde_json::to_vec(&envelope).map_err(|e| format!("wearables sync: {e}"))?;
    if bytes.len() > MAX_PAYLOAD {
        return Err(format!(
            "wearables sync: payload exceeds {MAX_PAYLOAD} bytes"
        ));
    }
    Ok(bytes)
}

/// Decode and validate a client sync payload.
pub fn decode(bytes: &[u8]) -> Result<WearablesSync, String> {
    if bytes.len() > MAX_PAYLOAD {
        return Err(format!(
            "wearables sync: payload exceeds {MAX_PAYLOAD} bytes"
        ));
    }
    let envelope: Envelope = serde_json::from_slice(bytes)
        .map_err(|_| "wearables sync: malformed payload".to_owned())?;
    if envelope.version != VERSION {
        return Err(format!(
            "wearables sync: unsupported version {}",
            envelope.version
        ));
    }
    let sync = WearablesSync {
        player: envelope.player,
        slots: envelope.slots,
    };
    validate(&sync)?;
    Ok(sync)
}

fn resource_id(id: &str) -> bool {
    let mut parts = id.split(':');
    let (Some(ns), Some(path), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let ok = |s: &str, extra: &[u8]| {
        !s.is_empty()
            && s.bytes().all(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b"_.-/".contains(&b)
                    || extra.contains(&b)
            })
    };
    ok(ns, &[]) && ok(path, &[])
}

/// Check a snapshot against the host's sync contract.
pub fn validate(sync: &WearablesSync) -> Result<(), String> {
    if sync.player.len() > 64 || !sync.player.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("wearables sync: invalid player id".into());
    }
    if sync.slots.len() > MAX_SLOTS {
        return Err(format!(
            "wearables sync: at most {MAX_SLOTS} slots per snapshot"
        ));
    }
    for slot in &sync.slots {
        if slot.name.is_empty() || slot.name.len() > 128 {
            return Err("wearables sync: invalid slot name".into());
        }
        if slot.mod_id.is_empty() || slot.mod_id.len() > 64 {
            return Err("wearables sync: invalid mod id".into());
        }
        if slot.kind == 0 || slot.modifiers.len() > MAX_MODIFIERS {
            return Err("wearables sync: invalid slot kind or modifiers".into());
        }
        if let Some(stack) = &slot.stack {
            if !resource_id(&stack.item) || !(1..=99).contains(&stack.count) {
                return Err("wearables sync: invalid stack".into());
            }
            if stack
                .components
                .as_ref()
                .is_some_and(|c| c.len() > (64 << 10))
            {
                return Err("wearables sync: item component patch exceeds 64 KiB".into());
            }
            for m in &slot.modifiers {
                if !resource_id(&m.attribute)
                    || !m.amount.is_finite()
                    || !matches!(
                        m.operation.as_str(),
                        "add_value" | "add_multiplied_base" | "add_multiplied_total"
                    )
                {
                    return Err("wearables sync: invalid attribute modifier".into());
                }
            }
        } else if !slot.modifiers.is_empty() {
            return Err("wearables sync: empty slot cannot carry modifiers".into());
        }
    }
    Ok(())
}
