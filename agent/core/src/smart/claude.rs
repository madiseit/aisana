//! T80.0: the second way (D-67): the unchanged Claude Code of the user, with its own sign-in, which the program does not
//! see. One process lives for one task, so that a later turn carries only the changes. It gets no tool.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc;

use super::run::{Fut, Model, ModelError, Reset, Turn};

/// The installed Claude Code: `AISANA_CLAUDE`, the native install, else the one the VS Code extension brings.
pub fn find() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("AISANA_CLAUDE") {
        return Some(path.into()).filter(|p: &PathBuf| p.is_file());
    }
    let home = dirs::home_dir()?;
    let native = home.join(".local").join("bin").join(if cfg!(windows) { "claude.exe" } else { "claude" });
    if native.is_file() {
        return Some(native);
    }
    let mut found: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(home.join(".vscode").join("extensions"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let version = name.strip_prefix("anthropic.claude-code-")?.split('-').next()?.split('.').filter_map(|n| n.parse().ok()).collect();
            let exe = e.path().join("resources").join("native-binary").join("claude.exe");
            exe.is_file().then_some((version, exe))
        })
        .collect();
    found.sort();
    found.pop().map(|f| f.1)
}

/// Whether the user is signed in to their Claude Code (`claude auth status`); `None` when it does not say. Only that
/// one field is read: the answer also names the account.
pub async fn signed_in(exe: &PathBuf) -> Option<bool> {
    let mut cmd = Command::new(exe);
    cmd.args(["auth", "status"]).env_remove("CLAUDECODE").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = tokio::time::timeout(Duration::from_secs(10), cmd.output()).await.ok()?.ok()?;
    status(&out.stdout)
}

fn status(out: &[u8]) -> Option<bool> {
    serde_json::from_slice::<Value>(out).ok()?.get("loggedIn")?.as_bool()
}

fn arguments(model: &str, effort: &str, system: &str) -> Vec<String> {
    let fixed = [
        "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages",
        // No tool, no MCP server, nothing of the user's customizations, nothing written to its history.
        "--tools", "", "--strict-mcp-config", "--safe-mode", "--disable-slash-commands", "--no-session-persistence",
        "--effort", effort, "--model", model, "--system-prompt", system,
    ];
    fixed.iter().map(|s| s.to_string()).collect()
}

struct Talk {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    /// Turns of the user it has heard.
    heard: usize,
}

fn start(exe: &PathBuf, model: &str, effort: &str, system: &str) -> Result<Talk, ModelError> {
    let work = std::env::temp_dir().join("aisana-smart");
    let _ = std::fs::create_dir_all(&work);
    let mut cmd = Command::new(exe);
    cmd.args(arguments(model, effort, system)).current_dir(&work).env_remove("CLAUDECODE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd.spawn().map_err(|e| ModelError::Failed(format!("Claude Code did not start: {e}")))?;
    let stdin = child.stdin.take().ok_or(ModelError::Failed("no input".into()))?;
    let lines = BufReader::new(child.stdout.take().ok_or(ModelError::Failed("no output".into()))?).lines();
    Ok(Talk { _child: child, stdin, lines, heard: 0 })
}

enum Line {
    Text(String),
    End(Result<(), String>),
}

fn line(text: &str) -> Option<Line> {
    let v: Value = serde_json::from_str(text).ok()?;
    match v.get("type").and_then(Value::as_str)? {
        "stream_event" => v.pointer("/event/delta").filter(|d| d.get("type").and_then(Value::as_str) == Some("text_delta"))?.get("text").and_then(Value::as_str).map(|t| Line::Text(t.to_string())),
        "result" => {
            let failed = v.get("is_error").and_then(Value::as_bool).unwrap_or(false);
            Some(Line::End(if failed { Err(v.get("result").and_then(Value::as_str).unwrap_or(text).chars().take(500).collect()) } else { Ok(()) }))
        }
        _ => None,
    }
}

/// T80.2: what Claude Code says about a request it could not do, as one of the reasons the person is told.
fn reason(words: &str) -> ModelError {
    let low = words.to_lowercase();
    let has = |signs: &[&str]| signs.iter().any(|s| low.contains(s));
    if has(&["usage limit", "hit your limit", "limit reached", "rate limit", "session limit", "weekly limit"]) {
        // "... limit reached|1735689600", or "... resets 3pm (Asia/Almaty)".
        let at = words.rsplit_once('|').and_then(|(_, t)| t.trim().parse::<u64>().ok()).map(super::reset_at);
        let said = || {
            let after = &words[low.find("resets ")? + "resets ".len()..];
            let said = after.split(['(', '·', '.', '\n']).next()?.trim().to_string();
            (!said.is_empty()).then_some(Reset { said, at: None })
        };
        // Only where the small letters are as long as the words is the place in them the same.
        ModelError::Limit(at.or_else(|| (low.len() == words.len()).then(said).flatten()))
    } else if has(&["/login", "log in", "logged in", "invalid api key", "authentication_error", "oauth", "unauthorized"]) {
        ModelError::SignIn
    } else if has(&["enotfound", "econnrefused", "econnreset", "etimedout", "eai_again", "fetch failed", "unable to connect", "connection error", "network"]) {
        ModelError::Offline
    } else {
        ModelError::Failed(words.to_string())
    }
}

pub struct ClaudeCode {
    exe: PathBuf,
    model: String,
    effort: &'static str,
    system: String,
    talk: tokio::sync::Mutex<Option<Talk>>,
}

impl ClaudeCode {
    pub fn new(exe: PathBuf, model: String, effort: &'static str) -> Arc<ClaudeCode> {
        Arc::new(ClaudeCode { exe, model, effort, system: super::plan::INSTRUCTION.into(), talk: Default::default() })
    }

    /// One with instructions of its own instead of those of a plan.
    pub fn with_system(exe: PathBuf, model: String, effort: &'static str, system: &str) -> Arc<ClaudeCode> {
        Arc::new(ClaudeCode { exe, model, effort, system: system.into(), talk: Default::default() })
    }

    /// The process is started before the window is read.
    pub async fn warm(&self) {
        let mut talk = self.talk.lock().await;
        if talk.is_none() {
            *talk = start(&self.exe, &self.model, self.effort, &self.system).ok();
        }
    }

    async fn one(&self, turns: Vec<Turn>, out: mpsc::UnboundedSender<String>) -> Result<(), ModelError> {
        let mut slot = self.talk.lock().await;
        let said: Vec<&str> = turns.iter().filter(|t| t.user).map(|t| t.text.as_str()).collect();
        // A new conversation, or an answer that was cut off: the process begins anew and is told everything.
        let fresh = slot.as_ref().is_none_or(|t| t.heard + 1 != said.len() && t.heard != 0);
        if fresh {
            *slot = Some(start(&self.exe, &self.model, self.effort, &self.system)?);
        }
        let talk = slot.as_mut().ok_or(ModelError::Failed("Claude Code is not running".into()))?;
        let words = if talk.heard == 0 { turns.iter().map(|t| if t.user { t.text.clone() } else { format!("You answered: {}", t.text) }).collect::<Vec<_>>().join("\n") } else { said.last().copied().unwrap_or_default().to_string() };
        let mut content = vec![json!({ "type": "text", "text": words })];
        if let Some(png) = turns.iter().rev().find(|t| t.user).and_then(|t| t.picture.as_deref()) {
            content.push(json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": png } }));
        }
        let message = json!({ "type": "user", "message": { "role": "user", "content": content } });
        talk.stdin.write_all(format!("{message}\n").as_bytes()).await.map_err(|e| ModelError::Failed(e.to_string()))?;
        talk.stdin.flush().await.map_err(|e| ModelError::Failed(e.to_string()))?;
        // Until the end of this answer the process counts as out of step.
        talk.heard = usize::MAX - 1;
        loop {
            let next = tokio::time::timeout(Duration::from_secs(90), talk.lines.next_line()).await.map_err(|_| ModelError::Failed("Claude Code did not answer".into()))?;
            let Some(text) = next.map_err(|e| ModelError::Failed(e.to_string()))? else {
                *slot = None;
                return Err(ModelError::Failed("Claude Code ended without an answer".into()));
            };
            match line(&text) {
                Some(Line::Text(t)) => {
                    let _ = out.send(t);
                }
                Some(Line::End(Ok(()))) => {
                    talk.heard = said.len();
                    return Ok(());
                }
                Some(Line::End(Err(why))) => {
                    *slot = None;
                    return Err(reason(&why));
                }
                None => {}
            }
        }
    }
}

impl Model for ClaudeCode {
    fn name(&self) -> &'static str {
        "Claude"
    }

    fn ask(self: Arc<Self>, turns: Vec<Turn>, out: mpsc::UnboundedSender<String>) -> Fut<'static, Result<(), ModelError>> {
        Box::pin(async move { self.one(turns, out).await })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_no_tool_and_keeps_no_history() {
        let args = arguments("sonnet", "low", "s");
        let after = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].as_str());
        assert_eq!(after("--tools"), Some(""));
        assert_eq!((after("--model"), after("--effort")), (Some("sonnet"), Some("low")));
        for flag in ["--strict-mcp-config", "--safe-mode", "--no-session-persistence"] {
            assert!(args.iter().any(|a| a == flag), "{flag}");
        }
    }

    #[test]
    fn the_reasons_the_person_is_told() {
        assert!(matches!(reason("Claude AI usage limit reached|4102444800"), ModelError::Limit(Some(r)) if r.said.contains(':') && r.at == Some(4102444800)));
        assert_eq!(reason("You've hit your limit · resets 3pm (Asia/Almaty)"), ModelError::Limit(Some(Reset { said: "3pm".into(), at: None })));
        assert_eq!(reason("Invalid API key · Please run /login"), ModelError::SignIn);
        assert_eq!(reason("API Error: Connection error."), ModelError::Offline);
        assert_eq!(reason("something else"), ModelError::Failed("something else".into()));
    }

    #[test]
    fn only_the_sign_in_is_read_of_its_status() {
        assert_eq!(status(br#"{"loggedIn":true,"email":"someone@example.com"}"#), Some(true));
        assert_eq!(status(br#"{"loggedIn":false}"#), Some(false));
        assert_eq!(status(b"Not logged in"), None);
    }

    #[test]
    fn the_lines_of_its_answer() {
        assert!(matches!(line(r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"a"}}}"#), Some(Line::Text(t)) if t == "a"));
        assert!(matches!(line(r#"{"type":"result","is_error":false,"result":"a"}"#), Some(Line::End(Ok(())))));
        assert!(matches!(line(r#"{"type":"result","is_error":true,"result":"limit"}"#), Some(Line::End(Err(w))) if w == "limit"));
        assert!(line(r#"{"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"a"}}}"#).is_none());
    }
}
