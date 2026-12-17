# Shared server port fixtures

`shared-a` and `../shared-b` are standalone Rust workspaces, separately compiled and
packaged against `../../../crates/horizon-mod-sdk`. Both run in one server `Mods` runtime.
A queues four sticks from machine 0 into machine 2; B queues consumption from machine
2 into machine 4. Each reads `world.machine-stacks` before/after queueing.
The energy pair transfers 6 units from 0 to 2, then 4 from 2 to 4.
All coordinates have y=64, z=0 in `minecraft:overworld`.

From the repository root, offline:

```sh
export CARGO_TARGET_DIR="$HOME/Projects/target-sol-c"
export CARGO_NET_OFFLINE=true
ROOT="$PWD"
cargo build --offline -p cargo-horizon-mod
(cd fixtures/ports/shared-a && cargo run --offline --manifest-path "$ROOT/Cargo.toml" -p cargo-horizon-mod -- horizon-mod build)
(cd fixtures/ports/shared-b && cargo run --offline --manifest-path "$ROOT/Cargo.toml" -p cargo-horizon-mod -- horizon-mod build)
"$CARGO_TARGET_DIR/debug/cargo-horizon-mod" horizon-mod check "$CARGO_TARGET_DIR/horizon-mod/shared_a.hmod" --json
"$CARGO_TARGET_DIR/debug/cargo-horizon-mod" horizon-mod check "$CARGO_TARGET_DIR/horizon-mod/shared_b.hmod" --json
cargo test --offline -p horizon-mods --features runtime,pack --test fixture_shared
rustfmt --edition 2024 --check fixtures/ports/shared-a/src/lib.rs fixtures/ports/shared-b/src/lib.rs crates/horizon-mods/tests/fixture_shared.rs
sha256sum "$CARGO_TARGET_DIR/horizon-mod/shared_a.hmod" "$CARGO_TARGET_DIR/horizon-mod/shared_b.hmod"
```

The Rust test builds both packages itself, copies them into a fresh temporary
folder for each test, and loads both with `Runs::Server`. No JARs, Gradle, game,
network, real player data, commits, or pushes are involved. Script tests cannot
load these two independent packages together, so the Rust integration test is the
`cargo horizon-mod test` alternative. It does not use the sandbox test's helper,
which builds unrelated guests and overrides the requested target directory.

Assertions:

- A queues 0→2, B sees an empty source before an updated host view is supplied;
  B then queues 2→4. Both read the supplied final 0:0:4 machine counts.
- Both energy transfers share reservations: both guests assert projected amounts
  `[4, 2, 4]`; the host asserts owners, endpoints, original amounts, and transfer sizes.
- Both load orders determine before/after listener order. A cancels at x=1; B
  cancels at x=2. Cancellation short-circuits later listeners and produces no
  automatic `block-broken` callback. The allow case explicitly dispatches the post event.
- A valid transfer followed by an invalid face returns the exact error
  `a side is 0..5` **and retains the first queued transfer**. A separate machine
  write with a valid first change and invalid second stack queues no write.
- Each mod saves different bytes under identical storage/attachment keys. Saved
  files are read as bytes, written into another temporary directory, and the
  original runtime and directory are destroyed. A fresh runtime in reverse load
  order asserts restoration of both mods' private storage and world attachments.

Gaps and limits:

- **Requested multi-step transfer rollback is unsupported.** The regression test
  asserts the observed retained first operation; it does not claim nothing moved.
  There is no guest transaction/abort API for grouping `world.transfer-items` calls.
- `WorldView` supplies reads; item/energy outputs are deferred for the game to
  apply. The test supplies before/after machine snapshots and checks actual guest
  reads and queued operations. It does not execute a machine inventory mutation,
  engine preimage rejection, capacity/side rules, or committed energy changes.
- Cancellation suppresses dispatch only when the game honors the returned boolean.
  This runtime-only test verifies the returned decision, short-circuit order, and
  absence of automatic post output; engine routing, drops and block preservation
  are untested. The harness dispatches `block-broken` explicitly in the allow case.
- **Two-client consistency is untested:** this harness has one lent server world
  and no two connected client views or synchronization/apply loop.
- Save/reopen covers mod storage and world attachments, not game world/machine saves.
- Full workspace tests, Java parity harnesses, and the game's `sandbox` target were
  not run. Only this fixture integration target and formatting were checked.

Latest verification (2026-12-16): [exact commands, outputs and SHA-256 hashes](verification.txt).
Both builds and both JSON checks exited 0 (`ok:true`). The Rust integration target
passed all 5 tests (0 failed) in 18.41s; formatting and scoped `git diff --check` passed.
The checker probes the registered command without a recognized fixture action and
receives `error: unknown fixture command`; `ok:true` does not prove shared behavior.

Historical setup failures from the preceding fixture run: a build used
`--manifest-path "$PWD/Cargo.toml"` inside `fixtures/ports/shared-a` and exited 101:

```text
error: package(s) `cargo-horizon-mod` not found in workspace `/home/worc/Projects/horizon-hook-catalog/fixtures/ports/shared-a`
```

Source generation also failed with `KeyError: 'storage, server'`. Both were
corrected before that run's successful builds. Neither occurred in the latest verification.

API 61/62 probes: `quote`, `decline`, `nested`, `provider-trap`, `provider-spin`,
`provider-fluid-trap`, `oversize`, `request-bounds`, `batch`, `batch-invalid`,
`batch-empty`, `fluids`, `fluid-drain`, `fluid-budget`. Run through
`cargo test --offline -p horizon-mods --features runtime,pack --test fixture_shared`
with the shared `CARGO_TARGET_DIR`; these are runtime commit tests, not a live
server/client save-and-reopen test.
