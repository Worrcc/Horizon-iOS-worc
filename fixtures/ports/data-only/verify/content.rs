#[cfg(test)]
mod tests {
    use horizon_mods::{Content, Package};
    use serde_json::{Value, json};
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn hmod() -> PathBuf {
        root().join("target/horizon-mod/data_only.hmod")
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    fn tool() -> PathBuf {
        PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("debug/cargo-horizon-mod")
    }

    fn sha256(path: &Path) -> String {
        let output = Command::new("sha256sum").arg(path).output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .into()
    }

    #[test]
    fn packaged_content_preserves_recipes_loot_tags_and_translations() {
        let package = Package::read(&hmod()).unwrap();
        assert!(package.wasm.is_none());
        let content = Content::read(&hmod(), &package.manifest).unwrap();
        assert!(content.blocks.is_empty() && content.items.is_empty());
        let expected = [
            "assets/data_only/lang/en_us.json",
            "assets/data_only/lang/fr_fr.json",
            "data/data_only/loot_table/chests/orchard_cache.json",
            "data/data_only/recipe/glowing_fruit.json",
            "data/data_only/recipe/orchard_sugar.json",
            "data/data_only/tags/item/glowing_fruit.json",
            "data/data_only/tags/item/orchard_fruit.json",
        ];
        assert_eq!(content.files, expected);
        for name in expected {
            assert_eq!(
                content.file(name).unwrap(),
                fs::read(root().join(name)).unwrap()
            );
        }
        let file =
            |name: &str| -> Value { serde_json::from_slice(&content.file(name).unwrap()).unwrap() };
        let sugar = file(expected[4]);
        assert_eq!(sugar["type"], "minecraft:crafting_shapeless");
        assert_eq!(sugar["ingredients"], json!(["#data_only:orchard_fruit"]));
        assert_eq!(
            sugar["result"],
            json!({"id": "minecraft:sugar", "count": 2})
        );
        let glow = file(expected[3]);
        assert_eq!(
            glow["ingredients"],
            json!(["minecraft:sweet_berries", "minecraft:glowstone_dust"])
        );
        assert_eq!(
            glow["result"],
            json!({"id": "minecraft:glow_berries", "count": 1})
        );
        let loot = file(expected[2]);
        assert_eq!(loot["type"], "minecraft:chest");
        assert_eq!(loot["pools"][0]["rolls"], 1);
        assert_eq!(
            loot["pools"][0]["entries"],
            json!([
                {"type": "minecraft:item", "name": "minecraft:apple", "weight": 3},
                {"type": "minecraft:item", "name": "minecraft:glow_berries", "weight": 1}
            ])
        );
        assert_eq!(
            loot["pools"][0]["functions"][0]["name"],
            json!({"translate": "data_only.orchard_gift"})
        );
        assert_eq!(
            file(expected[5]),
            json!({"replace": false, "values": ["minecraft:glow_berries"]})
        );
        assert_eq!(
            file(expected[6]),
            json!({"replace": false, "values": ["minecraft:apple", "minecraft:sweet_berries"]})
        );
        assert_eq!(
            file(expected[0])["data_only.orchard_gift"],
            "Moon Orchard Gift"
        );
        assert_eq!(
            file(expected[1])["data_only.orchard_gift"],
            "Cadeau du verger lunaire"
        );
    }

    #[test]
    fn intake_and_port_report_match_the_checked_artifact() {
        let output = Command::new(tool())
            .arg("check")
            .arg(hmod())
            .arg("--json")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let checked: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(checked["ok"], true);
        assert_eq!(checked["report"]["id"], "data_only");
        assert_eq!(checked["report"]["code"], false);
        assert_eq!(checked["report"]["capabilities"], json!(["registries"]));
        assert_eq!(checked["report"]["sha256"], sha256(&hmod()));
        let intake = read_json(&root().join("intake.json"));
        assert_eq!(intake["mod_id"], "data_only");
        assert_eq!(intake["loader"], "fabric");
        assert_eq!(intake["minecraft"], "26.3");
        assert_eq!(intake["side"], "both");
        assert_eq!(intake["entrypoints"], json!([]));
        assert_eq!(intake["mixin_configs"], json!([]));
        assert_eq!(
            intake["source"]["sha256"],
            sha256(&root().join("target/moon-orchard.jar"))
        );
        for (kind, count) in [
            ("recipes", 2),
            ("loot_tables", 1),
            ("tags", 2),
            ("languages", 2),
            ("classes", 0),
        ] {
            assert_eq!(intake["census"][kind], count, "{kind}");
        }
        let report = read_json(&root().join("target/port-report.json"));
        assert_eq!(report["artifact"], checked["report"]);
        assert_eq!(report["intake"], intake);
        assert_eq!(report["provenance"]["package_sha256"], sha256(&hmod()));
        assert_eq!(report["unmapped"], json!([]));
    }

    #[test]
    fn malformed_content_is_rejected_by_the_real_checker() {
        let bad = root().parent().unwrap().join("data-only-bad");
        let output = Command::new(tool())
            .arg("check")
            .arg(bad.join("target/data_only_bad.hmod"))
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let checked: Value = serde_json::from_slice(&output.stdout).unwrap();
        let expected = fs::read_to_string(bad.join("expected-error.txt")).unwrap();
        assert_eq!(checked, json!({"ok": false, "error": expected.trim_end()}));
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("error: {}\n", expected.trim_end())
        );
    }
}
