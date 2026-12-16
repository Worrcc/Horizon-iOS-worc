"""Build original, deterministic fixture archives; never execute a JAR."""
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parent
BAD = ROOT.parent / "data-only-bad"


def archive(destination, files):
    destination.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(destination, "w") as output:
        for name, source in sorted(files.items()):
            entry = ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            entry.compress_type = ZIP_STORED
            entry.external_attr = 0o100644 << 16
            output.writestr(entry, source.read_bytes())
    with ZipFile(destination) as result:
        assert result.namelist() == sorted(files)
        assert all(result.read(name) == source.read_bytes() for name, source in files.items())
        assert not any(name.endswith((".class", ".wasm")) for name in result.namelist())


if __name__ == "__main__":
    content = {
        path.relative_to(ROOT).as_posix(): path
        for folder in ("assets", "data")
        for path in (ROOT / folder).rglob("*.json")
    }
    assert len(content) == 7
    archive(ROOT / "target/moon-orchard.jar", {
        "fabric.mod.json": ROOT / "jar-source/fabric.mod.json", **content,
    })
    archive(BAD / "target/data_only_bad.hmod", {
        "horizon-mod.toml": BAD / "horizon-mod.toml",
        "data/data_only_bad/horizon/item/broken.json": BAD / "data/data_only_bad/horizon/item/broken.json",
    })
