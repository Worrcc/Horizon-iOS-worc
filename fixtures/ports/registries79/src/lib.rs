use horizon_mod_sdk::server::*;
use horizon_mod_sdk::server::{registries_edit as edit, registries_read as reg};

struct Port;
const ITEM: &str = "registry79:ruby_item";
const EXTRA: &str = "registry79:extra_item";
const GEMS: &str = "registry79:gems";

fn item_ids() -> Result<Vec<String>, String> {
    reg::list_ids(reg::RegistryKind::Item, 0, 128)
}

impl ServerMod for Port {
    fn init() -> Result<(Self, Registration), String> {
        edit::register_id(edit::RegistryKind::Item, ITEM)?;
        edit::set_tag_member(edit::RegistryKind::Item, GEMS, ITEM, true)?;
        Ok((Self, Registration::new().command("reg79")))
    }

    fn command(
        &mut self,
        _player: &Player,
        _name: &str,
        args: &Args,
    ) -> Result<Option<String>, String> {
        match args.text().trim() {
            "show" => {
                let ids = item_ids()?;
                assert!(ids.contains(&ITEM.to_string()), "{ids:?}");
                let members = reg::tag_members(reg::RegistryKind::Item, GEMS, 0, 8)?;
                assert_eq!(members, vec![ITEM.to_string()]);
                assert!(reg::tag_contains(
                    reg::RegistryKind::Item,
                    GEMS,
                    ITEM
                )?);
                Ok(Some("show ok".into()))
            }
            "add" => {
                edit::register_id(edit::RegistryKind::Item, EXTRA)?;
                assert!(
                    edit::register_id(edit::RegistryKind::Item, EXTRA).is_err(),
                    "duplicate registration"
                );
                assert!(
                    edit::register_id(edit::RegistryKind::Item, "other:no").is_err(),
                    "foreign namespace"
                );
                assert!(edit::set_tag_member(
                    edit::RegistryKind::Item,
                    "example:tag",
                    EXTRA,
                    true
                )?);
                assert!(
                    edit::set_tag_member(
                        edit::RegistryKind::Item,
                        "example:tag",
                        "example:missing",
                        true
                    )
                    .is_err(),
                    "unknown id"
                );
                assert!(
                    edit::set_tag_member(
                        edit::RegistryKind::Item,
                        "example:missing_tag",
                        "example:a",
                        false
                    )
                    .is_err(),
                    "unknown tag"
                );
                assert!(edit::set_tag_member(
                    edit::RegistryKind::Item,
                    "example:tag",
                    "example:a",
                    false
                )?);
                assert!(!edit::set_tag_member(
                    edit::RegistryKind::Item,
                    "example:tag",
                    "example:a",
                    false
                )?);
                Ok(Some("add ok".into()))
            }
            "remove" => {
                edit::unregister_id(edit::RegistryKind::Item, EXTRA)?;
                assert!(
                    edit::unregister_id(edit::RegistryKind::Item, EXTRA).is_err(),
                    "double unregister"
                );
                assert!(
                    edit::unregister_id(edit::RegistryKind::Item, "example:a").is_err(),
                    "foreign id"
                );
                let ids = item_ids()?;
                assert!(!ids.contains(&EXTRA.to_string()), "{ids:?}");
                assert!(reg::tag_contains(
                    reg::RegistryKind::Item,
                    "example:tag",
                    EXTRA
                )
                .is_err());
                assert_eq!(
                    reg::tag_members(reg::RegistryKind::Item, "example:tag", 0, 8)?,
                    vec!["example:z"],
                    "removed base member and unregistered id"
                );
                Ok(Some("remove ok".into()))
            }
            "clear" => {
                assert!(edit::clear()?);
                assert!(!edit::clear()?);
                let ids = item_ids()?;
                assert!(!ids.contains(&ITEM.to_string()), "{ids:?}");
                assert!(
                    reg::tag_members(reg::RegistryKind::Item, GEMS, 0, 8).is_err(),
                    "cleared tag"
                );
                Ok(Some("clear ok".into()))
            }
            "trap" => {
                edit::register_id(edit::RegistryKind::Item, EXTRA)?;
                edit::set_tag_member(edit::RegistryKind::Item, GEMS, EXTRA, true)?;
                players::broadcast("from registry trap");
                panic!("fixture registry trap");
            }
            "caps" => {
                for _ in 0..64 {
                    assert!(
                        edit::register_id(edit::RegistryKind::Item, "bad").is_err(),
                        "invalid calls consume the budget"
                    );
                }
                let err = edit::clear().unwrap_err();
                assert!(err.contains("64 calls"), "{err}");
                Ok(Some("caps ok".into()))
            }
            _ => Err("unknown API 79 operation".into()),
        }
    }
}

horizon_mod_sdk::export_server_mod!(Port);
