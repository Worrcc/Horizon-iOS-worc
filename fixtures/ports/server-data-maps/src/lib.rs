//! `server-data-maps` (API 120): registers `fixture:fuel`, then tells every
//! player what the data packs put in it each time the tables are built.
use horizon_mod_sdk::server::{Registration, ServerMod, players};
use horizon_mod_sdk::server_data_sync::{
    DataMapType, DataSyncDecision, DataSyncEvent, data_maps, subscribe,
};

const ITEM: &str = "minecraft:item";
const FUEL: &str = "fixture:fuel";

struct Fixture;

impl ServerMod for Fixture {
    fn init() -> Result<(Self, Registration), String> {
        subscribe(true);
        Ok((Self, Registration::new()))
    }

    fn data_sync(&mut self, event: DataSyncEvent) -> DataSyncDecision {
        match event {
            DataSyncEvent::RegisterDataMapTypes => {
                return DataSyncDecision::RegisterDataMaps(vec![DataMapType {
                    id: FUEL.into(),
                    registry: ITEM.into(),
                }]);
            }
            DataSyncEvent::TagsUpdated(_) => {
                players::broadcast(&format!("coal {:?}", data_maps::get("item", FUEL, "coal")));
                players::broadcast(&format!("stone {:?}", data_maps::get(ITEM, FUEL, "stone")));
                players::broadcast(&format!("all {:?}", data_maps::entries(ITEM, FUEL, 0, 128)));
            }
            // The message picks a check.
            DataSyncEvent::ChatDecoration((_, _, _, text)) => {
                let answer = match text.as_str() {
                    "second" => format!("{:?}", data_maps::entries(ITEM, FUEL, 1, 1)),
                    "end" => format!("{:?}", data_maps::entries(ITEM, FUEL, 9, 1)),
                    "zero" => format!("{:?}", data_maps::entries(ITEM, FUEL, 0, 0)),
                    "unknown" => format!("{:?}", data_maps::get(ITEM, "fixture:none", "coal")),
                    "bad" => format!("{:?}", data_maps::get(ITEM, FUEL, "No Such")),
                    "count" => format!(
                        "{}",
                        data_maps::entries(ITEM, FUEL, 0, 128).map_or(0, |page| page.len())
                    ),
                    "flood" => {
                        let ok = (0..5000)
                            .filter(|_| data_maps::get(ITEM, FUEL, "coal").is_ok())
                            .count();
                        format!("{ok}")
                    }
                    _ => return DataSyncDecision::Allow,
                };
                players::broadcast(&answer);
            }
            DataSyncEvent::DatapackSync(_) => {}
        }
        DataSyncDecision::Allow
    }
}

horizon_mod_sdk::export_server_mod!(Fixture, data_sync);
