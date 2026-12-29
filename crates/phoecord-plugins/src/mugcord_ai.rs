//! MugcordAi: `/mugcord ai` — an AI agent inside the Discord client.
//!
//! Two OpenAI-compatible chat-completions providers:
//! - `nim` (default): NVIDIA's hosted NIM API, `https://integrate.api.nvidia.com/v1/chat/completions`,
//!   with the user's own key from `NVIDIA_API_KEY` or `/mugcord ai key`.
//! - `openclaw`: a local OpenClaw gateway, `http://127.0.0.1:18789/v1/chat/completions` by default
//!   (`gateway.http.endpoints.chatCompletions.enabled: true` in OpenClaw), with the gateway token
//!   from `/mugcord ai token` or `OPENCLAW_GATEWAY_TOKEN`. The model names the OpenClaw agent
//!   (`openclaw`, `openclaw/default`, `openclaw/<agent>`).
//!
//! Both go through `Host::fetch_with`. The host only lets this plugin send `Authorization: Bearer`
//! to NVIDIA's host or to `127.0.0.1`, and plain HTTP only to `127.0.0.1:<port>` when the plugin's
//! `fetch` list names `127.0.0.1` (`BEARER_GRANTS` in `phoecord-transport`).
//!
//! Commands: `/mugcord ai ask <prompt>`, `model [id]`, `provider [nim|openclaw]`,
//! `endpoint [url]`, `key [key]`, `token [token]`, `reset`, `status`.

use phoecord_core::{Event, EventKind, Host, Layer, Manifest, Plugin, Val, Verdict};

use crate::commands::{Args, FnCmd, Subcommand};

pub const PLUGIN_ID: &str = "mugcord_ai";

/// NVIDIA's hosted NIM API, OpenAI-compatible chat completions.
pub const NIM_ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
/// The host the NVIDIA bearer grant in `phoecord-transport` is limited to.
pub const NIM_HOST: &str = "integrate.api.nvidia.com";
pub const DEFAULT_MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";
/// The local OpenClaw gateway's chat-completions endpoint.
pub const OPENCLAW_DEFAULT_ENDPOINT: &str = "http://127.0.0.1:18789/v1/chat/completions";
/// The loopback host the OpenClaw grant and the plain-HTTP exception are limited to.
pub const OPENCLAW_HOST: &str = "127.0.0.1";
/// OpenClaw's default agent target.
pub const OPENCLAW_DEFAULT_MODEL: &str = "openclaw/default";
const MAX_REPLY_CHARS: usize = 1900;
const MAX_HISTORY: usize = 12;

const KV_MODEL: &str = "model";
const KV_KEY: &str = "key";
const KV_HISTORY: &str = "history";
const KV_PROVIDER: &str = "provider";
const KV_ENDPOINT: &str = "endpoint";
const KV_TOKEN: &str = "token";
const KV_OPENCLAW_MODEL: &str = "openclaw_model";

const SYSTEM_PROMPT: &str = "You are J.A.R.V.I.S., the composed, dry-witted AI assistant built into \
Mugcord, a Discord client. Answer the user directly and concisely in plain text, without Markdown \
tables or headings, and keep replies under 1500 characters unless the user asks for detail. If you \
are unsure of a fact, say so.";

fn kv_text(host: &dyn Host, key: &str) -> Option<String> {
    match host.kv_get(key) {
        Some(Val::Str(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

fn env_text(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

/// `nim` unless the user chose `openclaw`.
fn provider_of(host: &dyn Host) -> String {
    match kv_text(host, KV_PROVIDER).as_deref() {
        Some("openclaw") => "openclaw".to_string(),
        _ => "nim".to_string(),
    }
}

fn model_of(host: &dyn Host) -> String {
    kv_text(host, KV_MODEL).unwrap_or_else(|| DEFAULT_MODEL.to_string())
}

fn openclaw_model_of(host: &dyn Host) -> String {
    kv_text(host, KV_OPENCLAW_MODEL).unwrap_or_else(|| OPENCLAW_DEFAULT_MODEL.to_string())
}

fn openclaw_endpoint_of(host: &dyn Host) -> String {
    kv_text(host, KV_ENDPOINT).unwrap_or_else(|| OPENCLAW_DEFAULT_ENDPOINT.to_string())
}

fn nim_key(host: &dyn Host) -> Option<String> {
    env_text("NVIDIA_API_KEY").or_else(|| kv_text(host, KV_KEY))
}

fn openclaw_token(host: &dyn Host) -> Option<String> {
    kv_text(host, KV_TOKEN).or_else(|| env_text("OPENCLAW_GATEWAY_TOKEN"))
}

fn key_state(host: &dyn Host) -> &'static str {
    if env_text("NVIDIA_API_KEY").is_some() {
        "mugcord_ai-key-from-env"
    } else if kv_text(host, KV_KEY).is_some() {
        "mugcord_ai-key-stored"
    } else {
        "mugcord_ai-key-missing"
    }
}

fn token_state(host: &dyn Host) -> &'static str {
    if kv_text(host, KV_TOKEN).is_some() {
        "mugcord_ai-key-stored"
    } else if env_text("OPENCLAW_GATEWAY_TOKEN").is_some() {
        "mugcord_ai-token-from-env"
    } else {
        "mugcord_ai-key-missing"
    }
}

/// An `https://` URL, or a loopback `http://127.0.0.1:<port>/...` URL (the host's plain-HTTP rule).
fn valid_endpoint(url: &str) -> bool {
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        return !host.is_empty() && !host.contains('@');
    }
    if let Some(rest) = url.strip_prefix("http://127.0.0.1:") {
        let port: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let after = &rest[port.len()..];
        return !port.is_empty()
            && port.parse::<u16>().is_ok_and(|p| p != 0)
            && (after.is_empty() || after.starts_with('/'));
    }
    false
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
    let (endpoint, model, token) = if provider_of(host) == "openclaw" {
        let Some(token) = openclaw_token(host) else {
            return host.t("mugcord_ai-no-token", &[]);
        };
        (openclaw_endpoint_of(host), openclaw_model_of(host), token)
    } else {
        let Some(key) = nim_key(host) else {
            return host.t("mugcord_ai-no-key", &[]);
        };
        (NIM_ENDPOINT.to_string(), model_of(host), key)
    };
    let history = history_of(host);
    let body = request_body(&model, &history, prompt);
    let auth = format!("Bearer {token}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("Accept", "application/json"),
    ];
    match host.fetch_with("POST", &endpoint, &headers, Some(&body)) {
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
    if provider_of(host) == "openclaw" {
        let endpoint = openclaw_endpoint_of(host);
        let provider = host.t("mugcord_ai-provider-openclaw", &[("endpoint", &endpoint)]);
        let model = openclaw_model_of(host);
        let token = host.t(token_state(host), &[]);
        let line = host.t(
            "mugcord_ai-status-openclaw",
            &[("model", &model), ("token", &token)],
        );
        return format!("{provider}\n{line}");
    }
    let provider = host.t("mugcord_ai-provider", &[("url", NIM_ENDPOINT)]);
    let model = model_of(host);
    let key = host.t(key_state(host), &[]);
    let line = host.t("mugcord_ai-status", &[("model", &model), ("key", &key)]);
    format!("{provider}\n{line}")
}

fn set_provider(host: &mut dyn Host, value: &str) -> String {
    if value.is_empty() {
        return host.t(
            "mugcord_ai-provider-now",
            &[("provider", &provider_of(host))],
        );
    }
    match value.to_ascii_lowercase().as_str() {
        "nim" => {
            host.kv_set(KV_PROVIDER, Val::Str("nim".into()));
            host.t("mugcord_ai-provider-set", &[("provider", "nim")])
        }
        "openclaw" => {
            host.kv_set(KV_PROVIDER, Val::Str("openclaw".into()));
            host.t("mugcord_ai-provider-set", &[("provider", "openclaw")])
        }
        other => host.t("mugcord_ai-provider-unknown", &[("provider", other)]),
    }
}

fn set_model(host: &mut dyn Host, value: &str) -> String {
    let openclaw = provider_of(host) == "openclaw";
    let key = if openclaw {
        KV_OPENCLAW_MODEL
    } else {
        KV_MODEL
    };
    if value.is_empty() {
        let name = if openclaw {
            openclaw_model_of(host)
        } else {
            model_of(host)
        };
        return host.t("mugcord_ai-model", &[("name", &name)]);
    }
    host.kv_set(key, Val::Str(value.to_string()));
    host.t("mugcord_ai-model-set", &[("name", value)])
}

fn run(host: &mut dyn Host, args: &Args) -> String {
    let action = args
        .get("action")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let value = args.get("value").map(str::trim).unwrap_or("");
    match action.as_str() {
        "ask" => ask(host, value),
        "model" => set_model(host, value),
        "provider" => set_provider(host, value),
        "endpoint" if value.is_empty() => host.t(
            "mugcord_ai-endpoint",
            &[("url", &openclaw_endpoint_of(host))],
        ),
        "endpoint" if valid_endpoint(value) => {
            host.kv_set(KV_ENDPOINT, Val::Str(value.to_string()));
            host.t("mugcord_ai-endpoint-set", &[("url", value)])
        }
        "endpoint" => host.t("mugcord_ai-endpoint-bad", &[]),
        "key" if value.is_empty() => {
            host.kv_set(KV_KEY, Val::Null);
            host.t("mugcord_ai-key-cleared", &[])
        }
        "key" => {
            host.kv_set(KV_KEY, Val::Str(value.to_string()));
            host.t("mugcord_ai-key-set", &[])
        }
        "token" if value.is_empty() => {
            host.kv_set(KV_TOKEN, Val::Null);
            host.t("mugcord_ai-token-cleared", &[])
        }
        "token" => {
            host.kv_set(KV_TOKEN, Val::Str(value.to_string()));
            host.t("mugcord_ai-token-set", &[])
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
        "Ask the Mugcord AI agent (NVIDIA NIM or OpenClaw)",
        |host, args| run(host, args),
    )
    .option(
        "action",
        "ask, model, provider, endpoint, key, token, reset or status",
        true,
    )
    .option("value", "prompt, model id, endpoint, key or token", false)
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
            "AI agent in the Discord client through NVIDIA NIM or a local OpenClaw gateway (/mugcord ai)",
        );
        m.authors = vec!["KyoshiCodes".into()];
        m.layers = vec![Layer::Ui];
        m.fetch = vec![NIM_HOST.into(), OPENCLAW_HOST.into()];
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

    fn nim_call() -> String {
        "POST https://integrate.api.nvidia.com/v1/chat/completions".to_string()
    }

    fn openclaw_call() -> String {
        "POST http://127.0.0.1:18789/v1/chat/completions".to_string()
    }

    #[test]
    fn asks_nim_with_the_bearer_key_and_keeps_history() {
        let mut host = Rec::default();
        host.kv_set(KV_KEY, Val::Str("nvapi-test".into()));
        host.fetch_answers
            .insert(nim_call(), answer("Good evening, sir."));

        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hello")]));
        assert_eq!(reply, "Good evening, sir.");
        assert_eq!(host.fetch_calls.len(), 1);
        let (call, headers, body) = &host.fetch_calls[0];
        assert_eq!(call, &nim_call());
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
        host.fetch_answers
            .insert(nim_call(), answer("Still here, sir."));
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
        if env_text("NVIDIA_API_KEY").is_none() {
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
        host.fetch_answers.insert(nim_call(), refused);
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hi")]));
        assert!(reply.contains("401"), "{reply}");
        assert!(reply.contains("Authentication failed"), "{reply}");
        assert!(history_of(&host).is_empty());
    }

    #[test]
    fn a_long_reply_is_clipped_and_a_reply_without_content_is_reported() {
        let mut host = Rec::default();
        host.kv_set(KV_KEY, Val::Str("nvapi-test".into()));
        host.fetch_answers
            .insert(nim_call(), answer(&"x".repeat(3000)));
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "write")]));
        assert_eq!(reply.chars().count(), MAX_REPLY_CHARS);
        assert!(reply.ends_with('…'));

        let mut empty = HostResponse::new(200);
        empty.body = Some(Val::Map(vec![(text("choices"), Val::List(vec![]))]));
        host.fetch_answers.insert(nim_call(), empty);
        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "write")]));
        assert!(reply.contains("could not read"), "{reply}");
    }

    #[test]
    fn openclaw_provider_uses_the_loopback_gateway_and_its_token() {
        let mut host = Rec::default();
        let reply = run(
            &mut host,
            &args(&[("action", "provider"), ("value", "OpenClaw")]),
        );
        assert!(reply.contains("openclaw"), "{reply}");
        assert!(run(&mut host, &args(&[("action", "provider")])).contains("openclaw"));
        // No token yet.
        if env_text("OPENCLAW_GATEWAY_TOKEN").is_none() {
            let reply = run(&mut host, &args(&[("action", "ask"), ("value", "hello")]));
            assert!(reply.contains("OpenClaw gateway token"), "{reply}");
            assert!(host.fetch_calls.is_empty());
        }
        let reply = run(
            &mut host,
            &args(&[("action", "token"), ("value", "oc-secret")]),
        );
        assert!(reply.contains("stored"), "{reply}");
        host.fetch_answers
            .insert(openclaw_call(), answer("At your service."));

        let reply = run(&mut host, &args(&[("action", "ask"), ("value", "status?")]));
        assert_eq!(reply, "At your service.");
        let (call, headers, body) = &host.fetch_calls[0];
        assert_eq!(call, &openclaw_call());
        assert!(headers.contains(&("Authorization".to_string(), "Bearer oc-secret".to_string())));
        assert_eq!(
            body.as_ref().unwrap().get("model").and_then(Val::as_str),
            Some(OPENCLAW_DEFAULT_MODEL)
        );

        // The model command in OpenClaw mode names the agent.
        run(
            &mut host,
            &args(&[("action", "model"), ("value", "openclaw/researcher")]),
        );
        let status = run(&mut host, &args(&[("action", "status")]));
        assert!(status.contains("openclaw/researcher"), "{status}");
        assert!(status.contains("127.0.0.1:18789"), "{status}");
        assert!(!status.contains("oc-secret"), "{status}");
        // Back to NIM keeps the NIM model.
        run(
            &mut host,
            &args(&[("action", "provider"), ("value", "nim")]),
        );
        assert!(run(&mut host, &args(&[("action", "model")])).contains(DEFAULT_MODEL));
        let reply = run(
            &mut host,
            &args(&[("action", "provider"), ("value", "other")]),
        );
        assert!(reply.contains("other"), "{reply}");
    }

    #[test]
    fn openclaw_endpoint_must_be_https_or_loopback_http() {
        let mut host = Rec::default();
        for bad in [
            "http://example.com/v1/chat/completions",
            "http://127.0.0.2:18789/v1/chat/completions",
            "http://127.0.0.1/v1/chat/completions",
            "ftp://127.0.0.1:18789/",
            "not a url",
        ] {
            let reply = run(&mut host, &args(&[("action", "endpoint"), ("value", bad)]));
            assert!(reply.contains("127.0.0.1"), "{bad}: {reply}");
        }
        assert_eq!(openclaw_endpoint_of(&host), OPENCLAW_DEFAULT_ENDPOINT);
        let ok = "https://gateway.example.org/v1/chat/completions";
        let reply = run(&mut host, &args(&[("action", "endpoint"), ("value", ok)]));
        assert!(reply.contains(ok), "{reply}");
        assert_eq!(openclaw_endpoint_of(&host), ok);
        let local = "http://127.0.0.1:19001/v1/chat/completions";
        run(
            &mut host,
            &args(&[("action", "endpoint"), ("value", local)]),
        );
        assert_eq!(openclaw_endpoint_of(&host), local);
    }

    #[test]
    fn the_manifest_asks_only_for_the_two_provider_hosts() {
        let m = MugcordAi::new().manifest().clone();
        assert_eq!(
            m.fetch,
            vec![NIM_HOST.to_string(), OPENCLAW_HOST.to_string()]
        );
    }
}
