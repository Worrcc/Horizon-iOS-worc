# Client port fixture

Run from this worktree's root (the fixture uses the local
`crates/horizon-mod-sdk`, equivalent to `new --sdk-path "$PWD/crates/horizon-mod-sdk"`):

```sh
export CARGO_TARGET_DIR="$HOME/Projects/target-sol-b"
export CARGO_NET_OFFLINE=true
repo="$PWD"
cd fixtures/ports/client
cargo run --offline --quiet --manifest-path "$repo/Cargo.toml" -p cargo-horizon-mod -- horizon-mod build
cargo run --offline --quiet --manifest-path "$repo/Cargo.toml" -p cargo-horizon-mod -- horizon-mod check "$CARGO_TARGET_DIR/horizon-mod/client.hmod" --json
cargo run --offline --quiet --manifest-path "$repo/Cargo.toml" -p cargo-horizon-mod -- horizon-mod test --hmod "$CARGO_TARGET_DIR/horizon-mod/client.hmod"
cd "$repo"
cargo test --offline -p horizon-mods --features runtime,pack --test fixture_client -- --nocapture
sha256sum "$CARGO_TARGET_DIR/horizon-mod/client.hmod"
```

`tests/registration.toml` asserts command registration and empty chat from the
configuration/poll commands. It does not assert tooltip or touch state.
The Rust tests load the built component through `Mods`, as in `tests/sandbox.rs`,
and assert:

- Diamond adds `client diamond x3`; unknown/unregistered ids and a malformed id
  add no lines, emit no output and leave the mod running.
- Book returns ten lines of 301 Unicode characters; the host keeps eight lines
  of exactly 256 characters each, preserving their order and UTF-8 text.
- A registered key's mount/item context requires both conditions; touch and
  controller holds merge, focus loss releases held keys, and removing the button
  and context restores the hidden automatic-button default and keyboard mapping.
- Removing the actual `tooltip-events` component export leaves a working mod
  with no tooltip listener, even though init requests the hook.
- Replacing the guest's tooltip return with an out-of-bounds pointer produces no
  tooltip lines and fails that mod with an `out of bounds` error.

No generic resource-reload callback exists in the guest contract. No reload
callback is implemented or asserted here; a mod file hot reload is a separate
runtime feature. These tests drive runtime input methods. The game-window routing is checked in
`crates/horizon-client/src/game/mod_input.rs` (`game_window_adapters_suppress_presses_while_a_screen_owns_focus`),
which builds this fixture and proves the keyboard, mouse, touch, controller, wheel and
claimed-use adapters suppress presses while a screen, title, overlay or player-less window
owns focus. Rendered touch hit testing and physical controllers remain outside these tests.

## Observed validation

Commands below used `/home/worc/Projects/horizon-hook-catalog/fixtures/ports/client`
as the working directory for CLI commands and the worktree root for Rust tests.
All completed with exit status 0. Build and CLI output:

```text
CARGO_TARGET_DIR="$HOME/Projects/target-sol-b" CARGO_NET_OFFLINE=true cargo run --offline --quiet --manifest-path /home/worc/Projects/horizon-hook-catalog/Cargo.toml -p cargo-horizon-mod -- horizon-mod build
    Finished `release` profile [optimized] target(s) in 0.05s
Built /home/worc/Projects/target-sol-b/horizon-mod/client.hmod

CARGO_TARGET_DIR="$HOME/Projects/target-sol-b" CARGO_NET_OFFLINE=true cargo run --offline --quiet --manifest-path /home/worc/Projects/horizon-hook-catalog/Cargo.toml -p cargo-horizon-mod -- horizon-mod check /home/worc/Projects/target-sol-b/horizon-mod/client.hmod --json
{"ok":true,"report":{"api":"0.1","api_level":58,"capabilities":["game-read","chat","input","render"],"code":true,"commands":["client_context","client_button","client_remove","client_poll"],"datapacks":[],"game":null,"id":"client","imports":["horizon:mods/render@0.1.0","horizon:mods/game@0.1.0","horizon:mods/input@0.1.0","horizon:mods/chat@0.1.0"],"kind":"mod","output":[],"requires":[],"sha256":"3cefcc3574b207fada340987b45ee07748b3120b87eca9992fac04b0d201ea3f","side":"client","signed":false,"size":17169,"storage_mb":null,"version":"0.1.0"}}

CARGO_TARGET_DIR="$HOME/Projects/target-sol-b" CARGO_NET_OFFLINE=true cargo run --offline --quiet --manifest-path /home/worc/Projects/horizon-hook-catalog/Cargo.toml -p cargo-horizon-mod -- horizon-mod test --hmod /home/worc/Projects/target-sol-b/horizon-mod/client.hmod
running 1 scripts against /home/worc/Projects/target-sol-b/horizon-mod/client.hmod
test tests/registration.toml ... ok (5 steps)
test result: ok. 1 passed

sha256sum /home/worc/Projects/target-sol-b/horizon-mod/client.hmod
3cefcc3574b207fada340987b45ee07748b3120b87eca9992fac04b0d201ea3f  /home/worc/Projects/target-sol-b/horizon-mod/client.hmod
```

Rust command:
`CARGO_TARGET_DIR="$HOME/Projects/target-sol-b" CARGO_NET_OFFLINE=true cargo test --offline -p horizon-mods --features runtime,pack --test fixture_client -- --nocapture`
produced:

```text
test tooltip_known_unknown_and_unicode_bounds ... ok
test malformed_tooltip_return_pointer_is_bounded ... ok
test touch_controller_focus_context_and_removal ... ok
test no_tooltip_export_is_optional ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 43.32s
```

`rustfmt --edition 2024 --check crates/horizon-mods/tests/fixture_client.rs fixtures/ports/client/src/lib.rs`
and `git diff --check` emitted no output and exited 0.

After adding the simultaneous touch-hold focus assertion, the affected test was
rerun (the other three tests and guest code were unchanged):

```text
CARGO_TARGET_DIR="$HOME/Projects/target-sol-b" CARGO_NET_OFFLINE=true cargo test --offline -p horizon-mods --features runtime,pack --test fixture_client touch_controller_focus_context_and_removal -- --nocapture
test touch_controller_focus_context_and_removal ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 13.24s
```

Formatting and diff checks also passed after that change; the rebuilt `.hmod`
retained the SHA-256 above. The full repository suite and interactive game were
not run. No JARs, Gradle, network, commits or pushes were used.
