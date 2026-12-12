//! The Crow launcher writes the Microsoft account to the keychain. Horizon reads it at
//! launch, renews it in the background, and shows the player's skin head on the title screens.
//! There is no sign-in button or account alert. State survives the startup menu's transition
//! to the game.
#![cfg_attr(not(target_os = "ios"), allow(dead_code))]
use horizon_client::{
    hud::{HudAtlas, HudBatch},
    hud_layout,
    msa::{self, Stored},
    skins, tab_list,
    touch_controls::{Button, Layout},
};
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, TryRecvError, channel},
};

/// The keychain item holding the account (`Stored` as JSON).
const KEY: &str = "microsoft-account";

#[derive(Default)]
struct State {
    uuid: Option<u128>,
    skin: Option<String>,
    skin_fetch: Option<Receiver<Result<Option<String>, String>>>,
    renewing: Option<Receiver<Result<Stored, String>>>,
}

impl State {
    fn load_skin(&mut self, stored: &Stored) {
        let Some(session) = stored.session() else {
            return;
        };
        self.uuid = Some(session.uuid);
        let (send, receive) = channel();
        match std::thread::Builder::new()
            .name("Account skin".into())
            .spawn(move || {
                let _ = send.send(msa::skin_url(session.access_token()));
            }) {
            Ok(_) => self.skin_fetch = Some(receive),
            Err(e) => log::warn!("Horizon: could not start account skin lookup: {e}"),
        }
    }
}

thread_local! {
    static STATE: RefCell<State> = const { RefCell::new(State {
        uuid: None, skin: None, skin_fetch: None, renewing: None,
    }) };
}

/// At launch: the kept account plays at once if its Minecraft token is still good, else it is
/// renewed in the background.
#[cfg(target_os = "ios")]
pub(super) fn start() {
    let Some(stored) = horizon_ios::keychain::get(KEY).and_then(|t| Stored::from_json(&t)) else {
        return;
    };
    if stored.fresh() {
        use_account(&stored);
        STATE.with_borrow_mut(|s| s.load_skin(&stored));
        return;
    }
    let Some(client_id) = msa::client_id() else {
        return;
    };
    let (send, receive) = channel();
    let spawned = std::thread::Builder::new()
        .name("Microsoft sign-in".into())
        .spawn(move || {
            let _ = send.send(stored.renew(&client_id));
        });
    match spawned {
        Ok(_) => STATE.with_borrow_mut(|s| s.renewing = Some(receive)),
        Err(e) => log::warn!("Horizon: could not start Microsoft account renewal: {e}"),
    }
}

/// The account plays from now on: online-mode servers see it. A session set earlier in this run
/// stays (`auth::set_current` takes the first).
fn use_account(stored: &Stored) {
    match stored.session() {
        Some(session) => {
            log::info!("Horizon: signed in as {}", stored.name);
            horizon_client::auth::set_current(session);
        }
        None => log::warn!("Horizon: the kept Microsoft account is not usable"),
    }
}

fn keep(stored: &Stored) {
    if let Err(e) = horizon_ios::keychain::set(KEY, &stored.to_json()) {
        log::warn!("Horizon: the Microsoft account is not kept for next time: {e}");
    }
}

/// Once a frame: receive account renewal and skin profile results without showing alerts.
pub(super) fn update() {
    STATE.with_borrow_mut(|s| {
        if let Some(renewing) = &s.renewing {
            match renewing.try_recv() {
                Ok(Ok(stored)) => {
                    keep(&stored);
                    use_account(&stored);
                    s.load_skin(&stored);
                    s.renewing = None;
                }
                Ok(Err(e)) => {
                    log::warn!("Horizon: the Microsoft account was not renewed: {e}");
                    s.uuid = None;
                    s.skin = None;
                    s.renewing = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    log::warn!("Horizon: Microsoft account renewal stopped");
                    s.uuid = None;
                    s.skin = None;
                    s.renewing = None;
                }
            }
        }
        if let Some(receive) = &s.skin_fetch {
            match receive.try_recv() {
                Ok(result) => {
                    match result {
                        Ok(url) => s.skin = url,
                        Err(e) => log::warn!("Horizon: could not fetch account skin: {e}"),
                    }
                    s.skin_fetch = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    log::warn!("Horizon: account skin lookup stopped");
                    s.skin_fetch = None;
                }
            }
        }
    });
}

impl super::Game<'_> {
    pub(super) fn update_account_skin(&mut self) {
        STATE.with_borrow_mut(|s| {
            let (Some(uuid), Some(url)) = (s.uuid, s.skin.as_deref()) else {
                return;
            };
            match self
                .skin_downloads
                .borrow_mut()
                .state(skins::Kind::Skin, url)
            {
                skins::Download::Failed => {
                    log::warn!("Horizon: account skin download failed");
                    s.skin = None;
                    return;
                }
                skins::Download::Pending => return,
                skins::Download::Ready => {}
            }
            if let Some(hash) = skins::texture_hash(url) {
                self.face_skin(uuid, &skins::skin_location(&hash));
            }
        });
        self.flush_skin_slots();
    }
}

pub(super) fn draw_head(batch: &mut HudBatch, atlas: &HudAtlas, layout: &Layout) {
    STATE.with_borrow(|s| {
        let Some(uuid) = s.uuid else { return };
        let skin = s
            .skin
            .as_deref()
            .and_then(skins::texture_hash)
            .map(|hash| skins::skin_location(&hash));
        let skin = skin
            .as_deref()
            .filter(|skin| atlas.sprites.contains_key(*skin))
            .unwrap_or_else(|| tab_list::default_skin(uuid));
        let mut draws = Vec::new();
        let [x, y, _, _] = layout.button(Button::Pause);
        tab_list::face(
            &mut draws,
            skin,
            (x + 2.0) as i32,
            (y + 2.0) as i32,
            16,
            true,
            false,
            u32::MAX,
        );
        hud_layout::paint(batch, atlas, &draws);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_title_head_is_inside_top_row_and_below_back() {
        let mut atlas =
            HudAtlas::fonts(std::path::Path::new("/nonexistent-account-head-test")).unwrap();
        atlas.sprites.insert(
            tab_list::default_skin(42).into(),
            horizon_client::hud::Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 64,
                h: 64,
            },
        );
        STATE.with_borrow_mut(|s| {
            *s = State {
                uuid: Some(42),
                ..State::default()
            }
        });
        for size in [[1280, 720], [2532, 1170]] {
            let mut batch = HudBatch::new(size);
            let layout = Layout {
                width: batch.width,
                height: batch.height,
                main_hand_left: false,
            };
            draw_head(&mut batch, &atlas, &layout);
            assert_eq!(batch.vertices.len(), 12, "face and hat both draw");
            for vertex in &batch.vertices {
                let [x, y] = vertex.pos;
                assert!((layout.width - 24.0..=layout.width - 4.0).contains(&x));
                assert!((54.0..=74.0).contains(&y));
            }
        }
        STATE.with_borrow_mut(|s| *s = State::default());
    }

    #[test]
    fn skin_profile_failure_keeps_default_and_failed_renewal_hides_head() {
        let (send, receive) = channel();
        STATE.with_borrow_mut(|s| {
            *s = State {
                uuid: Some(42),
                skin_fetch: Some(receive),
                ..State::default()
            }
        });
        send.send(Err("offline".into())).unwrap();
        update();
        STATE.with_borrow(|s| {
            assert_eq!(s.uuid, Some(42));
            assert!(s.skin.is_none());
            assert!(s.skin_fetch.is_none());
        });
        let (send, receive) = channel();
        STATE.with_borrow_mut(|s| s.renewing = Some(receive));
        send.send(Err("expired".into())).unwrap();
        update();
        STATE.with_borrow(|s| assert!(s.uuid.is_none()));
    }

    #[test]
    fn skin_profile_result_reaches_title_state() {
        let (send, receive) = channel();
        STATE.with_borrow_mut(|s| {
            *s = State {
                uuid: Some(42),
                skin_fetch: Some(receive),
                ..State::default()
            }
        });
        let url = "https://textures.minecraft.net/texture/abc";
        send.send(Ok(Some(url.into()))).unwrap();
        update();
        STATE.with_borrow(|s| {
            assert_eq!(s.skin.as_deref(), Some(url));
            assert!(s.skin_fetch.is_none());
        });
    }
}
