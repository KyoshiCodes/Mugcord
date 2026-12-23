//! Summaries: local topic-window conversation summaries for Mugcord (inspired by Vencord's
//! `Summaries` plugin, GPL-3.0-or-later).
//!
//! Zero external network calls and strictly bounded memory:
//! - Keeps at most [`MAX_CHANNELS`] channels in a FIFO/LRU-light map.
//! - Keeps at most [`MAX_MESSAGES`] messages per channel, truncating each message body to
//!   [`MAX_CONTENT_CHARS`] characters.
//! - On demand (chat-bar button or channel menu entry), groups buffered messages into topic
//!   windows split by time gaps (`gapMinutes`, default 10), extracts top keywords and participants,
//!   and emits a local-only message containing clickable jump links.

use crate::commands::local_message;
use crate::state;
use phoecord_core::{
    Event, EventKind, Host, Layer, Manifest, MenuEntry, MenuKind, Plugin, UiEvent, Val, Verdict,
};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

pub const PLUGIN_ID: &str = "summaries";
const BUTTON: &str = "summaries_button";
const MENU: &str = "summaries_channel";

/// Bounded memory caps so long sessions never accumulate unbounded heap state.
const MAX_CHANNELS: usize = 64;
const MAX_MESSAGES: usize = 60;
const MAX_CONTENT_CHARS: usize = 240;
const DEFAULT_GAP_MINUTES: i64 = 10;
const MAX_TOPICS_SHOWN: usize = 5;
const MAX_KEYWORDS: usize = 4;

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "that", "this", "with", "you", "your", "are", "was", "were", "have",
    "has", "had", "not", "but", "what", "when", "where", "who", "how", "why", "can", "could",
    "would", "should", "will", "just", "like", "from", "into", "about", "they", "them", "their",
    "there", "here", "then", "than", "been", "being", "also", "some", "more", "very", "yeah",
    "okay", "sure", "lol", "lmao", "https", "http", "www", "com",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    id: u64,
    author: String,
    content: String,
    /// Seconds since Unix epoch parsed from Discord Snowflake id.
    ts_secs: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopicWindow {
    pub first_id: u64,
    pub count: usize,
    pub participants: usize,
    pub keywords: Vec<String>,
    pub preview: String,
}

#[derive(Default)]
struct Store {
    last_channel: Option<u64>,
    order: VecDeque<u64>,
    channels: HashMap<u64, VecDeque<Entry>>,
}

impl Store {
    fn push(&mut self, channel: u64, entry: Entry) {
        self.last_channel = Some(channel);
        if !self.channels.contains_key(&channel) {
            if self.order.len() >= MAX_CHANNELS
                && let Some(evicted) = self.order.pop_front()
            {
                self.channels.remove(&evicted);
            }
            self.order.push_back(channel);
            self.channels.insert(channel, VecDeque::with_capacity(16));
        }
        if let Some(buf) = self.channels.get_mut(&channel) {
            if buf.back().is_some_and(|e| e.id == entry.id) {
                return;
            }
            if buf.len() >= MAX_MESSAGES {
                buf.pop_front();
            }
            buf.push_back(entry);
        }
    }

    fn messages(&self, channel: u64) -> Option<&VecDeque<Entry>> {
        self.channels.get(&channel)
    }
}

/// Discord epoch (2015-01-01T00:00:00Z) in milliseconds.
const DISCORD_EPOCH_MS: i64 = 1_420_070_400_000;

/// Extracts Unix timestamp in seconds from a Discord Snowflake id.
pub fn snowflake_secs(id: u64) -> i64 {
    ((id >> 22) as i64 + DISCORD_EPOCH_MS) / 1000
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max));
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn top_keywords(entries: &[&Entry], limit: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for entry in entries {
        for raw in entry.content.split(|c: char| !c.is_alphanumeric()) {
            if raw.len() < 4 || raw.len() > 24 {
                continue;
            }
            let word = raw.to_ascii_lowercase();
            if STOP_WORDS.contains(&word.as_str()) {
                continue;
            }
            *counts.entry(word).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().take(limit).map(|(w, _)| w).collect()
}

/// Groups chronologically ordered messages into topic windows separated by `gap_secs`.
fn build_topics(entries: &VecDeque<Entry>, gap_secs: i64) -> Vec<TopicWindow> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut windows: Vec<Vec<&Entry>> = Vec::new();
    for entry in entries {
        let split = windows
            .last()
            .and_then(|w| w.last())
            .is_some_and(|prev| entry.ts_secs.saturating_sub(prev.ts_secs) > gap_secs);
        if windows.is_empty() || split {
            windows.push(Vec::new());
        }
        if let Some(cur) = windows.last_mut() {
            cur.push(entry);
        }
    }
    windows
        .into_iter()
        .rev()
        .take(MAX_TOPICS_SHOWN)
        .map(|group| {
            let mut authors = std::collections::HashSet::new();
            for e in &group {
                authors.insert(e.author.as_str());
            }
            let first = group[0];
            let preview = truncate_chars(first.content.trim(), 72);
            let keywords = top_keywords(&group, MAX_KEYWORDS);
            TopicWindow {
                first_id: first.id,
                count: group.len(),
                participants: authors.len(),
                keywords,
                preview,
            }
        })
        .collect()
}

/// Matches `GET /channels/{id}/messages` or `POST /channels/{id}/typing` to track active channel.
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

pub struct Summaries {
    manifest: Manifest,
    store: Mutex<Store>,
}

impl Summaries {
    pub fn new() -> Summaries {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "Summaries",
            env!("CARGO_PKG_VERSION"),
            "Local topic-window channel summaries with jump links (zero external APIs)",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.vencord = Some("Summaries".into());
        m.layers = vec![Layer::Network, Layer::Ui];
        m.menu = vec![
            MenuEntry::new(BUTTON, "summaries-button")
                .with_icon("PaperPlus")
                .in_menu(MenuKind::ChatBar),
            MenuEntry::new(MENU, "summaries-button")
                .with_icon("PaperPlus")
                .in_menu(MenuKind::Channel),
        ];
        Summaries {
            manifest: m,
            store: Mutex::new(Store::default()),
        }
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn gap_secs(&self, host: &dyn Host) -> i64 {
        host.setting("gapMinutes")
            .and_then(|v| v.as_i64())
            .unwrap_or(DEFAULT_GAP_MINUTES)
            .clamp(1, 180)
            * 60
    }

    fn show_summary(&self, host: &mut dyn Host, channel: Option<u64>) {
        let channel = channel.or_else(|| self.store().last_channel);
        let Some(channel) = channel else {
            let title = host.t("summaries-title", &[]);
            let body = host.t("summaries-no-channel", &[]);
            host.notify(&title, &body);
            return;
        };
        let gap = self.gap_secs(host);
        let topics = {
            let store = self.store();
            store
                .messages(channel)
                .map(|m| build_topics(m, gap))
                .unwrap_or_default()
        };
        if topics.is_empty() {
            let title = host.t("summaries-title", &[]);
            let body = host.t("summaries-empty", &[]);
            host.notify(&title, &body);
            return;
        }
        let guild = host.channel_guild(channel);
        let place = guild.map_or_else(|| "@me".to_string(), |g| g.to_string());
        let header = host.t("summaries-header", &[("count", &topics.len().to_string())]);
        let mut lines = vec![format!("**{header}**")];
        for (idx, t) in topics.iter().enumerate() {
            let link = format!("https://discord.com/channels/{place}/{channel}/{}", t.first_id);
            let kw = if t.keywords.is_empty() {
                "—".to_string()
            } else {
                t.keywords.join(", ")
            };
            lines.push(format!(
                "{}. **{} msgs** ({} users) · `{}` — {} ([jump]({link}))",
                idx + 1,
                t.count,
                t.participants,
                kw,
                t.preview
            ));
        }
        let mut frame = local_message(channel, &lines.join("\n"));
        if let (Some(d), Some(g)) = (frame.get_mut("d"), guild) {
            d.set("guild_id", Val::Str(g.to_string()));
        }
        host.emit_dispatch(frame);
    }
}

impl Default for Summaries {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for Summaries {
    fn manifest(&self) -> &Manifest {
        &self.manifest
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
                let d = state::dispatch_data(payload);
                if let (Some(channel), Some(id)) =
                    (d.id_at(&["channel_id"]), d.id_at(&["id"]))
                {
                    let content = d
                        .get("content")
                        .and_then(Val::as_str)
                        .unwrap_or("")
                        .trim();
                    if !content.is_empty() {
                        let author = d
                            .at(&["author", "username"])
                            .and_then(Val::as_str)
                            .unwrap_or("unknown")
                            .to_string();
                        self.store().push(
                            channel,
                            Entry {
                                id,
                                author,
                                content: truncate_chars(content, MAX_CONTENT_CHARS),
                                ts_secs: snowflake_secs(id),
                            },
                        );
                    }
                }
                Verdict::Pass
            }
            Event::Ui(UiEvent::MenuAction {
                entry, channel_id, ..
            }) if entry == BUTTON || entry == MENU => {
                self.show_summary(host, (channel_id != 0).then_some(channel_id));
                Verdict::Pass
            }
            _ => Verdict::Pass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(id: u64, author: &str, content: &str, offset_secs: i64) -> Entry {
        Entry {
            id,
            author: author.into(),
            content: content.into(),
            ts_secs: 1_700_000_000 + offset_secs,
        }
    }

    #[test]
    fn groups_messages_by_time_gap_and_ranks_keywords() {
        let mut q = VecDeque::new();
        q.push_back(mk(1, "alice", "Working on the kyoshi theme borders", 0));
        q.push_back(mk(2, "bob", "The kyoshi gold borders look awesome", 30));
        q.push_back(mk(3, "alice", "Testing mugcord release build now", 1200));
        q.push_back(mk(4, "carol", "Mugcord release build passed tests", 1260));

        let topics = build_topics(&q, 600);
        assert_eq!(topics.len(), 2);
        // Most recent topic first
        assert_eq!(topics[0].first_id, 3);
        assert_eq!(topics[0].count, 2);
        assert_eq!(topics[0].participants, 2);
        assert!(topics[0].keywords.contains(&"mugcord".to_string()));
        assert_eq!(topics[1].first_id, 1);
        assert!(topics[1].keywords.contains(&"kyoshi".to_string()));
    }

    #[test]
    fn store_enforces_channel_and_message_caps() {
        let mut store = Store::default();
        for ch in 0..(MAX_CHANNELS as u64 + 5) {
            store.push(ch, mk(ch + 1, "u", "hello world", 0));
        }
        assert_eq!(store.channels.len(), MAX_CHANNELS);
        for i in 0..(MAX_MESSAGES as u64 + 10) {
            store.push(999, mk(i + 1, "u", "msg", i as i64));
        }
        assert_eq!(store.messages(999).unwrap().len(), MAX_MESSAGES);
    }

    #[test]
    fn active_channel_route_matching() {
        assert_eq!(
            active_channel_from_route("GET", "/channels/12345/messages?limit=50"),
            Some(12345)
        );
        assert_eq!(
            active_channel_from_route("POST", "/channels/67890/typing"),
            Some(67890)
        );
        assert_eq!(
            active_channel_from_route("GET", "/guilds/111/channels"),
            None
        );
    }
}
