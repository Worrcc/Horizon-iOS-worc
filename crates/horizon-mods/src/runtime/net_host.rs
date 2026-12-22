//! API 42: cross-mod messages between running server mods.
use super::*;
use server_bindings::horizon::mods::net;

const MAX_NAMES: usize = 16;
const MAX_DATA: usize = 65536;

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

#[derive(Default)]
pub(super) struct ProviderPool {
    runs: HashMap<String, (usize, Running)>,
    /// Providers that trapped under `net.call-mod`; their stopped run is kept
    /// until `restore_providers` puts it back through [`Mods::stop_entry`].
    failed: Vec<(usize, Running, String)>,
}
pub(super) type Providers = Arc<Mutex<ProviderPool>>;

impl Mods {
    pub(super) fn lend_providers(&mut self, caller: usize) {
        let mut pool = self.net_calls.lock().unwrap();
        for (i, entry) in self.entries.iter_mut().enumerate() {
            if i != caller
                && let Some(mut run) = entry.run.take()
            {
                run.store.data_mut().snapshot = self.snapshot.clone();
                pool.runs.insert(run.store.data().id.clone(), (i, run));
            }
        }
    }
    pub(super) fn restore_providers(&mut self) {
        let (runs, failed) = {
            let mut pool = self.net_calls.lock().unwrap();
            let runs: Vec<_> = pool.runs.drain().map(|(_, run)| run).collect();
            let failed: Vec<_> = pool.failed.drain(..).collect();
            (runs, failed)
        };
        for (i, run) in runs {
            self.entries[i].run = Some(run);
        }
        for (i, run, error) in failed {
            // The failed provider's run was taken out of its entry by
            // `lend_providers`; put it back so the one stop path can clean up
            // its outputs, attachments, wearables, lookup and edits.
            if self.entries[i].run.is_none() {
                self.entries[i].run = Some(run);
            }
            self.stop_entry(i, error);
        }
    }
}

impl net::Host for State {
    fn call_mod(
        &mut self,
        to: String,
        method: String,
        data: Vec<u8>,
    ) -> Result<Option<Vec<u8>>, String> {
        if !self.server || !self.net_allowed {
            return Err("net capability required on server".into());
        }
        if !channel_host::allowance(&mut self.request_budget, self.snapshot.tick, 16) {
            return Err("at most 16 provider requests per mod per tick".into());
        }
        if self.in_request {
            return Err("nested provider requests are forbidden".into());
        }
        if !name_ok(&method) || data.len() > 4096 {
            return Err("invalid provider method or payload exceeds 4096 bytes".into());
        }
        let (i, mut run) = self
            .net_calls
            .lock()
            .map_err(|_| "providers unavailable")?
            .runs
            .remove(&to)
            .ok_or("provider stopped, busy, or unavailable during init")?;
        let callback = match &run.hooks {
            Hooks::Server(m, _) if run.store.data().net_allowed => m.request,
            _ => None,
        };
        let energy_before = self
            .energy_ledger
            .lock()
            .map_err(|_| "energy reservations unavailable")?
            .clone();
        let fluids_before = self
            .fluid_ledger
            .lock()
            .map_err(|_| "fluid reservations unavailable")?
            .clone();
        let inventory_before = capture_inventory_snapshot(&self.inventories);
        let result = if let Some(f) = callback {
            if !channel_host::allowance(
                &mut run.store.data_mut().incoming_budget,
                self.snapshot.tick,
                16,
            ) {
                Ok(Err(
                    "at most 16 incoming provider requests per mod per tick".into(),
                ))
            } else {
                run.store.data_mut().in_request = true;
                run.store.data_mut().storage_budget = STORAGE_WRITE_BUDGET;
                run.store.data_mut().container.reset_budget();
                let mode = run.store.data().call_budget.mode;
                mode.start(&mut run.store, FUEL_EVENT).and_then(|()| {
                    let (reply,) = f.call(&mut run.store, (self.id.clone(), method, data))?;
                    Ok(if reply.as_ref().is_some_and(|r| r.len() > 4096) {
                        Err("provider reply exceeds 4096 bytes".into())
                    } else {
                        Ok(reply)
                    })
                })
            }
        } else {
            Ok(Ok(None))
        };
        run.store.data_mut().in_request = false;
        match result {
            Ok(reply) => {
                if reply.is_ok() {
                    self.out.absorb(&mut run.store.data_mut().out);
                } else {
                    run.store.data_mut().out.clear();
                    *self
                        .energy_ledger
                        .lock()
                        .map_err(|_| "energy reservations unavailable")? = energy_before;
                    *self
                        .fluid_ledger
                        .lock()
                        .map_err(|_| "fluid reservations unavailable")? = fluids_before;
                    restore_inventory_snapshot(&self.inventories, inventory_before);
                }
                self.net_calls
                    .lock()
                    .map_err(|_| "providers unavailable")?
                    .runs
                    .insert(to, (i, run));
                reply
            }
            Err(error) => {
                *self
                    .energy_ledger
                    .lock()
                    .map_err(|_| "energy reservations unavailable")? = energy_before;
                *self
                    .fluid_ledger
                    .lock()
                    .map_err(|_| "fluid reservations unavailable")? = fluids_before;
                restore_inventory_snapshot(&self.inventories, inventory_before);
                let error = reason(&error);
                self.net_calls
                    .lock()
                    .map_err(|_| "providers unavailable")?
                    .failed
                    .push((i, run, error.clone()));
                Err(error)
            }
        }
    }

    fn register(&mut self, name: String) -> Result<(), String> {
        if !name_ok(&name) {
            return Err("net payload name must be [a-z0-9_.-]{1,64}".into());
        }
        if !self.net_names.contains(&name) {
            if self.net_names.len() >= MAX_NAMES {
                return Err("at most 16 net payload names per mod".into());
            }
            self.net_names.push(name);
        }
        Ok(())
    }

    fn send_to_mod(&mut self, to: String, name: String, data: Vec<u8>) -> Result<(), String> {
        self.send(Some(to), name, data)
    }

    fn send_to_all(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        self.send(None, name, data)
    }
}

impl State {
    fn send(&mut self, to: Option<String>, name: String, data: Vec<u8>) -> Result<(), String> {
        if !self.server {
            return Err("server only".into());
        }
        if !self.net_names.contains(&name) {
            return Err("payload name is not registered by this mod".into());
        }
        if data.len() > MAX_DATA {
            return Err("net payload exceeds 65536 bytes".into());
        }
        if !channel_host::allowance(&mut self.net_budget, self.snapshot.tick, 64) {
            return Err("at most 64 net messages per mod per tick".into());
        }
        self.out.push(Output::NetMessage(NetMessage {
            from: self.id.clone(),
            to,
            name,
            data,
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_names_are_kept_short_and_deduplicated() {
        assert!(name_ok("chest.energy"));
        assert!(!name_ok("Bad Name"));
        assert!(!name_ok(""));
    }
}
