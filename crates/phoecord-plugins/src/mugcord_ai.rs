//! MugcordAi: `/mugcord ai` — an AI agent inside the Discord client through NVIDIA's hosted NIM
//! API (OpenAI-compatible chat completions).
//!
//! The plugin calls `https://integrate.api.nvidia.com/v1/chat/completions` through
//! `Host::fetch_with`, with the user's own key from `NVIDIA_API_KEY` (or stored by
//! `/mugcord ai key`). The host only lets this plugin send an `Authorization: Bearer` header to
//! NVIDIA's NIM host (`BEARER_GRANTS` in `phoecord-transport`).
//!
//! Commands: `/mugcord ai ask <prompt>`, `/mugcord ai model [id]`, `/mugcord ai key <key>`,
//! `/mugcord ai reset`, `/mugcord ai status`.

use phoecord_core::{Event, EventKind, Host, Layer, Manifest, Plugin, Val, Verdict};

use crate::commands::{Args, FnCmd, Subcommand};

pub const PLUGIN_ID: &str = "mugcord_ai";

/// NVIDIA's hosted NIM API, OpenAI-compatible chat completions.
pub const NIM_ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
/// The host the bearer grant in `phoecord-transport` is limited to.
pub const NIM_HOST: &str = "integrate.api.nvidia.com";
pub const DEFAULT_MODEL: &str = "meta/llama-3.3-70b-instruct";
const MAX_REPLY_CHARS: usize = 1900;
const MAX_HISTORY: usize = 12;

const KV_MODEL: &str = "model";
const KV_KEY: &str = "key";
const KV_HISTORY: &str = "history";

const SYSTEM_PROMPT: &str = "You are J.A.R.V.I.S., the composed, dry-witted AI assistant built into \
Mugcord, a Discord client. Answer the user directly and concisely in plain text, without Markdown \
tables or headings, and keep replies under 1500 characters unless the user asks for detail. If you \
are unsure of a fact, say so.";

fn model_of(host: &dyn Host) -> String {
    match host.kv_get(KV_MODEL) {
        Some(Val::Str(s)) if !s.trim().is_empty() => s.trim().to_string(),
        _ => DEFAULT_MODEL.to_string(),
    }
}

fn env_key() -> Option<String> {
    std::env::var("NVIDIA_API_KEY")
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

fn stored_key(host: &dyn Host) -> Option<String> {
    match host.kv_get(KV_KEY) {
        Some(Val::Str(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

fn api_key(host: &dyn Host) -> Option<String> {
    env_key().or_else(|| stored_key(host))
}

fn key_state(host: &dyn Host) -> &'static str {
    if env_key().is_some() {
        "mugcord_ai-key-from-env"
    } else if stored_key(host).is_some() {
        "mugcord_ai-key-stored"
    } else {
        "mugcord_ai-key-missing"
    }
}

fn text(s: &str) -> Val {
    Val::Str(s.to_string())
}

fn message(role: &str, content: &str) -> Val {
    Val::Map(vec![
        (text("role"), text(role)),
        (text("content"), text(content)),
    ])
}

fn history_of(host: &dyn Host) -> Vec<(String, String)> {
    let Some(Val::List(items)) = host.kv_get(KV_HISTORY) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|m| {
            let role = m.get("role")?.as_str()?.to_string();
            let content = m.get("content")?.as_str()?.to_string();
            Some((role, content))
        })
        .collect()
}

/// The chat-completions request: the Jarvis system prompt, the kept history, then the new prompt.
pub fn request_body(model: &str, history: &[(String, String)], prompt: &str) -> Val {
    let mut messages = vec![message("system", SYSTEM_PROMPT)];
    for (role, content) in history {
        messages.push(message(role, content));
    }
    messages.push(message("user", prompt));
    Val::Map(vec![
        (text("model"), text(model)),
        (text("messages"), Val::List(messages)),
        (text("temperature"), Val::Float(0.6)),
        (text("max_tokens"), Val::Int(1024)),
        (text("stream"), Val::Bool(false)),
    ])
}

/// `choices[0].message.content`, trimmed; `None` when missing or empty.
pub fn reply_text(body: Option<&Val>) -> Option<String> {
    let content = body?
        .get("choices")?
        .as_list()
        .first()?
        .get("message")?
        .get("content")?
        .as_str()?
        .trim();
    (!content.is_empty()).then(|| content.to_string())
}

fn error_detail(body: Option<&Val>) -> Option<String> {
    let body = body?;
    ["detail", "message", "title"]
        .iter()
        .find_map(|k| body.get(k).and_then(Val::as_str).map(str::to_string))
}

fn clip(text: &str) -> String {
    if text.chars().count() <= MAX_REPLY_CHARS {
        return text.to_string();
    }
    let cut: String = text.chars().take(MAX_REPLY_CHARS - 1).collect();
    format!("{cut}…")
}

fn remember(host: &mut dyn Host, history: &[(String, String)], prompt: &str, answer: &str) {
    let mut next = history.to_vec();
    next.push(("user".to_string(), prompt.to_string()));
    next.push(("assistant".to_string(), answer.to_string()));
    let skip = next.len().saturating_sub(MAX_HISTORY);
    let kept = next[skip..]
        .iter()
        .map(|(role, content)| message(role, content))
        .collect();
    host.kv_set(KV_HISTORY, Val::List(kept));
}

fn ask(host: &mut dyn Host, prompt: &str) -> String {
    if prompt.is_empty() {
        return host.t("mugcord_ai-ask-needs-prompt", &[]);
    }
    let Some(key) = api_key(host) else {
        return host.t("mugcord_ai-no-key", &[]);
    };
    let model = model_of(host);
    let history = history_of(host);
    let body = request_body(&model, &history, prompt);
    let auth = format!("Bearer {key}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("Accept", "application/json"),
    ];
    match host.fetch_with("POST", NIM_ENDPOINT, &headers, Some(&body)) {
        Ok(resp) if (200..300).contains(&resp.status) => match reply_text(resp.body.as_ref()) {
            Some(answer) => {
                let answer = clip(&answer);
                remember(host, &history, prompt, &answer);
                answer
            }
            None => host.t("mugcord_ai-bad-reply", &[]),
        },
        Ok(resp) => {
            let status = resp.status.to_string();
            let detail = error_detail(resp.body.as_ref())
                .map(|d| format!(": {d}"))
                .unwrap_or_default();
            host.t(
                "mugcord_ai-http-failed",
                &[("status", &status), ("detail", &detail)],
            )
        }
        Err(e) => host.t("mugcord_ai-fetch-failed", &[("error", &e)]),
    }
}

fn status(host: &dyn Host) -> String {
    let provider = host.t("mugcord_ai-provider", &[("url", NIM_ENDPOINT)]);
    let model = model_of(host);
    let key = host.t(key_state(host), &[]);
    let line = host.t("mugcord_ai-status", &[("model", &model), ("key", &key)]);
    format!("{provider}\n{line}")
}

fn run(host: &mut dyn Host, args: &Args) -> String {
    let action = args
        .get("action")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let value = args.get("value").map(str::trim).unwrap_or("");
    match action.as_str() {
        "ask" => ask(host, value),
        "model" if value.is_empty() => host.t("mugcord_ai-model", &[("name", &model_of(host))]),
        "model" => {
            host.kv_set(KV_MODEL, Val::Str(value.to_string()));
            host.t("mugcord_ai-model-set", &[("name", value)])
        }
        "key" if value.is_empty() => {
            host.kv_set(KV_KEY, Val::Null);
            host.t("mugcord_ai-key-cleared", &[])
        }
        "key" => {
            host.kv_set(KV_KEY, Val::Str(value.to_string()));
            host.t("mugcord_ai-key-set", &[])
        }
        "reset" => {
            host.kv_set(KV_HISTORY, Val::Null);
            host.t("mugcord_ai-reset", &[])
        }
        "status" => status(host),
        other => host.t("mugcord_ai-bad-action", &[("action", other)]),
    }
}

/// `/mugcord ai <action> [value]`. Register it with `Commands::with`.
pub fn command() -> Box<dyn Subcommand> {
    FnCmd::new(
        PLUGIN_ID,
        "ai",
        "Ask the Mugcord AI agent (NVIDIA NIM)",
        |host, args| run(host, args),
    )
    .option("action", "ask, model, key, reset or status", true)
    .option("value", "prompt, model id, or API key", false)
    .boxed()
}

pub struct MugcordAi {
    manifest: Manifest,
}

impl MugcordAi {
    pub fn new() -> Self {
        let mut m = Manifest::new(
            PLUGIN_ID,
            "MugcordAi",
            env!("CARGO_PKG_VERSION"),
            "AI agent in the Discord client through NVIDIA NIM (/mugcord ai)",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        m.fetch = vec![NIM_HOST.into()];
        Self { manifest: m }
    }
}

impl Default for MugcordAi {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MugcordAi {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn wants(&self, _: &EventKind) -> bool {
        false
    }

    fn on_event(&self, _: &mut dyn Host, _: Event<'_>) -> Verdict {
        Verdict::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Rec;
    use phoecord_core::plugin::HostResponse;

    fn args(pairs: &[(&str, &str)]) -> Args {
        Args {
            options: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    fn answer(content: &str) -> HostResponse {
        let mut r = HostResponse::new(200);
        r.body = Some(Val::Map(vec![(
            text("choices"),
            Val::List(vec![Val::Map(vec![(
                text("message"),
                Val::Map(vec![
                    (text("role"), text("assistant")),
                    (text("content"), text(content)),
                ]),
            )])]),
        )]));
        r
    }

    fn key() -> String {
        "POST https://integrate.api.nvidia.com/v1/chat/completions".to_string()
    }

    #[test]
    fn asks_nim_with_the_bearer_key_and_keeps_history() {
        let mut host = Rec::default();
        host.kv_set(KV_KEY, Val::Str("nvapi-test".into()));
        host.fetch_answers
            .insert(key(), answer("Good evening, sir."));

        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hello")]));
        assert_eq!(reply, "Good evening, sir.");
        assert_eq!(host.fetch_calls.len(), 1);
        let (call, headers, body) = &host.fetch_calls[0];
        assert_eq!(call, &key());
        assert!(headers.contains(&("Authorization".to_string(), "Bearer nvapi-test".to_string())));
        let body = body.as_ref().unwrap();
        assert_eq!(body.get("model").and_then(Val::as_str), Some(DEFAULT_MODEL));
        assert_eq!(body.get("stream").and_then(Val::as_bool), Some(false));
        let messages = body.get("messages").unwrap().as_list();
        assert_eq!(messages.len(), 2);
        assert_eq!(
            messages[0].get("role").and_then(Val::as_str),
            Some("system")
        );
        assert_eq!(
            messages[1].get("content").and_then(Val::as_str),
            Some("hello")
        );

        // The next question carries the first turn as history.
        host.fetch_answers.insert(key(), answer("Still here, sir."));
        let reply = run(
            &mut host,
            &args(&[("action", "ask"), ("value", "you there?")]),
        );
        assert_eq!(reply, "Still here, sir.");
        let messages = host.fetch_calls[1]
            .2
            .as_ref()
            .unwrap()
            .get("messages")
            .unwrap()
            .as_list();
        assert_eq!(messages.len(), 4);
        assert_eq!(
            messages[1].get("content").and_then(Val::as_str),
            Some("hello")
        );
        assert_eq!(
            messages[2].get("content").and_then(Val::as_str),
            Some("Good evening, sir.")
        );
        assert_eq!(
            messages[3].get("content").and_then(Val::as_str),
            Some("you there?")
        );

        // Reset clears the conversation.
        run(&mut host, &args(&[("action", "reset")]));
        run(&mut host, &args(&[("action", "ask"), ("value", "fresh")]));
        let messages = host.fetch_calls[2]
            .2
            .as_ref()
            .unwrap()
            .get("messages")
            .unwrap()
            .as_list();
        assert_eq!(messages.len(), 2);
    }

    #[test]
    fn refuses_to_ask_without_a_key_or_prompt() {
        let mut host = Rec::default();
        if env_key().is_none() {
            let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hi")]));
            assert!(reply.contains("NVIDIA_API_KEY"), "{reply}");
            assert!(host.fetch_calls.is_empty());
        }
        let reply = run(&mut host, &args(&[("action", "ask")]));
        assert!(reply.contains("ask <prompt>"), "{reply}");
        assert!(host.fetch_calls.is_empty());
    }

    #[test]
    fn model_key_and_status_commands_work() {
        let mut host = Rec::default();
        assert!(run(&mut host, &args(&[("action", "model")])).contains(DEFAULT_MODEL));
        let reply = run(
            &mut host,
            &args(&[
                ("action", "model"),
                ("value", "mistralai/mixtral-8x7b-instruct-v0.1"),
            ]),
        );
        assert!(reply.contains("mixtral"), "{reply}");
        assert!(run(&mut host, &args(&[("action", "model")])).contains("mixtral"));

        let reply = run(
            &mut host,
            &args(&[("action", "key"), ("value", "nvapi-secret")]),
        );
        assert!(reply.contains("stored"), "{reply}");
        let status = run(&mut host, &args(&[("action", "status")]));
        assert!(status.contains("integrate.api.nvidia.com"), "{status}");
        assert!(status.contains("mixtral"), "{status}");
        assert!(!status.contains("nvapi-secret"), "{status}");

        let reply = run(&mut host, &args(&[("action", "key")]));
        assert!(reply.contains("removed"), "{reply}");
        let reply = run(&mut host, &args(&[("action", "dance")]));
        assert!(reply.contains("dance"), "{reply}");
    }

    #[test]
    fn a_non_200_response_reports_the_status_and_detail() {
        let mut host = Rec::default();
        host.kv_set(KV_KEY, Val::Str("nvapi-bad".into()));
        let mut refused = HostResponse::new(401);
        refused.body = Some(Val::Map(vec![(
            text("detail"),
            text("Authentication failed"),
        )]));
        host.fetch_answers.insert(key(), refused);
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hi")]));
        assert!(reply.contains("401"), "{reply}");
        assert!(reply.contains("Authentication failed"), "{reply}");
        assert!(history_of(&host).is_empty());
    }

    #[test]
    fn a_long_reply_is_clipped_and_a_reply_without_content_is_reported() {
        let mut host = Rec::default();
        host.kv_set(KV_KEY, Val::Str("nvapi-test".into()));
        host.fetch_answers.insert(key(), answer(&"x".repeat(3000)));
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "write")]));
        assert_eq!(reply.chars().count(), MAX_REPLY_CHARS);
        assert!(reply.ends_with('…'));

        let mut empty = HostResponse::new(200);
        empty.body = Some(Val::Map(vec![(text("choices"), Val::List(vec![]))]));
        host.fetch_answers.insert(key(), empty);
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "write")]));
        assert!(reply.contains("could not read"), "{reply}");
    }
}
