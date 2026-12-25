//! A server's players between dimensions.
//!
//! A server holds a level per dimension (game/levels.rs). A player who steps
//! into a Nether or End portal moves to the destination's level, which opens
//! if nobody was there: the portal plans and arrival search pick the exit,
//! and the player hears it as `ServerPlayer.teleport` into
//! another level: a Respawn packet keeping all data, then a teleport to the
//! exit once the destination has loaded around them.

use super::end::GatewayJob;
use super::nether_portal::{PLAYER_DELAY, Plan};
use super::respawn_anchor::RespawnConfig;
use super::{Dim, Game, Mob, boats, lan::LanHost, minecarts};
use horizon_client::{lan::hub::TickCtx, world_spawn::PlayerSpawnFinder};
use horizon_core::{geometry::Vec3, position::BlockPos};
use horizon_protocol::packets::play::{self, Clientbound as C};

/// A trip under way: the player is in the destination's level, whose
/// chunks are loading around `target`.
pub(super) struct Trip {
    conn: u32,
    dim: Dim,
    /// The level the player came from: the vehicle it rides waits there
    /// until the exit is found.
    source: Dim,
    target: Vec3,
    /// Through an End portal.
    end: bool,
    /// The Nether portal plan, whose exit is found or built on arrival.
    plan: Option<Plan>,
    /// The vehicle the player rides, which travels with it
    /// (`Entity.teleportCrossDimension` carries the passengers).
    vehicle: Option<u32>,
    /// Through an End gateway, within the level: its exit, found or built
    /// on arrival.
    gateway: Option<GatewayJob>,
    /// A respawn at this point outside the Overworld, resolved through its
    /// block on arrival.
    respawn: Option<RespawnConfig>,
    /// A respawn at the world spawn, moved onto a free column within the
    /// respawn radius once the chunks around it have loaded.
    world_spawn: bool,
    /// The search for that column while a candidate's chunk loads.
    finder: Option<PlayerSpawnFinder>,
    /// Sent by a command: the player is already where it goes.
    placed: bool,
    /// The level the player left for another one: the mods are told they
    /// changed dimension when the trip ends (`tell_mods_changed_dimension`).
    pub(super) left: Option<Dim>,
    /// A respawn whose position mods hear on arrival; true when the player is
    /// leaving the End.
    pub(super) respawn_event: Option<bool>,
    /// The yaw and pitch of a mod's respawn destination, used as given.
    pub(super) facing: Option<(f32, f32)>,
}

/// A vehicle a player rides: an animal, a boat or a minecart. It travels
/// with the player through a portal (`Entity.teleportCrossDimension` carries
/// the passengers, and they ride the vehicle that is recreated in the other
/// dimension).
trait Rideable {
    fn id(&self) -> u32;
    /// The vehicle stands where its rider arrives, with the motion it crossed
    /// with (none for the kinds that keep none).
    fn arrive(&mut self, at: Vec3, yaw: f32, motion: Vec3);
}

impl Rideable for Mob {
    fn id(&self) -> u32 {
        self.id
    }
    fn arrive(&mut self, at: Vec3, yaw: f32, _motion: Vec3) {
        self.position = at;
        self.previous = at;
        self.velocity = Vec3::ZERO;
        self.yaw = yaw;
        self.previous_yaw = yaw;
        self.fall_distance = 0.0;
    }
}

impl Rideable for boats::Boat {
    fn id(&self) -> u32 {
        self.id
    }
    fn arrive(&mut self, at: Vec3, yaw: f32, _motion: Vec3) {
        self.position = at;
        self.previous = at;
        self.velocity = Vec3::ZERO;
        self.yaw = yaw;
        self.previous_yaw = yaw;
        self.delta_rotation = 0.0;
    }
}

impl Rideable for minecarts::Minecart {
    fn id(&self) -> u32 {
        self.id
    }
    fn arrive(&mut self, at: Vec3, yaw: f32, motion: Vec3) {
        self.position = at;
        self.previous = at;
        // `PositionMoveRotation.of(this)` takes the cart's `getKnownMovement`
        // (`OldMinecartBehavior` clamps it to 0.4 either way along x and z):
        // it rolls on at that speed instead of arriving at rest.
        self.velocity = Vec3::new(
            motion.x.clamp(-0.4, 0.4),
            motion.y,
            motion.z.clamp(-0.4, 0.4),
        );
        self.yaw = yaw;
        self.previous_yaw = yaw;
    }
}

/// The vehicle `id` leaves the level it is in, at the point its rider
/// arrives. It keeps its entity id, so the ride is never broken.
/// A guest leaving for another level leaves its fishing hook behind in the
/// old one, where vanilla's hook stays until its distance check ends it. A
/// guest's hook lives on the guest here, so it ends now: it must not act on
/// the blocks of the level the guest arrives in.
fn drop_hook(host: &mut LanHost, conn: u32) {
    if let Some(play) = host.play.get_mut(&conn) {
        play.hook = None;
    }
}

fn take_vehicle<T: Rideable>(
    list: &mut Vec<T>,
    id: u32,
    at: Vec3,
    yaw: f32,
    motion: Vec3,
) -> Option<T> {
    let i = list.iter().position(|v| v.id() == id)?;
    let mut v = list.remove(i);
    v.arrive(at, yaw, motion);
    Some(v)
}

/// `TeleportCommand` into another level for a server's player: where, and
/// the rotation it sets (none keeps the player's).
pub(super) struct LevelTeleport {
    pub conn: u32,
    pub dim: Dim,
    pub at: [f64; 3],
    pub rotation: Option<[f32; 2]>,
    /// `TeleportTransition.asPassenger`: the vehicle already moved with its tree.
    pub vehicle: Option<u32>,
}

/// A teleport a command made inside a level: told to the mods once it has
/// reached the hub (`native_player_teleported`).
pub(super) struct TeleportNote {
    pub conn: u32,
    pub uuid: u128,
    pub name: String,
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub dimension: String,
}

/// A player's box: Player's standing dimensions.
const WIDTH: f64 = 0.6;
const HEIGHT: f64 = 1.8;

impl Trip {
    pub(super) fn is(&self, conn: u32) -> bool {
        self.conn == conn
    }
}

impl Game<'_> {
    pub(super) fn gateway_source_chunks(&self) -> Vec<(i32, i32)> {
        self.server_trips
            .iter()
            .filter(|t| t.dim == self.dim)
            .filter_map(|t| t.gateway.and_then(GatewayJob::source_chunk))
            .collect()
    }
    /// Whether `conn` is between two levels: the server leaves its body
    /// alone until it arrives.
    pub(super) fn on_server_trip(&self, conn: u32) -> bool {
        self.server_trips.iter().any(|t| t.conn == conn)
    }

    /// Whether a vehicle waits in `dim` for its rider to arrive elsewhere:
    /// that level stays open until it has moved.
    pub(super) fn vehicle_waits_in(&self, dim: Dim) -> bool {
        self.server_trips
            .iter()
            .any(|t| t.vehicle.is_some() && t.source == dim)
    }

    /// Per server tick in each level, after the guests' own: the arrivals of
    /// the trips into this level, then `Entity.handlePortal` for each player
    /// in it (Nether portals count up their transition time, End portals
    /// take them at once).
    pub(super) fn tick_server_travel(&mut self, host: &mut LanHost) {
        // Outside a server only the respawns at the world spawn wait for chunks.
        self.arrive_server_trips(host);
        if self.options.dedicated.is_none() {
            return;
        }
        self.carry_riders_through_portals(host);
        let conns: Vec<u32> = host
            .hub
            .guests
            .iter()
            .filter(|g| host.hub.here(g) && g.loaded && !g.dead && !g.spectator())
            .map(|g| g.conn)
            .collect();
        for conn in conns {
            if self.on_server_trip(conn) {
                continue;
            }
            // `Entity.portalProcess` and `portalCooldown` are the player's own.
            let mut portal = host.play.entry(conn).or_default().portal;
            std::mem::swap(&mut self.portals.player, &mut portal);
            self.handle_server_portal(host, conn);
            std::mem::swap(&mut self.portals.player, &mut portal);
            host.play.entry(conn).or_default().portal = portal;
        }
    }

    /// The guest's dimension change target, or None when a mod cancels it
    /// (`native_player_portal` and the API 99 travel callback, which may
    /// redirect it: `travel_target`).
    fn server_player_portal_target(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        target: Dim,
        cause: &str,
    ) -> Option<Dim> {
        let Some(g) = host.hub.guest(conn) else {
            return None;
        };
        let (player, name, entity) = (g.uuid, g.name.clone(), g.entity_id);
        let (from, to) = (self.dim.id(), target.id());
        let mut cancel = false;
        self.native_player_portal(player, &name, from, to, cause, &mut cancel);
        if cancel {
            return None;
        }
        self.travel_target(Some(host), entity, "minecraft:player", target)
    }

    /// Where the entity `entity` of type `kind`, about to go to `target`,
    /// goes once the mods' travel callbacks have answered: None when one
    /// cancels, another dimension when one redirects it there.
    pub(super) fn travel_target(
        &mut self,
        host: Option<&mut LanHost>,
        entity: i32,
        kind: &str,
        target: Dim,
    ) -> Option<Dim> {
        let mut redirect = None;
        if !self.wasm_eta_travel(
            host,
            self.dim.id(),
            entity,
            kind,
            target.id(),
            &mut redirect,
        ) {
            return None;
        }
        let nether = self.may_enter(Dim::Nether);
        Some(redirect.map_or(target, |to| redirected(self.dim, target, &to, nether)))
    }

    /// The Nether portal plan of a player at `at` that a mod may have sent to
    /// `target`; None for an End portal's trip, whose destination is fixed.
    fn player_plan(&self, target: Dim, entry: BlockPos, at: Vec3) -> Option<Plan> {
        let plan = self.plan_to(target, entry, at, WIDTH as f32, HEIGHT as f32, true);
        (!plan.end && plan.dim == target).then_some(plan)
    }

    /// `Entity.handlePortal` for one player, whose portal state is in place.
    fn handle_server_portal(&mut self, host: &mut LanHost, conn: u32) {
        let Some(g) = host.hub.guest(conn) else {
            return;
        };
        let (at, invulnerable, sleeping, riding) = (
            Vec3::new(g.position[0], g.position[1], g.position[2]),
            g.creative(),
            g.sleeping,
            g.vehicle.is_some(),
        );
        // Entity.checkInsideBlocks: the Nether portal blocks the box is in.
        // `canUsePortal(false)` is false for a passenger: its vehicle goes
        // through and carries it (`carry_riders_through_portals`).
        if !riding && let Some(pos) = self.nether_portal_inside(at) {
            self.portals.player.set_inside(pos, PLAYER_DELAY);
        }
        // `ServerPlayer.showEndCredits`: the player stays out of the world while the
        // poem rolls, then PERFORM_RESPAWN takes it to its respawn point.
        if host.play.get(&conn).is_some_and(|play| play.won_game) {
            if host
                .play
                .get(&conn)
                .is_some_and(|play| play.respawn_requested)
            {
                let Some(mut target) =
                    self.server_player_portal_target(host, conn, Dim::Overworld, "end_portal")
                else {
                    return;
                };
                if let Some(play) = host.play.get_mut(&conn) {
                    play.respawn_requested = false;
                    play.won_game = false;
                }
                // PlayerRespawnPositionEvent, asked with the configured point.
                self.end_portal_travel = true;
                let point = self
                    .as_guest(host, conn, |g| g.end_destination(target))
                    .flatten();
                self.end_portal_travel = false;
                let moved = match (point, host.hub.guest(conn)) {
                    (Some(p), Some(g)) => {
                        let (name, yaw) = (g.name.clone(), g.yaw);
                        self.mod_respawn_transition(&name, target, [p.x, p.y, p.z], yaw, true)
                    }
                    _ => None,
                };
                if let Some(to) = &moved {
                    target = to.dim;
                }
                // PlayerList.respawn(keepAllPlayerData = true), CHANGED_DIMENSION:
                // PlayerEvent.Clone with `wasDeath` false.
                if let Some(g) = host.hub.guest(conn) {
                    let (uuid, name) = (g.uuid, g.name.clone());
                    self.native_player_clone(uuid, &name, false);
                    self.wasm_player_clone(uuid, &name, false);
                }
                let plan = self.player_plan(target, BlockPos::containing(at), at);
                self.start_server_trip(host, conn, target, plan);
                if let Some(to) = moved
                    && let Some(i) = host.hub.guests.iter().position(|g| g.conn == conn)
                    && let Some(trip) = self.server_trips.iter_mut().find(|t| t.is(conn))
                {
                    trip.target = Vec3::new(to.pos[0], to.pos[1], to.pos[2]);
                    (trip.end, trip.plan) = (false, None);
                    trip.facing = Some((to.yaw, to.pitch));
                    // The client loads around where it stands.
                    host.hub.teleport(i, Some(to.pos));
                }
                #[cfg(feature = "mods")]
                if self.mods.mods.wants_loader_parity()
                    && let Some(trip) = self.server_trips.iter_mut().find(|t| t.is(conn))
                {
                    trip.respawn_event = Some(true);
                }
                self.portals.player.cooldown = 10;
            }
            return;
        }
        let (end_portal, gateway) = self.inside_end_portals(at, WIDTH, HEIGHT);
        if end_portal && !riding {
            // EndPortalBlock.entityInside: the first exit from the End shows the credits.
            if self.dim == Dim::End && !host.hub.guest(conn).is_some_and(|g| g.seen_credits) {
                if let Some(g) = host.hub.guests.iter_mut().find(|g| g.conn == conn) {
                    g.seen_credits = true;
                }
                host.play.entry(conn).or_default().won_game = true;
                // ClientboundGameEventPacket.WIN_GAME.
                host.hub.send_to(
                    conn,
                    &C::GameEvent(play::GameEvent {
                        event: 4,
                        param: 0.0,
                    }),
                );
                return;
            }
            if self.portals.player.cooldown == 0 {
                let target = if self.dim == Dim::End {
                    Dim::Overworld
                } else {
                    Dim::End
                };
                let Some(target) =
                    self.server_player_portal_target(host, conn, target, "end_portal")
                else {
                    return;
                };
                let plan = self.player_plan(target, BlockPos::containing(at), at);
                self.start_server_trip(host, conn, target, plan);
            }
            // Entity.setAsInsidePortal while cooling down restarts the cooldown.
            self.portals.player.cooldown = 10;
            return;
        }
        // EndGatewayBlock.entityInside: a gateway that is not cooling down
        // takes the player at once (no transition time) and cools down
        // (triggerCooldown), even for a player still on its own cooldown.
        if !riding
            && let Some(g) = gateway
            && self.gateway_available(g)
        {
            if self.portals.player.cooldown == 0 {
                let Some(player) = host.hub.guest(conn) else {
                    return;
                };
                let (id, name) = (player.uuid, player.name.clone());
                let mut cancel = false;
                self.native_player_teleport_end_gateway(id, &name, g, &mut cancel);
                if cancel {
                    return;
                }
                let Some(gateway_target) =
                    self.server_player_portal_target(host, conn, self.dim, "end_gateway")
                else {
                    return;
                };
                if gateway_target != self.dim {
                    self.portals.player.cooldown = 10;
                    let plan = self.player_plan(gateway_target, BlockPos::containing(at), at);
                    self.start_server_trip(host, conn, gateway_target, plan);
                    return;
                }
            }
            if self.gateway_enter(g) {
                if self.portals.player.cooldown == 0 {
                    self.start_gateway_trip(host, conn, g);
                }
                // setPortalCooldown: after the trip, or again while cooling down.
                self.portals.player.cooldown = 10;
                return;
            }
        }
        let rule = if invulnerable {
            "players_nether_portal_creative_delay"
        } else {
            "players_nether_portal_default_delay"
        };
        let transition = self.ui.rules.int(rule).max(0);
        let Some(entry) = self
            .portals
            .player
            .handle(!sleeping, transition, PLAYER_DELAY)
        else {
            return;
        };
        let plan = self.portal_plan(entry, at, WIDTH as f32, HEIGHT as f32, true);
        if !self.may_enter(plan.dim) {
            return;
        }
        let Some(target) = self.server_player_portal_target(host, conn, plan.dim, "nether_portal")
        else {
            // The processor already reached its threshold. Forget this attempt
            // so a canceled trip must complete a fresh portal wait before retrying.
            self.portals.player.process = None;
            return;
        };
        // A redirect needs its own plan: scaled for, and arriving as in, `target`.
        let plan = if target == plan.dim {
            Some(plan)
        } else {
            self.player_plan(target, entry, at)
        };
        self.start_server_trip(host, conn, target, plan);
    }

    /// `Entity.handlePortal` of a vehicle server players ride, once through
    /// a portal (a vehicle's transition time is 0): the riders travel with
    /// it and ride it again on arrival (`Entity.teleportCrossDimension`), so
    /// a rider never waits for its own portal delay.
    fn carry_riders_through_portals(&mut self, host: &mut LanHost) {
        for (vehicle, entry) in self.take_carrying(self.dim) {
            let Some(mut plan) = self.vehicle_plan(vehicle, entry, None) else {
                continue;
            };
            if !self.may_enter(plan.dim) {
                continue;
            }
            let riders: Vec<u32> = host
                .hub
                .guests
                .iter()
                .filter(|g| g.vehicle == Some(vehicle) && !self.on_server_trip(g.conn))
                .map(|g| g.conn)
                .collect();
            // Entity.canTeleport: out of the End, every rider has seen the
            // credits.
            if plan.end
                && self.dim == Dim::End
                && riders
                    .iter()
                    .any(|c| !host.hub.guest(*c).is_some_and(|g| g.seen_credits))
            {
                continue;
            }
            // The mods hear the vehicle, which may be redirected, then each
            // rider: they stay together, so any of them can only stop them all.
            let kind = self.portal_traveller(vehicle).map(|t| t.kind);
            let Some(target) = self.travel_target(
                Some(host),
                vehicle as i32,
                &kind.unwrap_or_default(),
                plan.dim,
            ) else {
                continue;
            };
            if target != plan.dim {
                let Some(redirected) = self.vehicle_plan(vehicle, entry, Some(target)) else {
                    continue;
                };
                plan = redirected;
            }
            let stopped = riders.iter().any(|conn| {
                let Some(id) = host.hub.guest(*conn).map(|g| g.entity_id) else {
                    return false;
                };
                self.travel_target(Some(host), id, "minecraft:player", target)
                    .is_none()
            });
            if stopped {
                continue;
            }
            // An End portal's exit is found as a player's (its own respawn
            // point out of the End).
            let (target, plan) = (plan.dim, (!plan.end).then_some(plan));
            for conn in riders {
                self.start_server_trip(host, conn, target, plan);
            }
        }
    }

    /// A Nether portal block a player's box is in.
    fn nether_portal_inside(&self, at: Vec3) -> Option<BlockPos> {
        let w = WIDTH / 2.0 - 1.0e-5;
        let lo = [at.x - w, at.y + 1.0e-5, at.z - w];
        let hi = [at.x + w, at.y + HEIGHT - 1.0e-5, at.z + w];
        for x in lo[0].floor() as i32..=hi[0].floor() as i32 {
            for y in lo[1].floor() as i32..=hi[1].floor() as i32 {
                for z in lo[2].floor() as i32..=hi[2].floor() as i32 {
                    if &*self.block_name([x, y, z]) == "minecraft:nether_portal" {
                        return Some(BlockPos::new(x, y, z));
                    }
                }
            }
        }
        None
    }

    /// The player moves to `target`'s level (opened if nobody was there)
    /// and is told it is there, at the approximate exit, while it loads. The
    /// level whose tick is running is put back in place afterwards.
    pub(super) fn start_server_trip(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        target: Dim,
        plan: Option<Plan>,
    ) {
        let Some(i) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return;
        };
        if target != self.dim {
            drop_hook(host, conn);
        }
        let g = &host.hub.guests[i];
        let from = Vec3::new(g.position[0], g.position[1], g.position[2]);
        let yaw = g.yaw;
        // The vehicle the player rides travels with it: the player is its
        // passenger, and the vehicle is recreated in the other dimension,
        // where they ride it again (`Entity.teleportCrossDimension`). It
        // keeps its entity id, so the ride is never broken.
        let vehicle = g.vehicle.filter(|id| {
            self.mobs.iter().any(|m| m.id == *id)
                || self.boats.iter().any(|b| b.id == *id)
                || self.carts.iter().any(|c| c.id == *id)
        });
        let source = self.dim;
        let end = plan.is_none();
        // Coordinates scale by 8 between the Overworld and the Nether; an
        // End portal has fixed destinations.
        let scale = match (source, target) {
            (Dim::Overworld, Dim::Nether) | (Dim::End, Dim::Nether) => 1.0 / 8.0,
            (Dim::Nether, Dim::Overworld) => 8.0,
            _ => 1.0,
        };
        self.end_portal_travel = end;
        // Leaving the End: the player's own respawn point.
        let own = if end {
            self.as_guest(host, conn, |g| g.end_destination(target))
                .flatten()
        } else {
            None
        };
        let scaled = own
            .or_else(|| self.end_destination(target))
            .unwrap_or(Vec3::new(from.x * scale, from.y, from.z * scale));
        self.end_portal_travel = false;
        if let Err(e) = self.enter_level(Some(host), target) {
            log::error!("could not open {}: {e}", target.id());
            return;
        }
        let destination = match plan {
            Some(plan) => self.arrival_centre(&plan),
            None => scaled,
        };
        let at = [destination.x, destination.y, destination.z];
        let ctx = self.server_ctx();
        // Through a portal: the client waits on its loading screen until
        // the exit is found (`arrive_server_trips`). The cooldown is the one
        // Entity.handlePortal set before the teleport.
        host.hub
            .change_level(i, at, yaw, None, true, PLAYER_DELAY, &ctx);
        self.as_guest(host, conn, |g| {
            g.trigger_dimension(source, target, [from.x, from.y, from.z])
        });
        self.server_trips.push(Trip {
            conn,
            dim: target,
            source,
            target: destination,
            end,
            plan,
            vehicle,
            gateway: None,
            respawn: None,
            world_spawn: false,
            finder: None,
            placed: false,
            left: Some(source),
            respawn_event: None,
            facing: None,
        });
        if let Err(e) = self.enter_level(Some(host), source) {
            log::error!("could not reopen {}: {e}", source.id());
        }
    }

    /// A respawned player waits at its point outside the Overworld for the
    /// level to load around it.
    pub(super) fn respawn_trip(&mut self, conn: u32, config: RespawnConfig) {
        let [x, y, z] = config.pos;
        self.server_trips.push(Trip {
            conn,
            dim: config.dim,
            source: self.dim,
            target: Vec3::new(f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5),
            end: false,
            plan: None,
            vehicle: None,
            gateway: None,
            respawn: Some(config),
            world_spawn: false,
            finder: None,
            placed: false,
            left: None,
            respawn_event: None,
            facing: None,
        });
    }

    /// `findRespawnAndUseSpawnBlock` for the player in place, at its point
    /// in the level in place: where it stands up, facing the anchor (with
    /// the deplete sound) or the bed; else the point is forgotten, and the
    /// caller tells the player (`Hub::missing_respawn_block`).
    pub(super) fn resolve_server_respawn(&mut self, config: RespawnConfig) -> Option<(Vec3, f32)> {
        let [x, y, z] = config.pos;
        let anchor = self.is_anchor(self.world.block(x, y, z));
        match self.find_respawn_and_use(config, true) {
            Ok(Some((at, yaw))) => {
                if !config.forced && anchor {
                    let [x, y, z] = config.pos.map(f64::from);
                    self.audio.play(
                        "minecraft:block.respawn_anchor.deplete",
                        Some([x, y, z]),
                        1.0,
                        1.0,
                    );
                }
                Some((at, yaw))
            }
            Ok(None) | Err(_) => {
                let mut cancel = false;
                if let (Some(player), Some(name)) =
                    (self.lan_acting_uuid, self.lan_acting_name.clone())
                {
                    self.native_player_spawn_point_set(
                        player,
                        &name,
                        config.dim.id(),
                        config.pos,
                        "death_reset",
                        &mut cancel,
                    );
                }
                if cancel {
                    return None;
                }
                self.respawn_config = None;
                None
            }
        }
    }

    /// TeleportTransition.createDefault and missingRespawnBlock: the player
    /// waits at the world spawn for its chunks, then PlayerSpawnFinder puts
    /// it on a free column within the respawn radius.
    pub(super) fn world_spawn_trip(&mut self, conn: u32) {
        let Some([x, y, z]) = self.level.world_spawn else {
            return;
        };
        self.server_trips.retain(|t| !t.is(conn));
        self.server_trips.push(Trip {
            conn,
            dim: Dim::Overworld,
            source: self.dim,
            target: Vec3::new(f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5),
            end: false,
            plan: None,
            vehicle: None,
            gateway: None,
            respawn: None,
            world_spawn: true,
            finder: None,
            placed: false,
            left: None,
            respawn_event: None,
            facing: None,
        });
    }

    /// TeleportTransition.missingRespawnBlock: the world spawn, in the
    /// Overworld.
    fn respawn_at_world_spawn(&mut self, host: &mut LanHost, conn: u32) {
        let at = self.level.world_spawn.map_or(
            self.spawn.map_or([0.5, 80.0, 0.5], |s| [s.x, s.y, s.z]),
            |[x, y, z]| [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5],
        );
        self.level_teleports.push(LevelTeleport {
            conn,
            dim: Dim::Overworld,
            at,
            rotation: None,
            vehicle: None,
        });
        self.run_level_teleports(host);
        self.world_spawn_trip(conn);
    }

    /// `TheEndGatewayBlockEntity.getPortalPosition` and the teleport within
    /// the End (keeping the player's motion and look): straight to an exact
    /// exit, else once the destination has loaded around the player, who
    /// waits there (its exit is found among those blocks, or built).
    fn start_gateway_trip(&mut self, host: &mut LanHost, conn: u32, gateway: [i32; 3]) {
        let Some(i) = host.hub.guests.iter().position(|g| g.conn == conn) else {
            return;
        };
        let (job, destination) = self.gateway_job(gateway);
        let at = [destination.x, destination.y, destination.z];
        let player = &host.hub.guests[i];
        if !self.wasm_teleport_allowed(player.entity_id as u32, player.position, at) {
            return;
        }
        // Relative.union(DELTA, ROTATION).
        host.hub.teleport_keeping_motion(i, at);
        if let GatewayJob::Known { exact: true, .. } = job {
            return;
        }
        self.server_trips.push(Trip {
            conn,
            dim: self.dim,
            source: self.dim,
            target: destination,
            end: false,
            plan: None,
            vehicle: None,
            gateway: Some(job),
            respawn: None,
            world_spawn: false,
            finder: None,
            placed: false,
            left: None,
            respawn_event: None,
            facing: None,
        });
    }

    /// The trips into the level in place whose destination has loaded
    /// around their target: the exit (the Nether portal found or built, the
    /// End platform, the Overworld's spawn column) and the teleport there.
    fn arrive_server_trips(&mut self, host: &mut LanHost) {
        let mut k = 0;
        while k < self.server_trips.len() {
            let trip = &self.server_trips[k];
            let Some(i) = host.hub.guests.iter().position(|g| g.conn == trip.conn) else {
                // They left on the way.
                self.server_trips.remove(k);
                continue;
            };
            let (cx, cz) = (
                (trip.target.x.floor() as i32) >> 4,
                (trip.target.z.floor() as i32) >> 4,
            );
            if trip.dim != self.dim
                || !(-2..=2).all(|dz| (-2..=2).all(|dx| self.streaming.is_lit(cx + dx, cz + dz)))
                || trip
                    .gateway
                    .and_then(GatewayJob::source_chunk)
                    .is_some_and(|c| !self.world.chunks.contains_key(&c))
            {
                k += 1;
                continue;
            }
            let mut trip = self.server_trips.remove(k);
            if trip.placed {
                self.tell_mods_changed_dimension(host, trip.conn, trip.left, trip.dim);
                continue;
            }
            // A portal's trip (`start_server_trip`): its client waits to land.
            let portal = trip.end || trip.plan.is_some() || trip.facing.is_some();
            self.resolve_arrivals();
            let yaw = host.hub.guests[i].yaw;
            let (position, yaw) = if let Some((yaw, _)) = trip.facing {
                (trip.target, yaw)
            } else if let Some(config) = trip.respawn {
                match self.as_guest(host, trip.conn, |g| g.resolve_server_respawn(config)) {
                    Some(Some(found)) => found,
                    _ => {
                        host.hub.missing_respawn_block(trip.conn);
                        self.respawn_at_world_spawn(host, trip.conn);
                        // The world spawn's trip is the one that arrives.
                        if let Some(t) = self.server_trips.iter_mut().find(|t| t.is(trip.conn)) {
                            t.respawn_event = trip.respawn_event;
                        }
                        // The move to the world spawn ends the player's move
                        // from the level they left.
                        if let Some(left) = trip.left
                            && let Some(t) = self.server_trips.iter_mut().find(|t| t.is(trip.conn))
                        {
                            t.left = Some(left);
                        }
                        continue;
                    }
                }
            } else if trip.world_spawn {
                // PlayerSpawnFinder.findSpawn around the world spawn.
                let suggestion =
                    [trip.target.x, trip.target.y, trip.target.z].map(|v| v.floor() as i32);
                match self.search_spawn(suggestion, &mut trip.finder) {
                    // The respawn already put the player on this column:
                    // vanilla teleports once, so no second move.
                    Ok(at)
                        if trip.respawn_event.is_none()
                            && host.hub.guests[i].position == [at.x, at.y, at.z] =>
                    {
                        self.tell_mods_changed_dimension(host, trip.conn, trip.left, trip.dim);
                        continue;
                    }
                    Ok(at) => (at, yaw),
                    Err(chunk) => {
                        self.spawn_wait.push(chunk);
                        self.server_trips.insert(k, trip);
                        k += 1;
                        continue;
                    }
                }
            } else if let Some(job) = trip.gateway {
                match self.resolve_gateway(job, trip.target) {
                    Ok(at) => (at, yaw),
                    Err(e) => {
                        log::error!("End gateway exit: {e}");
                        (trip.target, yaw)
                    }
                }
            } else if trip.end {
                let arrival = match self.as_guest(host, trip.conn, |g| {
                    g.end_arrival(trip.target, &mut trip.finder)
                }) {
                    Some(arrival) => arrival,
                    None => self.end_arrival(trip.target, &mut trip.finder),
                };
                match arrival {
                    Ok(Some((at, turned))) => {
                        // EndPortalBlock.getPortalDestination: PLACE_PORTAL_TICKET.
                        self.place_portal_ticket(Self::chunk_of(at));
                        (at, turned.unwrap_or(yaw))
                    }
                    Ok(None) => {
                        self.server_trips.insert(k, trip);
                        k += 1;
                        continue;
                    }
                    Err(e) => {
                        log::error!("End arrival: {e}");
                        (trip.target, yaw)
                    }
                }
            } else {
                let exit = trip
                    .plan
                    .as_ref()
                    .and_then(|plan| self.nether_exit_portal(plan));
                match (trip.plan, exit) {
                    (Some(plan), Some(exit)) => {
                        let (at, rotation) = self.arrival(&plan, exit);
                        (at, yaw + rotation)
                    }
                    _ => (trip.target, yaw),
                }
            };
            let position = match trip.respawn_event {
                Some(from_end) => {
                    let [x, y, z] = self.respawn_position_event(
                        &host.hub.guests[i].name,
                        trip.dim,
                        [position.x, position.y, position.z],
                        from_end,
                    );
                    Vec3::new(x, y, z)
                }
                None => position,
            };
            // The vehicle the player rode comes with it, and waits for it
            // where it arrives (`Entity.teleportCrossDimension` carries the
            // passengers).
            if let Some(vehicle) = trip.vehicle {
                self.arrive_vehicle(trip.source, vehicle, position, yaw);
            }
            // Player.getDimensionChangingDelay.
            host.play.entry(trip.conn).or_default().portal.cooldown = 10;
            let g = &mut host.hub.guests[i];
            g.yaw = yaw;
            if let Some((_, pitch)) = trip.facing {
                g.pitch = pitch;
            }
            // A new body at the exit: no fall distance or motion carried over,
            // but the player's attributes (ServerPlayer.teleport keeps the entity).
            g.new_body(true);
            let at = [position.x, position.y, position.z];
            if portal {
                host.hub.land(i, at);
            } else {
                host.hub.teleport(i, Some(at));
            }
            self.tell_mods_changed_dimension(host, trip.conn, trip.left, trip.dim);
        }
    }

    /// NeoForge PlayerRespawnPositionEvent: where the respawning player
    /// arrives once mods have answered.
    pub(super) fn respawn_position_event(
        &mut self,
        name: &str,
        dim: Dim,
        at: [f64; 3],
        from_end: bool,
    ) -> [f64; 3] {
        #[cfg(feature = "mods")]
        return self
            .mods
            .mods
            .loader_respawn_position(name, dim.id(), at, from_end);
        #[cfg(not(feature = "mods"))]
        {
            let _ = (name, dim, from_end);
            at
        }
    }

    /// The vehicle the player rode arrives with it, at the point the player
    /// arrives: it keeps its entity id, so the ride is never broken
    /// (`Entity.teleportCrossDimension` recreates the vehicle in the other
    /// dimension, and its passengers ride it again).
    fn arrive_vehicle(&mut self, source: Dim, id: u32, at: Vec3, yaw: f32) {
        let motion = self
            .portals
            .carried_motion
            .remove(&id)
            .unwrap_or(Vec3::ZERO);
        let Some(parked) = self.levels.parked_mut(source) else {
            return;
        };
        if let Some(b) = take_vehicle(&mut parked.boats, id, at, yaw, motion) {
            self.boats.push(b);
        } else if let Some(c) = take_vehicle(&mut parked.carts, id, at, yaw, motion) {
            self.carts.push(c);
        } else if let Some(m) = take_vehicle(&mut parked.mobs, id, at, yaw, motion) {
            self.mobs.push(m);
        } else {
            return;
        }
        // Its memory (its UUID and the compound it was loaded with) moves
        // with it, so it is saved in this level as it was in the other.
        self.move_entity_memory(source, id);
        // The vehicle that came through a portal does not go back through it
        // for a while (`Entity.setPortalCooldown`).
        self.set_portal_cooldown(id);
    }

    /// Tells the mods of the teleports a command made inside a level, with
    /// each player's state swapped in: where the move has reached the hub.
    pub(super) fn flush_teleport_notes(&mut self, host: &mut LanHost) {
        for note in std::mem::take(&mut self.teleport_notes) {
            let TeleportNote {
                conn,
                uuid,
                name,
                from,
                to,
                dimension,
            } = note;
            // In place when it is their turn already (as_guest finds them swapped in).
            if self.lan_acting == Some(conn) {
                self.native_player_teleported(uuid, &name, from, to, &dimension);
            } else {
                self.as_guest(host, conn, |g| {
                    g.native_player_teleported(uuid, &name, from, to, &dimension);
                });
            }
        }
    }

    /// The players the command just run sends to another level
    /// (`ServerPlayer.teleport` from TeleportCommand): a Respawn packet
    /// keeping all data and the teleport, with no portal sound. The server
    /// leaves the body alone until the level has loaded around it.
    pub(super) fn run_level_teleports(&mut self, host: &mut LanHost) {
        for t in std::mem::take(&mut self.level_teleports) {
            let Some(i) = host.hub.guests.iter().position(|g| g.conn == t.conn) else {
                continue;
            };
            let source = self.dim;
            if t.dim != source {
                drop_hook(host, t.conn);
            }
            if let Err(e) = self.enter_level(Some(host), t.dim) {
                log::error!("could not open {}: {e}", t.dim.id());
                continue;
            }
            let (uuid, name) = (host.hub.guests[i].uuid, host.hub.guests[i].name.clone());
            let g = &mut host.hub.guests[i];
            let [yaw, pitch] = t.rotation.unwrap_or([g.yaw, g.pitch]);
            let origin = g.position;
            // A new body there: no fall distance or motion carried over, but
            // the player's attributes (ServerPlayer.teleport keeps the entity).
            let passenger_body = if t.vehicle.is_some() {
                g.motion.take()
            } else {
                g.new_body(true);
                None
            };
            let cooldown = host.play.get(&t.conn).map_or(0, |p| p.portal.cooldown);
            let ctx = self.server_ctx();
            host.hub
                .change_level(i, t.at, yaw, Some(pitch), false, cooldown, &ctx);
            let g = &mut host.hub.guests[i];
            g.vehicle = t.vehicle;
            if let Some(mut body) = passenger_body {
                body.position = Vec3::new(t.at[0], t.at[1], t.at[2]);
                g.motion = Some(body);
            }
            self.as_guest(host, t.conn, |g| {
                g.trigger_dimension(source, t.dim, origin);
                // The mods hear the teleport into another level, with the
                // player's state swapped in.
                g.native_player_teleported(uuid, &name, origin, t.at, t.dim.id());
            });
            self.server_trips.retain(|trip| !trip.is(t.conn));
            self.server_trips.push(Trip {
                conn: t.conn,
                dim: t.dim,
                source,
                target: Vec3::new(t.at[0], t.at[1], t.at[2]),
                end: false,
                plan: None,
                // A command teleports the player alone: it is not a
                // passenger any more (`ServerPlayer.teleport`).
                vehicle: None,
                gateway: None,
                respawn: None,
                world_spawn: false,
                finder: None,
                placed: true,
                left: Some(source),
                respawn_event: None,
            facing: None,
            });
            if let Err(e) = self.enter_level(Some(host), source) {
                log::error!("could not reopen {}: {e}", source.id());
            }
        }
    }

    /// `native_player_changed_dimension` for a guest who has ended a move
    /// from the level `left` to the one in place, `to`, with their state
    /// swapped in so that the helpers reach them. Nothing is heard when they
    /// did not leave a level, or ended where they started.
    pub(super) fn tell_mods_changed_dimension(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        left: Option<Dim>,
        to: Dim,
    ) {
        let Some(from) = left.filter(|from| *from != to) else {
            return;
        };
        let Some((uuid, name)) = host.hub.guest(conn).map(|g| (g.uuid, g.name.clone())) else {
            return;
        };
        self.as_guest(host, conn, |g| {
            g.native_player_changed_dimension(uuid, &name, from.id(), to.id());
            g.wasm_changed_dimension(from.id(), to.id());
        });
    }

    /// The hub's view of the server for packets sent outside its own tick.
    pub(super) fn server_ctx(&mut self) -> TickCtx<'_> {
        let spawn = self.spawn.map_or([0.5, 80.0, 0.5], |s| [s.x, s.y, s.z]);
        let clock_rate = self.network_clock_rate();
        TickCtx {
            world: &mut self.world,
            entities: &[],
            next_entity: &mut self.next_entity,
            spawn,
            difficulty: i32::from(self.ui.difficulty),
            difficulty_locked: self.level.difficulty_locked,
            clock_rate,
            tick_rate: self.clock.rate(),
            tick_frozen: self.clock.frozen(),
            tick_steps: self.clock.step_state(),
            collision: Some(self.collision),
            border: &self.border,
            streaming: Some(&self.streaming),
        }
    }
}

/// The dimension a mod's redirect to the id `to` sends a traveller from `from`
/// to `target`: `target` still when `to` is unknown, is the dimension it is
/// in, or is the Nether while the `allow_entering_nether_using_portals` rule
/// keeps it shut (`nether` false).
fn redirected(from: Dim, target: Dim, to: &str, nether: bool) -> Dim {
    [Dim::Overworld, Dim::Nether, Dim::End]
        .into_iter()
        .find(|d| d.id() == to)
        .filter(|d| *d != from && (nether || *d != Dim::Nether))
        .unwrap_or(target)
}

#[cfg(all(test, feature = "mods"))]
#[path = "loader_parity_tests.rs"]
mod loader_parity_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_redirect_obeys_the_nether_rule_and_falls_back_to_the_original_target() {
        let (nether, end) = ("minecraft:the_nether", "minecraft:the_end");
        let to = |from, target, to, open| redirected(from, target, to, open);
        assert!(to(Dim::Overworld, Dim::End, nether, true) == Dim::Nether);
        assert!(to(Dim::Overworld, Dim::End, nether, false) == Dim::End);
        assert!(to(Dim::End, Dim::Overworld, nether, false) == Dim::Overworld);
        assert!(to(Dim::Nether, Dim::Overworld, end, false) == Dim::End);
        for id in ["minecraft:overworld", "other:place", ""] {
            assert!(to(Dim::Overworld, Dim::Nether, id, true) == Dim::Nether);
        }
    }

    /// A minecart a player rides through a portal rolls on at the motion it
    /// crossed with, clamped to 0.4 along x and z (`PositionMoveRotation.of`
    /// takes `OldMinecartBehavior.getKnownMovement`), not at rest. Vanilla
    /// 26.3 sent the client a cart arriving with motion (0.4, 0, 0).
    #[test]
    fn a_minecart_a_player_rides_keeps_its_clamped_motion_through_a_portal() {
        let mut carts = vec![minecarts::Minecart::new(
            3,
            minecarts::CartKind::Rideable,
            Vec3::new(9.9, 100.0, 4.5),
        )];
        let at = Vec3::new(1.5, 100.0, 0.5);
        let cart = take_vehicle(&mut carts, 3, at, 0.0, Vec3::new(1.6, -0.1, -0.7))
            .expect("the cart travels");
        assert_eq!(cart.position, at);
        assert_eq!(cart.velocity, Vec3::new(0.4, -0.1, -0.4));
    }

    /// The vehicle a player rides travels with it through a portal: it
    /// leaves the level the player came from, keeps its entity id (so the
    /// ride is never broken) and stands where its rider arrives
    /// (`Entity.teleportCrossDimension` carries the passengers, and they
    /// ride the vehicle that is recreated in the other dimension).
    #[test]
    fn the_vehicle_a_player_rides_travels_with_it() {
        let mut boats = vec![boats::Boat::new(
            7,
            Arc::from("oak"),
            Vec3::new(0.0, 64.0, 0.0),
            0.0,
        )];
        let mut carts: Vec<minecarts::Minecart> = Vec::new();
        let mut mobs: Vec<Mob> = Vec::new();
        let at = Vec3::new(1.5, 65.0, -2.5);
        let boat = take_vehicle(&mut boats, 7, at, 90.0, Vec3::ZERO)
            .expect("the vehicle the player rides travels with it");
        assert!(
            boats.is_empty(),
            "the vehicle left the level the player came from"
        );
        assert_eq!(boat.id, 7, "the vehicle keeps its entity id");
        assert_eq!(boat.position, at, "it stands where its rider arrives");
        assert_eq!(boat.yaw, 90.0, "it looks where its rider looks");
        assert_eq!(boat.velocity, Vec3::ZERO, "it comes with no motion");
        // A vehicle that is not in the level does not travel.
        assert!(take_vehicle(&mut carts, 9, at, 0.0, Vec3::ZERO).is_none());
        assert!(carts.is_empty());
        assert!(take_vehicle(&mut mobs, 9, at, 0.0, Vec3::ZERO).is_none());
        assert!(mobs.is_empty());
    }
}
