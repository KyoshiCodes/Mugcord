//! FullUserInChatbox: full user info & quick mention helper for Mugcord (inspired by Vencord's
//! `FullUserInChatbox`, GPL-3.0-or-later).
//!
//! Stage 1 (zero loader hooks, zero external network calls, bounded memory):
//! - Tracks recently seen message authors per channel (`MAX_CHANNELS = 64`,
//!   `MAX_USERS_PER_CHANNEL = 32`) purely from `MESSAGE_CREATE` dispatches.
//! - Adds a `MenuKind::ChatBar` button that displays a local-only roster of recent users in the
//!   active channel with their full `Display Name (@username · id)` and `<@id>` mention.
//! - Adds a `MenuKind::User` entry that inserts `<@id> ` directly into the chatbox (falling back
//!   to clipboard copy) and notifies with the user's full name/handle/id.

use crate::commands::local_message;
use crate::outside;
use crate::state::dispatch_data;
use phoecord_core::{
    Event, EventKind, Host, Layer, Manifest, MenuEntry, MenuKind, Plugin, UiEvent, Val, Verdict,
};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

pub const PLUGIN_ID: &str = "full_user_in_chatbox";
const BUTTON: &str = "full_user_chatbox_btn";
const MENU_USER: &str = "full_user_chatbox_user";

const MAX_CHANNELS: usize = 64;
const MAX_USERS_PER_CHANNEL: usize = 32;
const MAX_NAME_CHARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SeenUser {
    id: u64,
    username: String,
    global_name: Option<String>,
}

impl SeenUser {
    fn formatted(&self) -> String {
        match self.global_name.as_deref() {
            Some(gn) if !gn.is_empty() && gn != self.username => {
                format!(
                    "{gn} (@{} · `{}`) — `<@{}>`",
                    self.username, self.id, self.id
                )
            }
            _ => format!("@{} (`{}`) — `<@{}>`", self.username, self.id, self.id),
        }
    }

    fn short_label(&self) -> String {
        match self.global_name.as_deref() {
            Some(gn) if !gn.is_empty() && gn != self.username => {
                format!("{gn} (@{} · {})", self.username, self.id)
            }
            _ => format!("@{} ({})", self.username, self.id),
        }
    }
}

#[derive(Default)]
struct Store {
    last_channel: Option<u64>,
    order: VecDeque<u64>,
    channels: HashMap<u64, VecDeque<SeenUser>>,
    /// Global bounded lookup for user-menu actions when channel isn't in `channels`.
    by_id: HashMap<u64, SeenUser>,
    id_order: VecDeque<u64>,
}

const MAX_GLOBAL_USERS: usize = 256;

impl Store {
    fn remember(&mut self, channel: u64, user: SeenUser) {
        self.last_channel = Some(channel);
        let uid = user.id;

        if !self.by_id.contains_key(&uid) {
            if self.id_order.len() >= MAX_GLOBAL_USERS
                && let Some(evicted) = self.id_order.pop_front()
            {
                self.by_id.remove(&evicted);
            }
            self.id_order.push_back(uid);
        }
        self.by_id.insert(uid, user.clone());

        if !self.channels.contains_key(&channel) {
            if self.order.len() >= MAX_CHANNELS
                && let Some(evicted) = self.order.pop_front()
            {
                self.channels.remove(&evicted);
            }
            self.order.push_back(channel);
            self.channels.insert(channel, VecDeque::with_capacity(8));
        }

        if let Some(list) = self.channels.get_mut(&channel) {
            if let Some(pos) = list.iter().position(|u| u.id == uid) {
                list.remove(pos);
            } else if list.len() >= MAX_USERS_PER_CHANNEL {
                list.pop_front();
            }
            list.push_back(user);
        }
    }

    fn recent_in(&self, channel: u64) -> Vec<SeenUser> {
        self.channels
            .get(&channel)
            .map(|l| l.iter().rev().take(12).cloned().collect())
            .unwrap_or_default()
    }
}

fn cap_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn active_channel_from_route(method: &str, route: &str) -> Option<u64> {
    let path = route.split('?').next().unwrap_or(route);
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (method, parts.as_slice()) {
        ("GET", ["channels", id, "messages"]) | ("POST", ["channels", id, "typing"]) => {
            id.parse().ok()
        }
        _ => None,
    }
}

pub struct FullUserInChatbox {
    manifest: Manifest,
    store: Mutex<Store>,
}

impl FullUserInChatbox {
    pub fn new() -> FullUserInChatbox {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "FullUserInChatbox",
            env!("CARGO_PKG_VERSION"),
            "Quick full-user info & mention helper from the chat bar and user menu",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.vencord = Some("FullUserInChatbox".into());
        m.layers = vec![Layer::Network, Layer::Ui];
        m.menu = vec![
            MenuEntry::new(BUTTON, "fuic-button")
                .with_icon("UserCircle")
                .in_menu(MenuKind::ChatBar),
            MenuEntry::new(MENU_USER, "fuic-menu-user")
                .with_icon("UserCircle")
                .in_menu(MenuKind::User),
        ];
        FullUserInChatbox {
            manifest: m,
            store: Mutex::new(Store::default()),
        }
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn show_recent(&self, host: &mut dyn Host, channel: Option<u64>) {
        let channel = channel.or_else(|| self.store().last_channel);
        let Some(channel) = channel else {
            let title = host.t("fuic-title", &[]);
            let body = host.t("fuic-no-channel", &[]);
            host.notify(&title, &body);
            return;
        };
        let users = self.store().recent_in(channel);
        if users.is_empty() {
            let title = host.t("fuic-title", &[]);
            let body = host.t("fuic-empty", &[]);
            host.notify(&title, &body);
            return;
        }
        let header = host.t("fuic-header", &[("count", &users.len().to_string())]);
        let mut lines = vec![format!("**{header}**")];
        for u in &users {
            lines.push(format!("• {}", u.formatted()));
        }
        let guild = host.channel_guild(channel);
        let mut frame = local_message(channel, &lines.join("\n"));
        if let (Some(d), Some(g)) = (frame.get_mut("d"), guild) {
            d.set("guild_id", Val::Str(g.to_string()));
        }
        host.emit_dispatch(frame);
    }

    fn insert_user(&self, host: &mut dyn Host, user_id: u64) {
        if user_id == 0 {
            return;
        }
        let mention = format!("<@{user_id}> ");
        let label = self
            .store()
            .by_id
            .get(&user_id)
            .map(SeenUser::short_label)
            .unwrap_or_else(|| user_id.to_string());
        let title = host.t("fuic-title", &[]);
        if outside::paste(&mention) {
            let body = host.t("fuic-inserted", &[("user", &label)]);
            host.notify(&title, &body);
        } else if outside::copy_or_tell(host, &title, &mention) {
            let body = host.t("fuic-copied", &[("user", &label)]);
            host.notify(&title, &body);
        }
    }
}

impl Default for FullUserInChatbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for FullUserInChatbox {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn wants_gateway(&self) -> bool {
        true
    }

    fn wants(&self, kind: &EventKind) -> bool {
        matches!(
            kind,
            EventKind::Dispatch {
                name: "MESSAGE_CREATE"
            } | EventKind::RestRequest {
                method: "GET" | "POST",
                ..
            } | EventKind::Ui { .. }
        )
    }

    fn on_event(&self, host: &mut dyn Host, event: Event<'_>) -> Verdict {
        match event {
            Event::RestRequest { method, route, .. } => {
                if let Some(ch) = active_channel_from_route(method, route) {
                    self.store().last_channel = Some(ch);
                }
                Verdict::Pass
            }
            Event::Dispatch {
                name: "MESSAGE_CREATE",
                payload,
                ..
            } => {
                let d = dispatch_data(payload);
                if let (Some(channel), Some(uid)) =
                    (d.id_at(&["channel_id"]), d.id_at(&["author", "id"]))
                {
                    let username = d
                        .str_at(&["author", "username"])
                        .map(|s| cap_chars(s, MAX_NAME_CHARS))
                        .unwrap_or_else(|| "unknown".into());
                    let global_name = d
                        .str_at(&["author", "global_name"])
                        .filter(|s| !s.is_empty())
                        .map(|s| cap_chars(s, MAX_NAME_CHARS));
                    self.store().remember(
                        channel,
                        SeenUser {
                            id: uid,
                            username,
                            global_name,
                        },
                    );
                }
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry,
                channel_id,
                message_id,
            }) if entry == BUTTON => {
                let _ = message_id;
                self.show_recent(host, (channel_id != 0).then_some(channel_id));
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry, message_id, ..
            }) if entry == MENU_USER => {
                self.insert_user(host, message_id);
                Verdict::Pass
            }
            _ => Verdict::Pass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: u64, username: &str, global: Option<&str>) -> SeenUser {
        SeenUser {
            id,
            username: username.into(),
            global_name: global.map(Into::into),
        }
    }

    #[test]
    fn deduplicates_and_orders_most_recent_first() {
        let mut store = Store::default();
        store.remember(10, user(1, "alice", Some("Alice A.")));
        store.remember(10, user(2, "bob", None));
        store.remember(10, user(1, "alice", Some("Alice Updated")));
        let list = store.recent_in(10);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, 1);
        assert_eq!(list[0].global_name.as_deref(), Some("Alice Updated"));
        assert_eq!(list[1].id, 2);
        assert!(list[0].formatted().contains("Alice Updated (@alice · `1`)"));
        assert!(list[1].formatted().contains("@bob (`2`)"));
    }

    #[test]
    fn enforces_channel_user_and_global_caps() {
        let mut store = Store::default();
        for ch in 0..(MAX_CHANNELS as u64 + 5) {
            store.remember(ch, user(ch + 1, "u", None));
        }
        assert_eq!(store.channels.len(), MAX_CHANNELS);

        for i in 0..(MAX_USERS_PER_CHANNEL as u64 + 10) {
            store.remember(999, user(i + 1, "u", None));
        }
        assert_eq!(
            store.channels.get(&999).unwrap().len(),
            MAX_USERS_PER_CHANNEL
        );

        for i in 0..(MAX_GLOBAL_USERS as u64 + 20) {
            store.remember(1000, user(i + 10_000, "u", None));
        }
        assert_eq!(store.by_id.len(), MAX_GLOBAL_USERS);
    }

    #[test]
    fn route_matching_extracts_active_channel() {
        assert_eq!(
            active_channel_from_route("GET", "/channels/42/messages?limit=50"),
            Some(42)
        );
        assert_eq!(
            active_channel_from_route("POST", "/channels/99/typing"),
            Some(99)
        );
        assert_eq!(active_channel_from_route("GET", "/users/@me"), None);
    }
}
