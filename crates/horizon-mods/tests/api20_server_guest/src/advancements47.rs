//! One sandbox command for each API 47 import, plus boundary checks.
use horizon_mod_sdk::server::{Args, Player, advancements as adv, registries_read as reg};
use reg::RegistryKind as Kind;
const ID: &str = "example:custom";
pub fn run(player: &Player, args: &Args) -> Result<Option<String>, String> {
    let p = &player.id;
    match args.text().trim() {
        "award" => {
            assert!(adv::award_criterion(p, ID, "first")?);
            assert!(!adv::award_criterion(p, ID, "first")?);
        }
        "revoke" => {
            adv::award_criterion(p, ID, "first")?;
            assert!(adv::revoke_criterion(p, ID, "first")?);
            assert!(!adv::revoke_criterion(p, ID, "first")?);
            assert!(!adv::has_advancement(p, ID)?);
        }
        "has" => {
            assert!(!adv::has_advancement(p, ID)?);
            adv::award_criterion(p, ID, "first")?;
            assert!(adv::has_advancement(p, ID)?);
        }
        "progress" => {
            adv::award_criterion(p, ID, "first")?;
            let page = adv::list_progress(p, 0, 1)?;
            assert_eq!(page.len(), 1);
            assert_eq!(page[0].id, ID);
            assert!(page[0].done);
            assert!(adv::list_progress(p, u32::MAX, 1)?.is_empty());
        }
        "ids" => {
            for kind in [Kind::Block, Kind::Item, Kind::Entity] {
                assert_eq!(reg::list_ids(kind, 1, 1)?, ["example:z"]);
                assert!(reg::list_ids(kind, u32::MAX, 1)?.is_empty());
            }
        }
        "contains" => {
            for kind in [Kind::Block, Kind::Item, Kind::Entity] {
                assert!(reg::tag_contains(kind, "example:tag", "example:z")?);
                assert!(!reg::tag_contains(kind, "example:tag", "example:a")?);
            }
        }
        "members" => {
            for kind in [Kind::Block, Kind::Item, Kind::Entity] {
                assert_eq!(reg::tag_members(kind, "example:tag", 0, 1)?, ["example:z"]);
                assert!(reg::tag_members(kind, "example:tag", 1, 1)?.is_empty());
            }
        }
        "errors" => {
            assert!(adv::award_criterion(p, "example:missing", "first").is_err());
            assert!(adv::revoke_criterion(p, ID, "missing").is_err());
            assert!(adv::has_advancement(p, "../bad").is_err());
            assert!(adv::has_advancement("00000000-0000-0000-0000-000000000002", ID).is_err());
            assert!(adv::list_progress(p, 0, 129).is_err());
            assert!(reg::list_ids(Kind::Block, 0, 0).is_err());
            assert!(reg::tag_members(Kind::Item, "example:tag", 0, 129).is_err());
            assert!(reg::tag_members(Kind::Entity, "example:missing", 0, 1).is_err());
            assert!(reg::tag_contains(Kind::Block, "example:tag", "example:missing").is_err());
            assert!(reg::tag_contains(Kind::Block, "#example:tag", "example:z").is_err());
        }
        "caps" => {
            for _ in 0..64 {
                assert!(adv::has_advancement(p, "bad").is_err());
                assert!(reg::list_ids(Kind::Block, 0, 0).is_err());
            }
            assert!(
                adv::has_advancement(p, ID)
                    .unwrap_err()
                    .contains("64 calls")
            );
            assert!(
                reg::list_ids(Kind::Block, 0, 1)
                    .unwrap_err()
                    .contains("64 calls")
            );
        }
        _ => return Err("unknown API 47 operation".into()),
    }
    Ok(Some("advancements47 ok".into()))
}
