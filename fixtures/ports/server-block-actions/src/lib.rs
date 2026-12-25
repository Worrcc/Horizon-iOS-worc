//! `server-block-actions` (API 121), and no other hook export: the call sites
//! must work when nothing else opens the server's mod scope.
use horizon_mod_sdk::{
    server::{Registration, ServerMod, players},
    server_block_actions::{self, ToolAction, ToolDecision, ToolUse, Trample},
};

struct Fixture;
impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        Ok((Self, Registration::new()))
    }
}

impl server_block_actions::Guest for Fixture {
    // Farmland at x = 3 may be trampled; everywhere else it stays.
    fn farmland_trample(e: Trample) -> bool {
        players::broadcast(&format!(
            "trample {} {:?} {} {} {:?} {}",
            e.entity_type, e.player, e.dimension, e.block, e.pos, e.fall_distance
        ));
        assert!(e.pos.1 != 666, "after broadcast");
        e.pos.0 == 3
    }
    // The held item picks the answer.
    fn tool_modification(e: ToolUse) -> ToolDecision {
        players::broadcast(&format!(
            "tool {} {:?} {} -> {}",
            e.player, e.action, e.block, e.becomes
        ));
        match e.item.as_str() {
            "minecraft:golden_axe" => ToolDecision::Cancel,
            "minecraft:iron_axe" => ToolDecision::Replace("minecraft:birch_log[axis=x]".into()),
            "minecraft:stone_axe" => ToolDecision::Replace("minecraft:no_such_block".into()),
            _ if e.action == ToolAction::HoeTill => ToolDecision::Replace("minecraft:clay".into()),
            _ => ToolDecision::Allow,
        }
    }
}
horizon_mod_sdk::export_server_mod!(Fixture);
server_block_actions::export!(Fixture);
