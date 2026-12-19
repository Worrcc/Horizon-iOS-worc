//! Quiet commands (`horizon_protocol::quiet`): a Horizon client's mod sends a
//! batch of command lines in one payload, and the server runs each exactly as
//! that player typing it would (`guest_command`'s checks, the player's own
//! permission level, at the time it runs) with its output suppressed, as
//! vanilla's functions run (`CommandSourceStack.withSuppressedOutput`): no
//! feedback and no failure in anyone's chat. A batch waits in a queue and runs
//! [`PER_TICK`] lines a player a tick, so a mod can't flood a server; each
//! finished batch is one line in the server's log.
use super::{Game, lan::LanHost, lan_actions::GuestCommand};
use horizon_protocol::quiet;
use std::collections::{HashMap, VecDeque};

/// Lines a player may have waiting at most; a batch past it loses the rest.
pub(super) const PENDING: usize = 4096;
/// Lines run a player a tick at most.
pub(super) const PER_TICK: usize = 64;

/// A batch waiting to run.
pub(super) struct QuietBatch {
    conn: u32,
    mod_commands: bool,
    mod_id: String,
    lines: VecDeque<String>,
    ran: usize,
    failed: usize,
    /// Lines past [`PENDING`], never run.
    dropped: usize,
}

impl Game<'_> {
    /// A `horizon:quiet_commands` payload from `conn`: queued (or logged as
    /// refused when it breaks the payload's caps).
    pub(super) fn guest_quiet_commands(&mut self, host: &mut LanHost, conn: u32, data: &[u8]) {
        self.queue_quiet_commands(host, conn, data, false);
    }
    pub(super) fn guest_mod_quiet_commands(&mut self, host: &mut LanHost, conn: u32, data: &[u8]) {
        self.queue_quiet_commands(host, conn, data, true);
    }
    fn queue_quiet_commands(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        data: &[u8],
        mod_commands: bool,
    ) {
        let Some(name) = host.hub.guest(conn).map(|g| g.name.clone()) else {
            return;
        };
        let batch = match quiet::decode(data) {
            Ok(b) => b,
            Err(e) => {
                super::dedicated::log(
                    "WARN",
                    &format!("{name} sent quiet commands that were refused: {e}"),
                );
                return;
            }
        };
        if mod_commands && batch.lines.len() > quiet::MOD_MAX_LINES {
            return;
        }
        let waiting: usize = host
            .quiet
            .iter()
            .filter(|b| b.conn == conn)
            .map(|b| b.lines.len())
            .sum();
        let room = PENDING.saturating_sub(waiting);
        let dropped = batch.lines.len().saturating_sub(room);
        host.quiet.push_back(QuietBatch {
            conn,
            mod_commands,
            mod_id: batch.mod_id,
            lines: batch.lines.into_iter().take(room).collect(),
            ran: 0,
            failed: 0,
            dropped,
        });
    }

    /// The waiting batches, [`PER_TICK`] lines a player this tick, in order.
    pub(super) fn run_quiet_commands(&mut self) {
        let mut left: HashMap<(u32, Option<String>), usize> = HashMap::new();
        let mut i = 0;
        loop {
            let Some(host) = self.lan.as_mut() else {
                return;
            };
            let Some(batch) = host.quiet.get_mut(i) else {
                return;
            };
            let conn = batch.conn;
            let mod_commands = batch.mod_commands;
            let mod_id = batch.mod_id.clone();
            let key = (conn, mod_commands.then(|| batch.mod_id.clone()));
            let budget = left.entry(key).or_insert(if mod_commands {
                quiet::MOD_PER_TICK
            } else {
                PER_TICK
            });
            let gone = host.hub.guest(conn).is_none();
            if gone || batch.lines.is_empty() {
                let batch = host.quiet.remove(i).expect("got it above");
                if !gone {
                    let name = host
                        .hub
                        .guest(conn)
                        .map_or(String::new(), |g| g.name.clone());
                    super::dedicated::log("INFO", &summary(&name, &batch));
                }
                continue;
            }
            if *budget == 0 {
                i += 1;
                continue;
            }
            *budget -= 1;
            let line = batch.lines.pop_front().expect("not empty");
            let ok = if mod_commands {
                self.run_mod_quiet_line(conn, &mod_id, &line)
            } else {
                self.run_quiet_line(conn, &line)
            };
            if let Some(batch) = self.lan.as_mut().and_then(|h| h.quiet.get_mut(i)) {
                batch.ran += 1;
                batch.failed += usize::from(!ok);
            }
        }
    }

    fn run_mod_quiet_line(&mut self, conn: u32, mod_id: &str, line: &str) -> bool {
        let Some(mut host) = self.lan.take() else {
            return false;
        };
        #[cfg(feature = "mods")]
        {
            // API 65: the line is the mod's own dispatch; a cancel or reply
            // drops it quietly.
            if !matches!(
                self.mod_command_dispatch(None, None, Some(mod_id), false, line),
                horizon_mods::DispatchDecision::Allow
            ) {
                self.lan = Some(host);
                return false;
            }
        }
        let ok = self.guest_server_mod_command_quiet(&mut host, conn, line);
        self.lan = Some(host);
        ok
    }
    /// One line as `guest_command` would run it for `conn`, quietly. False
    /// when it is refused or fails. A command that carries a chat message
    /// (`say`, `msg`...) is refused: it would need the player's signature.
    fn run_quiet_line(&mut self, conn: u32, line: &str) -> bool {
        let allowed = self.options.dedicated.is_some() || self.allow_commands();
        let Some(host) = self.lan.as_ref() else {
            return false;
        };
        let integrated = host.hub.config.integrated;
        if !integrated && (!host.settings.guest_commands || !allowed) {
            return false;
        }
        let Some((permission, uuid, name)) = host
            .hub
            .guest(conn)
            .map(|g| (g.permission, g.uuid, g.name.clone()))
        else {
            return false;
        };
        let command = line.trim_start_matches('/');
        #[cfg(feature = "mods")]
        if matches!(
            self.mod_command_executing(None, Some(uuid), command),
            horizon_mods::CommandDecision::Veto(_)
        ) {
            return false;
        }
        #[cfg(feature = "mods")]
        // API 65: structured dispatch interception, before any routing.
        if !matches!(
            self.mod_command_dispatch(None, Some(uuid), None, false, command),
            horizon_mods::DispatchDecision::Allow
        ) {
            return false;
        }
        if !self.signable_arguments(permission, command).is_empty() {
            return false;
        }
        // The mods hear it as they hear a typed command; the batch is quiet,
        // so their replies go nowhere.
        let mut canceled = false;
        self.native_player_command(uuid, &name, command, &mut canceled, &mut Vec::new());
        if canceled {
            return false;
        }
        self.run_guest_command(GuestCommand {
            conn,
            command: command.to_owned(),
            permission,
            integrated,
            quiet: true,
        })
    }
}

/// The batch's line in the server's log.
fn summary(name: &str, b: &QuietBatch) -> String {
    let mut line = format!(
        "{name} ran {} quiet command(s) from mod {}: {} failed",
        b.ran, b.mod_id, b.failed
    );
    if b.dropped > 0 {
        line += &format!(", {} dropped (more than {PENDING} waiting)", b.dropped);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_line_counts_the_batch() {
        let b = QuietBatch {
            conn: 1,
            mod_commands: false,
            mod_id: "orbital".into(),
            lines: VecDeque::new(),
            ran: 12,
            failed: 3,
            dropped: 0,
        };
        assert_eq!(
            summary("Alex", &b),
            "Alex ran 12 quiet command(s) from mod orbital: 3 failed"
        );
        let b = QuietBatch { dropped: 5, ..b };
        assert!(summary("Alex", &b).ends_with(", 5 dropped (more than 4096 waiting)"));
    }
}

/// API 65 through the quiet routing: a cancelled or replied line is dropped
/// (nothing runs, nothing answers), an allowed one runs.
#[cfg(all(test, feature = "mods"))]
mod quiet_dispatch_tests {
    use crate::game::execution_role::ExecutionRole;
    use crate::game::server_mods::engine_test_support::{dispatch_game, packets, set_mode};

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn quiet_routing_drops_cancelled_and_replied_lines() {
        let mut game = dispatch_game(ExecutionRole::IntegratedServer);
        game.set_allow_commands(true);
        let mut host = crate::game::lan::LanHost::engine_test_host(true);
        let rx = host.connect_engine_test_guest(1, "Alex", 2);
        game.lan = Some(host);

        // Control: an allowed quiet mod command runs — it sets the fixture's
        // gate on `list`.
        assert!(game.run_mod_quiet_line(1, "command65", "command65 only:list"));
        let _ = packets(&rx);

        // The gate is live: the guest's quiet `list` is cancelled — dropped,
        // and the guest hears nothing.
        assert!(!game.run_quiet_line(1, "list"));
        assert!(packets(&rx).is_empty(), "a cancelled quiet line answered");

        // A quiet mod command behind the gate is dropped without running.
        assert!(!game.run_mod_quiet_line(1, "command65", "command65 off"));
        // The gate is still on: had `command65 off` run, this line would now
        // execute.
        assert!(!game.run_quiet_line(1, "list"));
        assert!(packets(&rx).is_empty());

        // Replied: the answer itself is dropped on the quiet path (the hook's
        // broadcast of hearing the dispatch is not), and the command does not
        // run.
        set_mode(&mut game, "");
        assert!(!game.run_quiet_line(1, "reply65"));
        let seen = packets(&rx);
        assert!(
            seen.iter().any(|p| p.contains("dispatch reply65")),
            "the hook did not hear the dispatch: {seen:?}"
        );
        assert!(
            seen.iter().all(|p| !p.contains("fixture reply")),
            "a quiet line answered: {seen:?}"
        );

        // With the hook off the same line runs: the false above was the
        // decision, not the line failing on its own.
        set_mode(&mut game, "off");
        assert!(game.run_quiet_line(1, "list"));
    }
}
