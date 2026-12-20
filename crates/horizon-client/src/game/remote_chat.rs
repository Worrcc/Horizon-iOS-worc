//! Secure chat on a server's client (ClientPacketListener): the chat
//! session made from the account's chat key pair (setKeyPair), signed chat
//! and signed command arguments (sendChat, sendCommand), and the messages
//! the client acknowledges as seen (LastSeenMessagesTracker,
//! markMessageAsProcessed). Without a signed-in
//! account, or on a server that plays the account under another profile
//! (offline mode), there is no session and everything goes unsigned.
use super::{Game, Screen, books::BookScreen, dialogs::ClosedDialog};
use horizon_client::{
    auth::{self, ChatKeyPair},
    chat::ChatAbilities,
    command::{Dispatcher, Registries},
    confirm_screen::Choice,
    hud::HudBatch,
    text::Text,
};
use horizon_protocol::{
    packets::play::{self, Serverbound as S},
    secure_chat::{Body, Encoder, LastSeenTracker, Signature},
};
use std::sync::Arc;
use winit::keyboard::KeyCode;

/// ClientPacketListener.sendChatAcknowledgement's threshold.
const ACK_AFTER: i32 = 64;

/// ClientPacketListener.CommandCheckResult.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CommandCheck {
    NoIssues,
    ParseErrors,
    SignatureRequired,
    PermissionsRequired,
}

/// ClientPacketListener.verifyCommand over the tree the server sent.
fn verify_command(tree: &Dispatcher, registries: &Registries, command: &str) -> CommandCheck {
    let parse = tree.parse(command, registries);
    if !parse.is_valid() {
        return CommandCheck::ParseErrors;
    }
    if !parse.signable_arguments(tree).is_empty() {
        return CommandCheck::SignatureRequired;
    }
    if !tree
        .without_restricted()
        .parse(command, registries)
        .is_valid()
    {
        return CommandCheck::PermissionsRequired;
    }
    CommandCheck::NoIssues
}

/// What the confirmation's first button does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CommandAccept {
    /// openCommandSendConfirmationWindow: the command goes as it is.
    Run,
    /// openSignedCommandSendConfirmationWindow: into the chat box, for the
    /// player to read and send.
    Suggest,
    /// The same with a screen to come back to: on the clipboard.
    Copy,
}

/// The screen a clicked command left, which answering no returns to
/// (openSendConfirmationWindow's `currentScreen`).
pub(super) enum Behind {
    Book(Box<BookScreen>),
    Dialog(ClosedDialog),
}

/// The `ConfirmScreen` of ClientPacketListener.openSendConfirmationWindow.
pub(super) struct CommandPrompt {
    command: String,
    message: &'static str,
    accept: CommandAccept,
    /// A screen is open behind it: the second button says Back, not Cancel.
    over_screen: bool,
    behind: Option<Behind>,
    /// The button Tab or an arrow key moved to.
    focus: Option<usize>,
}

/// `FriendlyByteBuf.readUtf(256)` counts UTF-16 code units, not Unicode scalar
/// values. Keep a whole scalar at the boundary so the wire string is valid.
fn truncate_utf16(content: &str, max_units: usize) -> String {
    let mut units = 0;
    content
        .chars()
        .take_while(|ch| {
            let next = units + ch.len_utf16();
            (next <= max_units).then(|| units = next).is_some()
        })
        .collect()
}

/// A connection's secure chat state, new with every login packet.
#[derive(Default)]
pub(super) struct SecureChat {
    /// LocalChatSession: the key pair it signs with, and its chain.
    session: Option<(Arc<ChatKeyPair>, Encoder)>,
    tracker: LastSeenTracker,
}

impl SecureChat {
    pub(super) fn signed(&self) -> bool {
        self.session.is_some()
    }
    /// handleDeleteChat: a deleted message that is still pending is not
    /// acknowledged.
    pub(super) fn ignore_pending(&mut self, signature: &Signature) {
        self.tracker.ignore_pending(signature);
    }
}

/// The connection state a chat send works on: the secure-chat session and
/// last-seen tracker, the server's command tree and the registries it parses
/// against. The player's own typing and the API-66 mod path share this, so
/// both gates (Chat Delay and the Chat option) and every packet field stay
/// in one place.
struct ChatSender<'a> {
    secure_chat: &'a mut SecureChat,
    chat_tree_received: bool,
    chat_tree: &'a Dispatcher,
    registries: &'a Registries,
}

impl ChatSender<'_> {
    /// ClientPacketListener.sendChat: the last-seen update goes with every
    /// message; the signature only with a chat session.
    fn chat_packet(&mut self, content: &str) -> S {
        let content = truncate_utf16(content, 256);
        let (timestamp, salt) = (auth::now_millis(), salt());
        let chat = &mut *self.secure_chat;
        let seen = chat.tracker.update();
        let signature = chat.session.as_mut().and_then(|(keys, encoder)| {
            sign(
                keys,
                encoder,
                &Body {
                    content: &content,
                    timestamp,
                    salt,
                    last_seen: &seen.last_seen,
                },
            )
        });
        S::Chat(play::Chat {
            message: content,
            timestamp,
            salt,
            signature: signature.map(|s| s.to_vec()),
            last_seen: seen.update,
        })
    }

    /// ClientPacketListener.sendCommand: only a command with signable
    /// arguments is signed; every other command goes unsigned.
    fn command_packet(&mut self, command: &str) -> S {
        let command = command.trim_start_matches('/');
        let arguments: Vec<(String, String)> = if self.chat_tree_received {
            self.chat_tree
                .parse(command, self.registries)
                .signable_arguments(self.chat_tree)
        } else {
            Vec::new()
        };
        if arguments.is_empty() {
            return S::ChatCommand(play::ChatCommand {
                command: command.to_owned(),
            });
        }
        let (timestamp, salt) = (auth::now_millis(), salt());
        let chat = &mut *self.secure_chat;
        let seen = chat.tracker.update();
        let mut signatures = Vec::new();
        if let Some((keys, encoder)) = chat.session.as_mut() {
            for (name, value) in arguments {
                let body = Body {
                    content: &value,
                    timestamp,
                    salt,
                    last_seen: &seen.last_seen,
                };
                if let Some(signature) = sign(keys, encoder, &body) {
                    signatures.push((name, signature.to_vec()));
                }
            }
        }
        S::ChatCommandSigned(play::ChatCommandSigned {
            command: command.to_owned(),
            timestamp,
            salt,
            arguments: signatures,
            last_seen: seen.update,
        })
    }

    /// API 66: a mod's line goes through the player's own send path when Chat
    /// Delay is off and the Chat option allows chat; otherwise nothing is sent.
    fn mod_chat_packet(
        &mut self,
        chat_delay_ms: i64,
        abilities: ChatAbilities,
        text: &str,
    ) -> Option<S> {
        if chat_delay_ms != 0 || !abilities.allows(text) {
            return None;
        }
        Some(self.chat_packet(text.trim()))
    }

    /// API 66: a mod's command is accepted only with the server's tree and a
    /// fully valid parse that needs no signature and no restricted node; it
    /// goes unsigned (the player did not type any message arguments). Chat
    /// Delay and the Chat option refuse it first.
    fn mod_command_packet(
        &mut self,
        chat_delay_ms: i64,
        abilities: ChatAbilities,
        line: &str,
    ) -> Option<S> {
        if chat_delay_ms != 0 {
            return None;
        }
        let command = line.trim().trim_start_matches('/');
        if command.is_empty() || !abilities.allows(&format!("/{command}")) {
            return None;
        }
        if self.chat_tree_received
            && verify_command(self.chat_tree, self.registries, command) == CommandCheck::NoIssues
        {
            Some(self.command_packet(command))
        } else {
            None
        }
    }
}

/// Crypt.SaltSupplier.getLong: a SecureRandom long.
fn salt() -> i64 {
    i64::from_be_bytes(random())
}

/// Bytes from the OS. A failure is logged, not hidden: what it leaves is not random.
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    if let Err(e) = horizon_protocol::crypto::random_bytes(&mut bytes) {
        log::error!("Secure chat has no randomness: {e}");
    }
    bytes
}

/// Encoder.pack; a message that can't be signed goes without, and says so.
fn sign(keys: &ChatKeyPair, encoder: &mut Encoder, body: &Body) -> Option<Signature> {
    let signature = encoder.sign(&keys.private, body);
    if signature.is_none() {
        log::error!("Failed to sign a chat message");
    }
    signature
}

/// UUID.randomUUID: version 4, IETF variant.
fn random_uuid() -> u128 {
    let mut bytes: [u8; 16] = random();
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    u128::from_be_bytes(bytes)
}

impl Game<'_> {
    /// handleLogin: a new session state and signature cache, and prepareKeyPair.
    pub(super) fn remote_chat_login(&mut self) {
        if let Some(r) = self.remote.as_mut() {
            r.secure_chat = SecureChat::default();
            r.signatures = Default::default();
        }
        // Only when the server says it is in online mode (handleLogin).
        if self.remote.as_ref().is_some_and(|r| r.online_mode) {
            if let Some(account) = self.auth() {
                auth::prepare_chat_keys_for(account, true);
            }
            self.update_chat_session();
        }
    }

    /// ClientPacketListener.tick's key refresh (shouldRefreshKeyPair), then
    /// setKeyPair with whatever key pair is ready.
    pub(super) fn tick_chat_session(&mut self) {
        // shouldRefreshKeyPair is asked only once there is a chat session; a
        // first key pair arrives through the join's prepareKeyPair.
        if self
            .remote
            .as_ref()
            .is_some_and(|r| r.logged_in && r.online_mode)
        {
            if self.remote.as_ref().is_some_and(|r| r.secure_chat.signed())
                && let Some(account) = self.auth()
            {
                auth::prepare_chat_keys_for(account, false);
            }
            self.update_chat_session();
        }
    }

    /// setKeyPair: only for the signed-in account's own profile
    /// (isLocalPlayer), and only when the key pair changed: a new session
    /// (random id, chain from link 0) the server hears of at once.
    fn update_chat_session(&mut self) {
        let Some(account) = self.auth() else {
            return;
        };
        let Some(r) = self.remote.as_mut() else {
            return;
        };
        if !r.logged_in || r.profile() != account.uuid {
            return;
        }
        let Some(keys) = auth::chat_keys_for(account.uuid) else {
            return;
        };
        if r.secure_chat
            .session
            .as_ref()
            .is_some_and(|(k, _)| Arc::ptr_eq(k, &keys))
        {
            return;
        }
        let id = random_uuid();
        let packet = S::ChatSessionUpdate(play::ChatSessionUpdate {
            session: id,
            expires_at: keys.public.expires_at,
            key: keys.public.key.clone(),
            key_signature: keys.public.signature.clone(),
        });
        r.secure_chat.session = Some((keys, Encoder::new(account.uuid, id)));
        self.send(packet);
    }

    /// ClientPacketListener.sendChat: the last-seen update goes with every
    /// message; the signature only with a chat session.
    pub(super) fn send_signed_chat(&mut self, content: &str) {
        let packet = {
            let Some(r) = self.remote.as_mut() else {
                return;
            };
            let mut sender = ChatSender {
                secure_chat: &mut r.secure_chat,
                chat_tree_received: r.chat_tree_received,
                chat_tree: &r.chat_tree,
                registries: &self.ui.registries,
            };
            sender.chat_packet(content)
        };
        self.send(packet);
    }

    /// ClientPacketListener.sendCommand: a command with message arguments
    /// (SignableCommand.of over the chat's tree, the server's once it sent one) has each of them signed,
    /// all with the same time, salt and last seen (without a chat session the
    /// signature list is empty, as in vanilla); any other command goes as the
    /// unsigned packet.
    pub(super) fn send_command(&mut self, command: &str) {
        let packet = {
            let Some(r) = self.remote.as_mut() else {
                return;
            };
            let mut sender = ChatSender {
                secure_chat: &mut r.secure_chat,
                chat_tree_received: r.chat_tree_received,
                chat_tree: &r.chat_tree,
                registries: &self.ui.registries,
            };
            sender.command_packet(command)
        };
        self.send(packet);
    }

    /// API 66: a mod's chat line through the player's own send path, refused
    /// while Chat Delay is on or the Chat option hides chat.
    #[cfg(feature = "mods")]
    pub(super) fn send_mod_chat(&mut self, text: &str) {
        let (delay, abilities) = (self.chat_delay_ms(), self.chat_abilities());
        let packet = {
            let Some(r) = self.remote.as_mut() else {
                return;
            };
            let mut sender = ChatSender {
                secure_chat: &mut r.secure_chat,
                chat_tree_received: r.chat_tree_received,
                chat_tree: &r.chat_tree,
                registries: &self.ui.registries,
            };
            sender.mod_chat_packet(delay, abilities, text)
        };
        if let Some(packet) = packet {
            self.send(packet);
        }
    }

    /// A mod's unattended command may use the player's permissions, but it
    /// must not make the player sign arguments they did not enter. Require
    /// the server's dispatcher and accept only a fully valid unsigned parse,
    /// and refuse while Chat Delay is on or the Chat option hides commands.
    #[cfg(feature = "mods")]
    pub(super) fn send_mod_command(&mut self, command: &str) {
        let (delay, abilities) = (self.chat_delay_ms(), self.chat_abilities());
        let packet = {
            let Some(r) = self.remote.as_mut() else {
                return;
            };
            let mut sender = ChatSender {
                secure_chat: &mut r.secure_chat,
                chat_tree_received: r.chat_tree_received,
                chat_tree: &r.chat_tree,
                registries: &self.ui.registries,
            };
            sender.mod_command_packet(delay, abilities, command)
        };
        if let Some(packet) = packet {
            self.send(packet);
        }
    }

    /// ClientPacketListener.sendUnattendedCommand: a command the player
    /// didn't type (a clicked chat line, a dialog's button, a mod's command)
    /// goes unsigned when `verify_command` has no issue with it. Any other
    /// asks first, and one with a message argument is never sent from here:
    /// the player can only send it themselves, from the chat box. So neither
    /// a server nor a mod can have the player sign a message they never saw.
    pub(super) fn send_unattended_command(&mut self, command: &str) {
        let command = command.trim();
        let command = command.strip_prefix('/').unwrap_or(command);
        if command.is_empty() || !self.chat_abilities().allows(&format!("/{command}")) {
            return;
        }
        let Some(r) = self.remote.as_ref() else {
            return;
        };
        // Vanilla's dispatcher is empty until the server sends its tree.
        let check = if r.chat_tree_received {
            verify_command(&r.chat_tree, &self.ui.registries, command)
        } else {
            CommandCheck::ParseErrors
        };
        // screenAfterCommand: what stays once it has run, a dialog included.
        let over_screen = self.screen != Screen::Playing || self.dialog_open();
        let (message, accept) = match check {
            CommandCheck::NoIssues => {
                self.send(S::ChatCommand(play::ChatCommand {
                    command: command.to_owned(),
                }));
                return;
            }
            CommandCheck::ParseErrors => (
                "multiplayer.confirm_command.parse_errors",
                CommandAccept::Run,
            ),
            CommandCheck::PermissionsRequired => (
                "multiplayer.confirm_command.permissions_required",
                CommandAccept::Run,
            ),
            CommandCheck::SignatureRequired => (
                "multiplayer.confirm_command.signature_required",
                if over_screen {
                    CommandAccept::Copy
                } else {
                    CommandAccept::Suggest
                },
            ),
        };
        self.command_prompt = Some(CommandPrompt {
            command: command.to_owned(),
            message,
            accept,
            over_screen,
            behind: None,
            focus: None,
        });
        self.capture(false);
    }

    /// The command just clicked left this screen: if it asks, no returns there.
    pub(super) fn command_prompt_returns_to(&mut self, behind: Behind) {
        if let Some(prompt) = self.command_prompt.as_mut() {
            prompt.behind = Some(behind);
            prompt.over_screen = true;
        }
    }

    /// The translation key of the open confirmation's message.
    pub(super) fn command_prompt_message(&self) -> Option<&'static str> {
        self.command_prompt.as_ref().map(|p| p.message)
    }

    /// The confirmation's title, the command in yellow in its message, and
    /// its two buttons.
    fn command_prompt_layout(&self, prompt: &CommandPrompt, size: (f32, f32)) -> Choice {
        let command = Text::literal(&prompt.command).with_color(0xFF_FF55);
        let mut choice = Choice::new(
            &self.gui.atlas.font,
            size,
            &Text::translate("multiplayer.confirm_command.title", &[]),
            &Text::translate(prompt.message, &[command]),
            2,
            150.0,
        );
        choice.focus = prompt.focus;
        choice
    }

    pub(super) fn draw_command_prompt(&self, batch: &mut HudBatch) {
        let Some(prompt) = &self.command_prompt else {
            return;
        };
        horizon_client::widgets::begin_screen(|| {
            super::screen_info::confirm(
                "multiplayer/confirm_command",
                &super::screen_info::tr("multiplayer.confirm_command.title", &[]),
                &prompt.command,
            )
        });
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        horizon_client::ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        let labels = [
            Text::translate(
                match prompt.accept {
                    CommandAccept::Run => "multiplayer.confirm_command.run_command",
                    CommandAccept::Suggest => "multiplayer.confirm_command.suggest_command",
                    CommandAccept::Copy => "chat.copy",
                },
                &[],
            ),
            Text::translate(
                if prompt.over_screen {
                    "gui.back"
                } else {
                    "gui.cancel"
                },
                &[],
            ),
        ];
        let layout = self.command_prompt_layout(prompt, (w, h));
        layout.declare_no(1);
        layout.draw(batch, atlas, self.cursor, &labels);
    }

    /// The confirmation's answer; on no, what was behind it is back.
    pub(super) fn answer_command_prompt(&mut self, yes: bool) {
        let Some(prompt) = self.command_prompt.take() else {
            return;
        };
        match (yes, prompt.accept, prompt.behind) {
            (true, CommandAccept::Run, _) => {
                if self.remote.is_some() {
                    self.send(S::ChatCommand(play::ChatCommand {
                        command: prompt.command,
                    }));
                }
            }
            // Gui.openChatAndAddText.
            (true, CommandAccept::Suggest, _) => self.open_chat(&format!("/{}", prompt.command)),
            (true, CommandAccept::Copy, _) => {
                use horizon_client::clipboard::Clipboard;
                self.clipboard.set(&format!("/{}", prompt.command));
            }
            (false, _, Some(Behind::Book(book))) => self.book = Some(*book),
            (false, _, Some(Behind::Dialog(dialog))) => self.reopen_dialog(dialog),
            (false, _, None) => {}
        }
        if self.screen == Screen::Playing && !self.screen_over_playing() {
            self.capture(true);
        }
    }

    /// ConfirmScreen.keyPressed, and what its buttons take from the keyboard
    /// (Screen's focus navigation, AbstractButton's Enter and Space).
    pub(super) fn command_prompt_key(&mut self, key: KeyCode) {
        let (size, shift) = (self.gui_size(), self.has_shift_down());
        let Some(prompt) = &self.command_prompt else {
            return;
        };
        let mut choice = self.command_prompt_layout(prompt, size);
        match key {
            KeyCode::Escape => return self.answer_command_prompt(false),
            KeyCode::Tab => choice.tab(shift),
            KeyCode::ArrowLeft | KeyCode::ArrowRight => choice.arrow(key == KeyCode::ArrowLeft),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                if let Some(button) = choice.pressed() {
                    self.audio.play_button_click();
                    self.answer_command_prompt(button == 0);
                }
                return;
            }
            _ => return,
        }
        let focus = choice.focus;
        if let Some(prompt) = self.command_prompt.as_mut() {
            prompt.focus = focus;
        }
    }

    pub(super) fn command_prompt_click(&mut self) {
        let Some(prompt) = &self.command_prompt else {
            return;
        };
        let pressed = self
            .command_prompt_layout(prompt, self.gui_size())
            .pressed_at(self.cursor);
        if let Some(button) = pressed {
            self.audio.play_button_click();
            self.answer_command_prompt(button == 0);
        }
    }

    /// markMessageAsProcessed, when the chat takes a signed message (past
    /// any Chat Delay): whether it was shown, and an acknowledgement once more
    /// than 64 wait (sendChatAcknowledgement).
    pub(super) fn mark_message_processed(&mut self, signature: &Signature, shown: bool) {
        let Some(r) = self.remote.as_mut() else {
            return;
        };
        let tracker = &mut r.secure_chat.tracker;
        if tracker.add_pending(signature, shown) && tracker.offset() > ACK_AFTER {
            let offset = tracker.take_offset();
            self.send(S::ChatAck(play::ChatAck { offset }));
        }
    }

    /// `ClientPacketListener.sendChatAcknowledgement`, used after a
    /// configuration transition flushes the delayed chat queue.
    pub(super) fn send_chat_acknowledgement(&mut self) {
        let offset = self
            .remote
            .as_mut()
            .map(|r| r.secure_chat.tracker.take_offset())
            .unwrap_or(0);
        if offset > 0 {
            self.send(S::ChatAck(play::ChatAck { offset }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::chat::{ChatAbilities, ChatVisibility};
    use horizon_protocol::rsa::{RsaPrivateKey, SignatureHash};
    use horizon_protocol::secure_chat::{ProfileKey, signed_payload};

    /// A 2048-bit RSA key (the size of a player's chat key, so signatures
    /// are MessageSignature's 256 bytes), the same test key as
    /// `horizon-protocol`'s rsa tests.
    const TEST_CHAT_KEY: &str = "308204bc020100300d06092a864886f70d0101010500048204a6308204a20201000282010100bebf25d067e367ba25767067c0464701a109a37699f90a49e413cfba58694c4e51c317e43ad90b171f08dae88aabe0f51958871becf2e62e65282fbb256b70247aa0a7f186b044db793c379d1a332ccc5b50832b8564cf31282d3229abc982439fa3d8085824a8705b1d0d2a4323e300f1ce266f82f09282bbb77ebcd02da8d11c5f118141671497c3e08201e26764f681f50c84ab1475d57bfdc3f648431dcf9c2fa9e215002093ca4c33fc6986bc7e5e430ee4fb269e6b4d04bfd6bbd9d50c9ded5d04325d298815c22334a31e156eeb18aecffa2f64899c6d344723f93691531d816b440fd12a6ede94cdcfa2b86dd32077ae1be0e39c456b5d2d06aee9350203010001028201001bd2874a3b010b3df65d6c7f61a70e8fe104a62474488454eb50ed758d944c56472c49059804d50e8a0f11592672f424e40dcae54a9e526f557f7358dd982a7b13acefda35ae6bd8c47a0155a7beebaba22d1ff8dee3e9a9cea5ab01b38638bb32e3a3ecf1a8652e40480045d815b9b48750adc009ae1bfcb8334767f488986d2978982f12a06f9763bf9eebfdeb60f617521b0bce0756ec379cab2a22d00176b058fabca90175860f66a0634a0dd4219eba51c8c43ab3abbd2d2de4466bef6a815d84585f3cd76420bceaacd15be37fd9e957869ca25d0644c50e5ad399c05359b455b885ed135d3a63b1f80705def62a29cab8904f5ae5fd0f8cfcc9f2048902818100e0611a0d0009e190af7a99e9070ddcf127b41b578515888e18c555488567c2b3ebf970695e44fc7755580245b191fda81a8f670475a4048304652fb7ea9003b2b9985fafbac9f59695132bc6d6e35a3503f407ac2e6efa8dd736d617fad4946c80aabdcf06ab67da7a5cc4a0d69d9320964dc618feb2fc2cfb39c2e11bd1295902818100d9a0afc08108ba70c0a46bb82f1d8beb12cfd50a106d5483fbdf17a7919e0e1373a4c05c4287256faf7be8c42f1788ec3dd33abead70c4a67ec30ef930800f1bb34f5a762946e6fa3c7e296356d1a1059a7068d2bdac29ef4bd5cd25203ffc1a5d10a9bb1d15f6c72e5c830ff9fe5d2f445ce3da61693e6353a8d8fca7f7a73d02818040ef18f0e62ff5dd3f4b45bb50554cb9657a13e79216173cb8227379d7519de11fcb4222dc2b2ebd022fc4089348e295818a3a8fe9d39b92a6f4f9884a137f5e7ba3831d81faec5db5aaa4a29891970b7ca7648909af0847801ed87a7c168515996ed01b579cc7234d0207cd5c0ea2036e3bf7b6480f58375444f506dc5bfd91028180276aa12a7eb47400440403b6a261f99ba4169c816c2441307e8813a2b80f2681836a8da4a8300e29c260f0f1c78dbdb0fc29abf42939c984566541eb044bcd70b8f36071125cd32cf393ee2f1de46e03b3cb345127256d9af7e34b7ab3f2a2d8ab8e7f0f72df2d8939ee6b969332ecf1c8b2025ae555c884f8fc1600fcf330090281802985deefe6ccc4ceb42bbb1ce9a2ecacea4974f5ba8090ba33049e36d0c43a7c9be2da95fc0bf2c7fb0ec2ee73ee628bfda786afa68c75fa08d996b6c1674a759f7f1ec67d95206d69c4b28234b55933748b7930feb9818fa6944bdbf0258894164706d498d2cf29e241fe1b99ec94021cd29ed8a528ee5cf4fe6e6ddcbd1d97";

    fn hex(text: &str) -> Vec<u8> {
        let digit = |b: u8| match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            _ => panic!("bad hex"),
        };
        text.as_bytes()
            .chunks(2)
            .map(|pair| digit(pair[0]) << 4 | digit(pair[1]))
            .collect()
    }

    fn key_pair() -> Arc<ChatKeyPair> {
        let private = RsaPrivateKey::from_der(&hex(TEST_CHAT_KEY)).unwrap();
        let public = ProfileKey {
            expires_at: i64::MAX,
            key: private.public_der(),
            signature: Vec::new(),
        };
        Arc::new(ChatKeyPair {
            private,
            public,
            refreshed_after: i64::MAX,
        })
    }

    /// A server command tree: `list` is plain, `stop` is restricted, and
    /// `say <message>` has a signable message argument.
    fn server_tree() -> Dispatcher {
        let mut tree = Dispatcher::new();
        let list = tree.literal(0, "list");
        tree.executes(list, "list");
        let stop = tree.literal(0, "stop");
        tree.executes(stop, "stop");
        tree.nodes[stop].restricted = true;
        let say = tree.literal(0, "say");
        let message = tree.argument(
            say,
            "message",
            horizon_client::command::args::ArgType::Message,
        );
        tree.executes(message, "say");
        tree
    }

    fn sender<'a>(
        chat: &'a mut SecureChat,
        tree: &'a Dispatcher,
        registries: &'a Registries,
        chat_tree_received: bool,
    ) -> ChatSender<'a> {
        ChatSender {
            secure_chat: chat,
            chat_tree_received,
            chat_tree: tree,
            registries,
        }
    }

    fn full() -> ChatAbilities {
        ChatAbilities::new(ChatVisibility::Full)
    }
    fn commands_only() -> ChatAbilities {
        ChatAbilities::new(ChatVisibility::System)
    }
    fn hidden() -> ChatAbilities {
        ChatAbilities::new(ChatVisibility::Hidden)
    }

    fn signature_of(packet: &play::Chat) -> Signature {
        packet
            .signature
            .as_deref()
            .expect("a signed chat packet")
            .try_into()
            .expect("a 256-byte signature")
    }

    /// The packet's signature checks against the profile key over the body
    /// vanilla signs (content, timestamp, salt and the seen window).
    fn signed_with(
        keys: &ChatKeyPair,
        profile: u128,
        session: u128,
        index: i32,
        packet: &play::Chat,
        last_seen: &[Signature],
    ) -> bool {
        let body = Body {
            content: &packet.message,
            timestamp: packet.timestamp,
            salt: packet.salt,
            last_seen,
        };
        let payload = signed_payload(profile, session, index, &body);
        keys.private
            .public
            .verify(SignatureHash::Sha256, &payload, &signature_of(packet))
    }

    #[test]
    fn chat_limit_counts_utf16_units() {
        let emojis = "😀".repeat(256);
        assert_eq!(truncate_utf16(&emojis, 256).encode_utf16().count(), 256);
        assert_eq!(truncate_utf16(&emojis, 255).encode_utf16().count(), 254);
        let mixed = format!("{}😀tail", "a".repeat(255));
        assert_eq!(truncate_utf16(&mixed, 256), "a".repeat(255));
    }

    /// The client path of `client-chat.send`: a mod's line is trimmed and
    /// signed with the chat session, its last-seen update rides along, and
    /// Chat Delay or the Chat option refuses it before any session state
    /// changes.
    #[test]
    fn mod_chat_send_is_signed_and_refused_by_delay_and_option() {
        let keys = key_pair();
        let (profile, session) = (0x1111u128, 0x2222u128);
        let tree = server_tree();
        let registries = Registries::default();
        let mut chat = SecureChat {
            session: Some((keys.clone(), Encoder::new(profile, session))),
            tracker: LastSeenTracker::default(),
        };

        // Refused before touching the chain or the tracker.
        assert!(
            sender(&mut chat, &tree, &registries, true)
                .mod_chat_packet(1000, full(), "delayed")
                .is_none(),
            "Chat Delay refuses chat"
        );
        assert!(
            sender(&mut chat, &tree, &registries, true)
                .mod_chat_packet(0, commands_only(), "no chat")
                .is_none(),
            "Commands Only hides chat"
        );
        assert!(
            sender(&mut chat, &tree, &registries, true)
                .mod_chat_packet(0, hidden(), "no chat")
                .is_none(),
            "Hidden hides chat"
        );

        let Some(S::Chat(first)) = sender(&mut chat, &tree, &registries, true).mod_chat_packet(
            0,
            full(),
            "  hello there  ",
        ) else {
            panic!("a signed chat packet");
        };
        assert_eq!(first.message, "hello there", "the line is trimmed");
        assert!(first.timestamp > 0, "the packet carries the send time");
        assert_eq!(first.last_seen.offset, 0);
        assert!(
            signed_with(&keys, profile, session, 0, &first, &[]),
            "the first line signs link 0 over an empty seen window"
        );
        let first_sig = signature_of(&first);

        // Once the line is marked seen, the next packet signs that signature
        // and acknowledges it.
        chat.tracker.add_pending(&first_sig, true);
        let Some(S::Chat(second)) =
            sender(&mut chat, &tree, &registries, true).mod_chat_packet(0, full(), "second")
        else {
            panic!("a second signed chat packet");
        };
        assert_eq!(second.last_seen.offset, 1);
        assert_eq!(
            second
                .last_seen
                .acknowledged
                .iter()
                .map(|b| b.count_ones())
                .sum::<u32>(),
            1,
            "one signature is acknowledged"
        );
        assert!(
            signed_with(&keys, profile, session, 1, &second, &[first_sig]),
            "the second line signs link 1 over the first signature"
        );

        // Without a chat session the same line goes unsigned.
        let mut unsigned = SecureChat::default();
        let Some(S::Chat(packet)) =
            sender(&mut unsigned, &tree, &registries, true).mod_chat_packet(0, full(), "unsigned")
        else {
            panic!("an unsigned chat packet");
        };
        assert_eq!(packet.message, "unsigned");
        assert!(packet.signature.is_none());
    }

    /// The client path of `client-chat.send-command`: a mod's command goes
    /// unsigned only after the server's tree accepts it with no signable
    /// argument and no restricted node; Chat Delay and the Chat option refuse
    /// it too.
    #[test]
    fn mod_commands_are_validated_unsigned_and_refused_by_delay_and_option() {
        let keys = key_pair();
        let (profile, session) = (0x1111u128, 0x2222u128);
        let tree = server_tree();
        let registries = Registries::default();
        let mut chat = SecureChat {
            session: Some((keys.clone(), Encoder::new(profile, session))),
            tracker: LastSeenTracker::default(),
        };

        for (delay, abilities, received, line) in [
            (1000, full(), true, "list"),
            (0, hidden(), true, "list"),
            (0, full(), true, "nosuchcommand"),
            (0, full(), true, "say"),
            (0, full(), true, "say hello"),
            (0, full(), true, "stop"),
            (0, full(), false, "list"),
        ] {
            assert!(
                sender(&mut chat, &tree, &registries, received)
                    .mod_command_packet(delay, abilities, line)
                    .is_none(),
                "{line:?} delay={delay} received={received}"
            );
        }

        // Commands Only allows commands; a valid one is trimmed and goes as
        // the unsigned packet, leaving the chat signing chain untouched.
        let Some(S::ChatCommand(command)) = sender(&mut chat, &tree, &registries, true)
            .mod_command_packet(0, commands_only(), "  list  ")
        else {
            panic!("an unsigned command packet");
        };
        assert_eq!(command.command, "list");

        let Some(S::Chat(packet)) =
            sender(&mut chat, &tree, &registries, true).mod_chat_packet(0, full(), "after command")
        else {
            panic!("a signed chat packet after the command");
        };
        assert!(
            signed_with(&keys, profile, session, 0, &packet, &[]),
            "the unsigned command used no link of the chat chain"
        );
    }
}
