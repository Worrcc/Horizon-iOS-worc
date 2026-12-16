# gap_world fixture

Server guest driven by `crates/horizon-mods/tests/gap_world.rs`. Its commands
assert the host's own results and the test asserts the guest's replies and
broadcasts, so a wrong value fails either way.

- `read` calls `world.get-biome` and `world.heightmap` (loaded chunk, unloaded
  chunk, unloaded-biome cell) and echoes what the lent `WorldView` holds.
- `schedule` queues two real `world.schedule-tick`s and collects the refusals
  (delay 0, delay past 72000, unknown dimension, unloaded block, unwatched
  block).
- `flood` fills the 256-pending bound for `world.schedule-tick` and reports
  the count accepted.
- The placing hook cancels `minecraft:barrier` and allows anything else;
  `block-placed`, `block-scheduled-tick` and `item-use-finished` broadcast
  what they were called with.
