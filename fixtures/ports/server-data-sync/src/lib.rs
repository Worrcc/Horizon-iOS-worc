use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_data_sync::{DataMapType, DataSyncDecision, DataSyncEvent, subscribe};

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn data_sync(&mut self, event: DataSyncEvent) -> DataSyncDecision {
        use DataSyncEvent::*;
        players::broadcast(&format!("{event:?}"));
        match event {
            DatapackSync((_, name)) if name == "trap" => panic!("after broadcast"),
            DatapackSync((_, name)) if name == "off" => {
                subscribe(false);
                DataSyncDecision::Allow
            }
            DatapackSync(_) => DataSyncDecision::Allow,
            RegisterDataMapTypes => DataSyncDecision::RegisterDataMaps(vec![
                DataMapType {
                    id: "fixture:fuel".into(),
                    registry: "minecraft:item".into(),
                },
                // Registered twice: kept once.
                DataMapType {
                    id: "fixture:fuel".into(),
                    registry: "minecraft:item".into(),
                },
                DataMapType {
                    id: "minecraft:not_mod".into(),
                    registry: "minecraft:item".into(),
                },
                DataMapType {
                    id: "fixture:bad_registry".into(),
                    registry: "minecraft:villager_profession".into(),
                },
            ]),
            ChatDecoration((_, _, _, text)) if text == "trap" => panic!("after broadcast"),
            ChatDecoration((_, _, _, text)) if text == "long" => {
                DataSyncDecision::Replace("x".repeat(2000))
            }
            ChatDecoration((_, _, kind, text)) => {
                DataSyncDecision::Replace(format!("{text} [{kind}]"))
            }
            TagsUpdated(_) => DataSyncDecision::Allow,
        }
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, data_sync);
