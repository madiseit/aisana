//! T80.0: "Sign in with ChatGPT" for an open-source app (developers.openai.com/siwc/token-sharing-open-source) and the
//! streamed requests that go with it. The refresh token is kept in the Credential Manager, the access token only in
//! memory. No tool is given to the model.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use super::run::{Fut, Model, ModelError, Turn};
use crate::model::SmartEffort;

const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const API: &str = "https://api.openai.com/v1";
/// The record of the Credential Manager that keeps the sign-in; a test uses a name of its own.
pub const RECORD: &str = "Aisana-ChatGPT";
const SCOPE: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const USE_SCOPE: &str = "chatgpt.tokens.use.direct";

/// The model of the plan the owner asked for (D-67).
pub const DEFAULT_MODEL: &str = "gpt-6.2-sol";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Record {
    pub client_id: String,
    pub refresh_token: String,
    pub host_id: String,
}

pub fn stored(name: &str) -> Option<Record> {
    serde_json::from_str(&super::vault::read(name)?).ok()
}

fn keep(name: &str, record: &Record) -> Result<(), String> {
    super::vault::write(name, &serde_json::to_string(record).map_err(|e| e.to_string())?)
}

/// Forgets the sign-in on this PC.
pub fn sign_out(name: &str) {
    super::vault::delete(name);
}

fn url_safe(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn random() -> String {
    url_safe(&rand::random::<[u8; 32]>())
}

fn challenge(verifier: &str) -> String {
    url_safe(&Sha256::digest(verifier.as_bytes()))
}

fn new_host_id() -> String {
    let mut b = rand::random::<[u8; 16]>();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let hex: String = b.iter().map(|b| format!("{b:02x}")).collect();
    format!("urn:uuid:{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(format!("aisana-agent/{}", crate::VERSION))
        .connect_timeout(Duration::from_secs(10))
        .pool_idle_timeout(Duration::from_secs(300))
        .build()
        .unwrap_or_default()
}

fn form(fields: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish()
}

/// The server's words, whole, for the report (they hold no secret).
async fn exact(response: reqwest::Response) -> String {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    format!("{status}: {}", body.chars().take(1500).collect::<String>())
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    scope: Option<String>,
}

/// T80.2: a request that did not reach the server.
fn not_sent(e: reqwest::Error) -> ModelError {
    if e.is_connect() || e.is_timeout() {
        ModelError::Offline
    } else {
        ModelError::Failed(e.to_string())
    }
}

/// T80.2: an answer of failure as one of the reasons the person is told. `retry_after`: seconds, from the header.
fn refusal(status: u16, retry_after: Option<u64>, words: String) -> ModelError {
    match status {
        401 => ModelError::SignIn,
        400 if words.contains("invalid_grant") => ModelError::SignIn,
        429 => {
            // The body after "429 Too Many Requests: ".
            let body: Value = words.split_once(": ").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or_default();
            let field = |name: &str| body.pointer(&format!("/error/{name}")).or_else(|| body.get(name)).and_then(Value::as_u64);
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let seconds = field("resets_in_seconds").or_else(|| field("resets_at").map(|at| at.saturating_sub(now))).or(retry_after);
            ModelError::Limit(seconds.filter(|s| *s > 0).map(|s| super::reset_at(now + s)))
        }
        400..=499 => ModelError::Refused(words),
        _ => ModelError::Failed(words),
    }
}

async fn failure(response: reqwest::Response) -> ModelError {
    let status = response.status().as_u16();
    let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
    refusal(status, retry_after, exact(response).await)
}

async fn token(http: &reqwest::Client, fields: &[(&str, &str)]) -> Result<Tokens, ModelError> {
    let response = http.post(TOKEN).header("Content-Type", "application/x-www-form-urlencoded").body(form(fields)).send().await.map_err(not_sent)?;
    if !response.status().is_success() {
        return Err(failure(response).await);
    }
    let body = response.bytes().await.map_err(|e| ModelError::Failed(e.to_string()))?;
    serde_json::from_slice(&body).map_err(|e| ModelError::Failed(format!("the answer of the sign-in cannot be read: {e}")))
}

/// What the browser brings back.
#[derive(Debug, PartialEq, Eq)]
struct Callback {
    code: String,
    client_id: Option<String>,
}

fn callback(target: &str, state: &str) -> Result<Callback, String> {
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).map_err(|e| e.to_string())?;
    let get = |key: &str| url.query_pairs().find(|p| p.0 == key).map(|p| p.1.into_owned());
    if get("state").as_deref() != Some(state) {
        return Err("the state of the answer is not ours".into());
    }
    if let Some(error) = get("error") {
        return Err(format!("{error}: {}", get("error_description").unwrap_or_default()));
    }
    Ok(Callback { code: get("code").ok_or("the answer has no code")?, client_id: get("client_id") })
}

async fn wait_for_browser(listener: TcpListener, state: &str) -> Result<Callback, String> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; 8192];
        let n = stream.read(&mut buffer).await.map_err(|e| e.to_string())?;
        let request = String::from_utf8_lossy(&buffer[..n]);
        let target = request.split_whitespace().nth(1).unwrap_or_default().to_string();
        if !target.starts_with("/auth/callback") {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            continue;
        }
        let got = callback(&target, state);
        let words = if got.is_ok() { "Aisana is signed in. You can close this window." } else { "The sign-in did not work. Look at Aisana." };
        let page = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}", words.len());
        let _ = stream.write_all(page.as_bytes()).await;
        return got;
    }
}

/// The whole sign-in: the browser is opened, the person signs in there, the record is kept.
pub async fn sign_in(name: &str, open: impl Fn(&str) -> Result<(), String>) -> Result<(), String> {
    let http = client();
    let before = stored(name);
    let host_id = before.as_ref().map_or_else(new_host_id, |r| r.host_id.clone());
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| e.to_string())?;
    let redirect = format!("http://127.0.0.1:{}/auth/callback", listener.local_addr().map_err(|e| e.to_string())?.port());
    let (verifier, state, nonce) = (random(), random(), random());
    let challenge = challenge(&verifier);
    let client_id = before.as_ref().map_or("dynamic_agent_client", |r| r.client_id.as_str());
    let mut fields = vec![
        ("response_type", "code"),
        ("client_id", client_id),
        ("ext_agent_host_id", host_id.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("scope", SCOPE),
        ("resource", API),
        ("state", state.as_str()),
        ("nonce", nonce.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ];
    if before.is_none() {
        fields.push(("agent_name_hint", "Aisana"));
    }
    open(&format!("{AUTHORIZE}?{}", form(&fields)))?;
    let got = tokio::time::timeout(Duration::from_secs(600), wait_for_browser(listener, &state)).await.map_err(|_| "nobody signed in within ten minutes".to_string())??;
    let issued = got.client_id.clone().unwrap_or_else(|| client_id.to_string());
    let tokens = token(&http, &[("grant_type", "authorization_code"), ("client_id", &issued), ("code", &got.code), ("code_verifier", &verifier), ("redirect_uri", &redirect), ("resource", API)])
        .await
        .map_err(|e| format!("{e:?}"))?;
    if tokens.scope.as_deref().is_some_and(|s| !s.split_whitespace().any(|w| w == USE_SCOPE)) {
        return Err(format!("the account did not give the permission to use the plan (granted: {})", tokens.scope.unwrap_or_default()));
    }
    let refresh_token = tokens.refresh_token.ok_or("the sign-in gave no refresh token")?;
    keep(name, &Record { client_id: issued, refresh_token, host_id })
}

pub struct ChatGpt {
    http: reqwest::Client,
    record: String,
    /// The model and the effort of the settings.
    choice: Mutex<(String, SmartEffort)>,
    /// The access token and its end. The lock is held over a refresh: the refresh tokens rotate.
    access: tokio::sync::Mutex<Option<(String, Instant)>>,
    /// What the server did not take, left out from then on.
    plain: Mutex<(bool, bool)>,
}

impl ChatGpt {
    pub fn new(record: &str) -> Arc<ChatGpt> {
        let choice = Mutex::new((DEFAULT_MODEL.into(), SmartEffort::Medium));
        Arc::new(ChatGpt { http: client(), record: record.into(), choice, access: Default::default(), plain: Mutex::new((false, false)) })
    }

    /// The model and the effort of the settings, for the requests from now on.
    pub fn choose(&self, model: &str, effort: SmartEffort) {
        let mut choice = self.choice.lock().unwrap();
        if *choice != (model.to_string(), effort) {
            *choice = (model.into(), effort);
            // What one model did not take another may.
            *self.plain.lock().unwrap() = (false, false);
        }
    }

    #[cfg(test)]
    pub(super) fn uses_effort(&self) -> bool {
        !self.plain.lock().unwrap().0
    }

    /// Forgets the access token: the sign-in changed.
    pub async fn forget(&self) {
        *self.access.lock().await = None;
    }

    /// The same lock covers the last write of a refresh and deletion.
    pub(super) async fn sign_out(&self) {
        let mut access = self.access.lock().await;
        *access = None;
        sign_out(&self.record);
    }

    async fn access(&self, permission: Option<&super::Permission>) -> Result<String, ModelError> {
        let mut access = self.access.lock().await;
        if let Some((token, end)) = access.as_ref() {
            if Instant::now() < *end {
                return Ok(token.clone());
            }
        }
        let record = stored(&self.record).ok_or(ModelError::SignIn)?;
        if let Some(grant) = permission { grant.check()?; }
        let tokens = token(&self.http, &[("grant_type", "refresh_token"), ("client_id", &record.client_id), ("refresh_token", &record.refresh_token), ("resource", API)]).await?;
        // The new token is kept even when the permission is gone by now: the old one may be dead already, and a sign-out
        // deletes the record after this, under the same lock.
        if let Some(refresh_token) = tokens.refresh_token {
            keep(&self.record, &Record { refresh_token, ..record }).map_err(ModelError::Failed)?;
        }
        if let Some(grant) = permission { grant.check()?; }
        let end = Instant::now() + Duration::from_secs(tokens.expires_in.unwrap_or(3600).saturating_sub(60));
        *access = Some((tokens.access_token.clone(), end));
        Ok(tokens.access_token)
    }

    /// The models the plan offers to a list.
    pub async fn models(&self) -> Result<Vec<String>, ModelError> {
        let token = self.access(None).await?;
        let response = self.http.get(format!("{API}/models")).bearer_auth(token).timeout(Duration::from_secs(20)).send().await.map_err(|e| ModelError::Failed(e.to_string()))?;
        if !response.status().is_success() {
            return Err(ModelError::Refused(exact(response).await));
        }
        let body = response.bytes().await.map_err(|e| ModelError::Failed(e.to_string()))?;
        let v: Value = serde_json::from_slice(&body).map_err(|e| ModelError::Failed(e.to_string()))?;
        let list = v.get("models").or_else(|| v.get("data")).and_then(Value::as_array).cloned().unwrap_or_default();
        Ok(list.iter().filter(|m| m.get("visibility").and_then(Value::as_str).is_none_or(|v| v == "list")).filter_map(|m| m.get("slug").or_else(|| m.get("id")).and_then(Value::as_str).map(str::to_string)).collect())
    }

    /// Opens the connection before the request is known.
    pub(super) async fn warm(&self, permission: Option<&super::Permission>) {
        if let Ok(token) = self.access(permission).await {
            if permission.is_some_and(|grant| grant.check().is_err()) { return; }
            let _ = self.http.get(format!("{API}/models")).bearer_auth(token).timeout(Duration::from_secs(10)).send().await;
        }
    }

    /// `system`: instructions of its own instead of those of a plan; its answer is plain text.
    fn body(&self, turns: &[Turn], system: Option<&str>, with_effort: bool, with_format: bool) -> Value {
        // The server takes the JSON format only when a message of the input, not the instructions, says "json".
        let format = with_format && system.is_none();
        let unsaid = format && !turns.iter().any(|t| t.text.to_ascii_lowercase().contains("json"));
        let input: Vec<Value> = turns
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let (role, kind) = if t.user { ("user", "input_text") } else { ("assistant", "output_text") };
                let mut text = t.text.clone();
                if unsaid && i + 1 == turns.len() {
                    text.push_str("\nAnswer with one JSON object.");
                }
                let mut content = vec![json!({ "type": kind, "text": text })];
                if let Some(png) = &t.picture {
                    content.push(json!({ "type": "input_image", "image_url": format!("data:image/png;base64,{png}") }));
                }
                json!({ "role": role, "content": content })
            })
            .collect();
        let (model, effort) = self.choice.lock().unwrap().clone();
        let instructions = system.unwrap_or(super::plan::INSTRUCTION);
        let mut body = json!({ "model": model, "instructions": instructions, "input": input, "store": false, "stream": true });
        if with_effort {
            body["reasoning"] = json!({ "effort": effort.word() });
        }
        if format {
            body["text"] = json!({ "format": { "type": "json_object" } });
        }
        body
    }

    pub(super) async fn stream(&self, turns: Vec<Turn>, system: Option<&str>, out: mpsc::UnboundedSender<String>, permission: Option<&super::Permission>) -> Result<(), ModelError> {
        let mut renewed = false;
        let mut response = loop {
            let token = self.access(permission).await?;
            let (no_effort, no_format) = *self.plain.lock().unwrap();
            let request = self
                .http
                .post(format!("{API}/responses"))
                .bearer_auth(token)
                .header("Content-Type", "application/json")
                .timeout(Duration::from_secs(120))
                .body(self.body(&turns, system, !no_effort, !no_format).to_string());
            if let Some(grant) = permission { grant.check()?; }
            let response = request.send().await.map_err(not_sent)?;
            let status = response.status();
            if status.is_success() {
                break response;
            }
            // The access token ran out earlier than it said: one new one, then the person signs in again.
            if status.as_u16() == 401 && !renewed {
                renewed = true;
                *self.access.lock().await = None;
                continue;
            }
            let retry_after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
            let words = exact(response).await;
            // A field the plan's endpoint does not take is left out, once.
            if status.as_u16() == 400 && !no_effort && words.contains("reasoning") {
                tracing::warn!("smart: ChatGPT does not take the reasoning effort ({})", status.as_u16());
                self.plain.lock().unwrap().0 = true;
                continue;
            }
            if status.as_u16() == 400 && !no_format && (words.contains("format") || words.contains("json")) {
                tracing::warn!("smart: ChatGPT does not take the answer format ({})", status.as_u16());
                self.plain.lock().unwrap().1 = true;
                continue;
            }
            return Err(refusal(status.as_u16(), retry_after, words));
        };
        let mut buffer = Vec::new();
        loop {
            let Some(chunk) = response.chunk().await.map_err(|e| ModelError::Failed(e.to_string()))? else {
                return Err(ModelError::Failed("the answer ended before it was complete".into()));
            };
            buffer.extend_from_slice(&chunk);
            while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buffer.drain(..=end).collect();
                match event(&String::from_utf8_lossy(&line))? {
                    Some(Event::Text(text)) => {
                        // Nobody listens any more: the task ended.
                        if out.send(text).is_err() {
                            return Ok(());
                        }
                    }
                    Some(Event::Completed) => return Ok(()),
                    None => {}
                }
            }
        }
    }
}

enum Event {
    Text(String),
    Completed,
}

/// One line of the stream.
fn event(line: &str) -> Result<Option<Event>, ModelError> {
    let Some(data) = line.trim().strip_prefix("data:") else { return Ok(None) };
    let Ok(v) = serde_json::from_str::<Value>(data.trim()) else { return Ok(None) };
    Ok(match v.get("type").and_then(Value::as_str).unwrap_or_default() {
        "response.output_text.delta" => v.get("delta").and_then(Value::as_str).map(|d| Event::Text(d.to_string())),
        "response.completed" => Some(Event::Completed),
        "response.failed" | "response.incomplete" | "error" => return Err(ModelError::Failed(data.trim().chars().take(1500).collect())),
        _ => None,
    })
}

impl Model for ChatGpt {
    fn name(&self) -> &'static str {
        "ChatGPT"
    }

    fn ask(self: Arc<Self>, turns: Vec<Turn>, out: mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>> {
        Box::pin(async move { self.stream(turns, None, out, None).await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the internet the name of the server does not resolve; a name that never does stands for it.
    #[tokio::test]
    async fn t801_a_request_that_does_not_reach_the_server_says_there_is_no_network() {
        let error = client().get("https://no-such-host.invalid/").send().await.unwrap_err();
        assert!(matches!(not_sent(error), ModelError::Offline));
    }

    #[test]
    fn the_challenge_is_the_one_of_rfc_7636() {
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let id = new_host_id();
        assert!(id.starts_with("urn:uuid:") && id.len() == 45 && id.as_bytes()[23] == b'4', "{id}");
    }

    #[test]
    fn the_answer_of_the_browser() {
        assert_eq!(callback("/auth/callback?code=c1&state=s&client_id=oaiapp_1", "s"), Ok(Callback { code: "c1".into(), client_id: Some("oaiapp_1".into()) }));
        assert!(callback("/auth/callback?code=c1&state=other", "s").is_err());
        assert_eq!(callback("/auth/callback?error=access_denied&state=s", "s"), Err("access_denied: ".into()));
    }

    #[test]
    fn the_lines_of_the_stream() {
        assert!(matches!(event(r#"data: {"type":"response.output_text.delta","delta":"a"}"#), Ok(Some(Event::Text(t))) if t == "a"));
        assert!(matches!(event(r#"data: {"type":"response.completed"}"#), Ok(Some(Event::Completed))));
        assert!(matches!(event("event: response.created"), Ok(None)));
        assert!(event(r#"data: {"type":"response.failed"}"#).is_err());
    }

    #[test]
    fn the_reasons_the_person_is_told() {
        let words = |status: u16, body: &str| format!("{status} X: {body}");
        assert_eq!(refusal(401, None, words(401, "{}")), ModelError::SignIn);
        assert_eq!(refusal(400, None, words(400, r#"{"error":"invalid_grant"}"#)), ModelError::SignIn);
        assert_eq!(refusal(429, None, words(429, "{}")), ModelError::Limit(None));
        for (retry, body) in [(Some(600), "{}"), (None, r#"{"error":{"resets_in_seconds":600}}"#)] {
            assert!(matches!(refusal(429, retry, words(429, body)), ModelError::Limit(Some(r)) if r.said.contains(':') && r.at.is_some()), "{body}");
        }
        assert!(matches!(refusal(403, None, words(403, "no")), ModelError::Refused(_)));
        assert!(matches!(refusal(500, None, words(500, "no")), ModelError::Failed(_)));
    }

    #[test]
    fn the_request_gives_no_tools_and_keeps_nothing() {
        let body = ChatGpt::new("Aisana-test-none").body(&[Turn { user: true, text: "a".into(), picture: None }, Turn { user: false, text: "b".into(), picture: None }], None, true, true);
        assert!(body.get("tools").is_none());
        assert_eq!((&body["store"], &body["stream"], &body["reasoning"]["effort"]), (&json!(false), &json!(true), &json!("medium")));
        assert_eq!(body["input"][1]["content"][0]["type"], "output_text");
    }

    /// gpt-6.2-sol answered: "Response input messages must contain the word 'json' in some form to use 'text.format'".
    #[test]
    fn t801_a_request_for_json_says_so_in_a_message_of_the_input() {
        let model = ChatGpt::new("Aisana-test-none");
        let turns = [Turn { user: true, text: "Request: what is 2+2?".into(), picture: None }];
        let body = model.body(&turns, None, true, true);
        assert_eq!(body["text"]["format"]["type"], "json_object");
        assert_eq!(body["input"][0]["content"][0]["text"], "Request: what is 2+2?\nAnswer with one JSON object.");
        // A plain question of the "Text" window asks for no format and gets no words of ours.
        let plain = model.body(&turns, Some("Translate."), true, true);
        assert!(plain.get("text").is_none());
        assert_eq!(plain["input"][0]["content"][0]["text"], "Request: what is 2+2?");
    }
}
