#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
out=${1:?usage: fixtures/ports/run-all.sh <out-dir>}
mkdir -p "$out"
out=$(cd "$out" && pwd)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/Projects/target-hook-catalog}"
export CARGO_NET_OFFLINE=true

cd "$repo"
fixture="$repo/fixtures/ports/data-only"
mkdir -p "$out/data-only"
python3 "$fixture/make_archives.py"
cargo run --offline --locked -q -p horizon-port-pack -- intake "$fixture/target/moon-orchard.jar" --out "$out/data-only/intake.json"
cargo run --offline --locked -q -p cargo-horizon-mod -- horizon-mod new "$out/data-only/starter" --template content --name 'Moon Orchard' --sdk-path "$repo/crates/horizon-mod-sdk"
rm -r "$out/data-only/starter/assets" "$out/data-only/starter/data"
cp -R "$fixture/assets" "$fixture/data" "$out/data-only/starter/"
cp "$fixture/horizon-mod.toml" "$out/data-only/starter/horizon-mod.toml"
(cd "$out/data-only/starter" && cargo run --offline -q --manifest-path "$repo/Cargo.toml" -p cargo-horizon-mod -- horizon-mod build)
mkdir -p "$out/data-only"
cp "$out/data-only/starter/target/horizon-mod/data_only.hmod" "$out/data-only/data_only.hmod"

for name in client shared-a shared-b; do
  fixture="$repo/fixtures/ports/$name"
  dest=${name//-/_}
  mkdir -p "$out/$name"
  (cd "$fixture" && cargo run --offline --quiet --manifest-path "$repo/Cargo.toml" -p cargo-horizon-mod -- horizon-mod build)
  cp "$CARGO_TARGET_DIR/horizon-mod/$dest.hmod" "$out/$name/$dest.hmod"
done

for name in data-only client shared-a shared-b; do
  case "$name" in
    data-only) artifact="$out/$name/data_only.hmod"; intake=(--intake "$out/data-only/intake.json");;
    client) artifact="$out/$name/client.hmod"; intake=();;
    shared-a) artifact="$out/$name/shared_a.hmod"; intake=();;
    shared-b) artifact="$out/$name/shared_b.hmod"; intake=();;
  esac
  cargo run --offline --locked -q -p cargo-horizon-mod -- horizon-mod check "$artifact" --json
  cargo run --offline --locked -q -p cargo-horizon-mod -- horizon-mod port-report "$artifact" "${intake[@]}" --out "$out/$name/report.json"
  sha256sum "$artifact"
done
