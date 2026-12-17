# Shared B consumer

Independent server WASM package, mod ID `shared_b`, command `/shared_b`.
Consumes four sticks from machine (2,64,0) into (4,64,0) using
`world.machine-stacks` and `world.transfer-items`; energy transfer consumes four
reserved units from the same source into the destination. Cancels block breaking
at x=2. Saves its own private bytes under the same keys as shared A.

See [shared A's reproduction and results](../shared-a/README.md) for the exact
commands, assertions, package hashes, and untested engine/two-client/rollback gaps.
Both packages must be loaded into one server runtime for the shared assertions.

API 61/62 probes: `quote`, `decline`, `nested`, `provider-trap`, `provider-spin`,
`provider-fluid-trap`, `oversize`, `request-bounds`, `batch`, `batch-invalid`,
`batch-empty`, `fluids`, `fluid-drain`, `fluid-budget`. Run through
`cargo test --offline -p horizon-mods --features runtime,pack --test fixture_shared`
with the shared `CARGO_TARGET_DIR`; these are runtime commit tests, not a live
server/client save-and-reopen test.
