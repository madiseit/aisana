//! The plain-text call to the local model that the assistant functions of M22 share (dictation `clean`, `text_transform`,
//! the day brief). The tool call of a command (`llm.rs`) has its own schema; here the answer is free text, and every caller
//! checks it (`dictation::accept_clean`, `textops::accept_transform`, `brief::check_brief`) before it is used.

use std::time::{Duration, Instant};

use serde_json::Value;

use super::dictation;
use crate::ai::supervisor::Supervisor;

/// `POST /v1/chat/completions` with `body`; the text of the first answer. Any failure is `None`; the status only goes to the
/// log, never the body (it may echo the text of the user).
pub async fn chat_text_at(port: u16, key: &str, body: &Value, timeout: Duration) -> Option<String> {
    let client = reqwest::Client::builder().timeout(timeout).build().ok()?;
    let answer = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .bearer_auth(key)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(body).ok()?)
        .send()
        .await
        .map_err(|e| tracing::warn!("assistant model: {}", e.without_url()))
        .ok()?;
    if !answer.status().is_success() {
        tracing::warn!("assistant model: HTTP {}", answer.status().as_u16());
        return None;
    }
    dictation::parse_clean_completion(&answer.text().await.ok()?).filter(|t| !t.is_empty())
}

/// Starts the model server when it is not running, then `chat_text_at`.
pub async fn chat_text(sup: &Supervisor, body: &Value, timeout: Duration) -> Option<String> {
    let (port, key) = sup.ensure_llm().await.map_err(|f| tracing::warn!("assistant model: {}", f.detail)).ok()?;
    let answer = chat_text_at(port, &key, body, timeout).await;
    sup.touch_llm();
    answer
}

/// `answer` when it comes within `limit`. The call itself goes on in its own task: a model that is still loading is not
/// stopped half way and is ready for the next phrase.
pub async fn within<F>(limit: Duration, answer: F) -> Option<String>
where
    F: std::future::Future<Output = Option<String>> + Send + 'static,
{
    tokio::time::timeout(limit, tokio::spawn(answer)).await.ok()?.ok()?
}

/// T62.5 (DATA_MODEL.md 22): a dictation in another language, by the local model. `None`: there is no model (the mode
/// `commands`, or it cannot start), or no usable answer came within 8 s; the caller writes what was said.
pub async fn translate_dictation(sup: &Supervisor, from: &str, to: &str, raw: &str, dictionary: &[String]) -> Option<String> {
    use crate::ai::failure::Server;
    if sup.commands_only() || (!sup.is_up(Server::Llm) && !sup.can_start(Server::Llm)) {
        return None;
    }
    let body = dictation::translate_request_body(raw, from, to, dictionary);
    let sup = sup.clone();
    let answer = within(dictation::TRANSLATE_TIMEOUT, async move { chat_text(&sup, &body, dictation::TRANSLATE_TIMEOUT).await }).await?;
    dictation::accept_translation(raw, &answer)
}

/// The `clean` pass of a dictation: the text of the model when it passes the guard, else the raw text. T54.5: without
/// the model (the mode `commands`, or a model that cannot start) the rules of the language clean it on the PC.
pub async fn clean_dictation(sup: &Supervisor, lang: &str, raw: &str, dictionary: &[String]) -> String {
    use crate::ai::failure::Server;
    if sup.commands_only() || (!sup.is_up(Server::Llm) && !sup.can_start(Server::Llm)) {
        return super::plainclean::clean(raw, &super::plainclean::rules(lang));
    }
    let body = dictation::clean_request_body(raw, lang, dictionary);
    let started = Instant::now();
    let answer = chat_text(sup, &body, dictation::CLEAN_TIMEOUT).await;
    match answer {
        Some(cleaned) => dictation::accept_clean(raw, &cleaned, started.elapsed()),
        None => raw.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T62.5: a model that answers too late gives nothing, so the text goes in as it was said.
    #[tokio::test]
    async fn a_model_that_is_too_slow_gives_nothing_and_a_fast_one_gives_its_text() {
        let slow = async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            Some("late".to_string())
        };
        let started = Instant::now();
        assert_eq!(within(Duration::from_millis(50), slow).await, None);
        assert!(started.elapsed() < Duration::from_secs(2), "the limit holds");
        assert_eq!(within(Duration::from_secs(2), async { Some("fast".to_string()) }).await.as_deref(), Some("fast"));
        assert_eq!(dictation::TRANSLATE_TIMEOUT, Duration::from_secs(8));
    }
}
