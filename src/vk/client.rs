use super::{API_BASE, API_VERSION, USER_AGENT};
use crate::diagnostics::{self, Event};
use serde_json::Value;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum VkError {
    Network(String),
    Api {
        code: i64,
        message: String,
        subcode: Option<i64>,
        captcha_sid: Option<String>,
        captcha_img: Option<String>,
        validation_type: Option<String>,
        validation_sid: Option<String>,
        phone_mask: Option<String>,
    },
    AuthRequired(String),
    TokenExpired,
    Parse(String),
    Unsupported(String),
    Cancelled,
}

impl VkError {
    pub fn is_expired(&self) -> bool {
        match self {
            VkError::TokenExpired => true,
            VkError::Api { code, .. } => matches!(code, 5 | 1114 | 1117),
            _ => false,
        }
    }

    pub fn is_network(&self) -> bool {
        matches!(self, VkError::Network(_))
    }

    /// Human readable message for the UI (never exposes raw stack traces or tokens).
    pub fn user_message(&self) -> String {
        match self {
            VkError::Network(_) => "Нет подключения к интернету".into(),
            VkError::TokenExpired => "Сессия истекла. Войдите в аккаунт повторно".into(),
            VkError::AuthRequired(m) => m.clone(),
            VkError::Unsupported(m) => m.clone(),
            VkError::Cancelled => "Операция отменена".into(),
            VkError::Parse(_) => "Сервис вернул неожиданный ответ. Попробуйте ещё раз".into(),
            VkError::Api { code, message, .. } => match code {
                5 | 1114 | 1117 => "Сессия истекла. Войдите в аккаунт повторно".into(),
                6 | 9 | 29 => "Слишком много запросов. Попробуйте немного позже".into(),
                15 => "Доступ запрещён: это действие недоступно для вашего аккаунта".into(),
                18 | 19 => "Эта композиция недоступна".into(),
                30 => "Для этого действия необходим дополнительный доступ".into(),
                100 | 113 | 114 => "Параметр запроса указан неверно".into(),
                201 => "Для этого действия необходим дополнительный доступ".into(),
                500..=599 => "Сервис VK временно недоступен. Попробуйте позже".into(),
                _ => {
                    if message.is_empty() {
                        "Не удалось выполнить запрос к VK".into()
                    } else {
                        format!("Не удалось выполнить запрос: {message}")
                    }
                }
            },
        }
    }
}

impl std::fmt::Display for VkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.user_message())
    }
}

impl std::error::Error for VkError {}

impl From<reqwest::Error> for VkError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            VkError::Network("timeout".into())
        } else {
            VkError::Network(e.without_url().to_string())
        }
    }
}

pub fn api_error_from_value(error: &Value) -> VkError {
    let code = error.get("error_code").and_then(Value::as_i64).unwrap_or(0);
    let msg = error
        .get("error_text")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| error.get("error_msg").and_then(Value::as_str))
        .unwrap_or("")
        .to_string();
    let subcode = error.get("error_subcode").and_then(Value::as_i64);
    let captcha_sid = error.get("captcha_sid").and_then(|v| {
        v.as_str()
            .map(str::to_string)
            .or_else(|| v.as_i64().map(|n| n.to_string()))
    });
    let captcha_img = error
        .get("captcha_img")
        .and_then(Value::as_str)
        .map(str::to_string);
    let validation_type = error
        .get("validation_type")
        .and_then(Value::as_str)
        .map(str::to_string);
    let validation_sid = error
        .get("validation_sid")
        .and_then(Value::as_str)
        .map(str::to_string);
    let phone_mask = error
        .get("phone_mask")
        .and_then(Value::as_str)
        .map(str::to_string);
    if matches!(code, 5 | 1114 | 1117) {
        return VkError::TokenExpired;
    }
    VkError::Api {
        code,
        message: msg,
        subcode,
        captcha_sid,
        captcha_img,
        validation_type,
        validation_sid,
        phone_mask,
    }
}

/// Checks a decoded VK API body and returns the `response` payload or a typed error.
pub fn unwrap_vk_response(v: Value) -> Result<Value, VkError> {
    if let Some(err) = v.get("error") {
        // `error` can be an object (standard API error) or a plain string (OAuth token endpoint).
        if err.is_object() {
            return Err(api_error_from_value(err));
        }
        if let Some(s) = err.as_str() {
            let mut err_obj = serde_json::Map::new();
            err_obj.insert("error_msg".into(), Value::String(s.into()));
            if let Some(obj) = v.as_object() {
                for key in [
                    "error_code",
                    "error_subcode",
                    "error_text",
                    "validation_type",
                    "validation_sid",
                    "phone_mask",
                    "captcha_sid",
                    "captcha_img",
                    "redirect_uri",
                ] {
                    if let Some(val) = obj.get(key) {
                        err_obj.insert(key.into(), val.clone());
                    }
                }
            }
            return Err(api_error_from_value(&Value::Object(err_obj)));
        }
        return Err(VkError::AuthRequired("Не удалось выполнить вход".into()));
    }
    Ok(v.get("response").cloned().unwrap_or(Value::Null))
}

#[derive(Clone)]
pub struct VkClient {
    http: reqwest::Client,
    token: Arc<RwLock<String>>,
    pub device_id: String,
    pub user_agent: String,
    renewal: Option<Arc<Renewal>>,
    #[cfg(test)]
    replies: Option<Arc<std::sync::Mutex<std::collections::VecDeque<(String, Value)>>>>,
}

pub(crate) fn expiry(now: i64, ttl: i64) -> i64 {
    if ttl > 0 { now.saturating_add(ttl) } else { 0 }
}

struct Renewal {
    expires_at: AtomicI64,
    next_attempt: AtomicI64,
    id: i64,
    exchange: tokio::sync::Mutex<String>,
}
impl VkClient {
    pub fn with_session(mut self, id: i64, exchange: String, expires_at: i64) -> Self {
        self.renewal = Some(Arc::new(Renewal {
            id,
            exchange: tokio::sync::Mutex::new(exchange),
            expires_at: AtomicI64::new(expires_at),
            next_attempt: AtomicI64::new(0),
        }));
        self
    }
    async fn exchange(&self, token: &str) -> Result<String, VkError> {
        let v = self
            .call_once(
                "execute.getUserInfo",
                &[
                    ("func_v", "30".into()),
                    ("androidVersion", "32".into()),
                    ("androidManufacturer", "Wavely".into()),
                    ("androidModel", "Wavely".into()),
                    ("needExchangeToken", "1".into()),
                    ("fields", "screen_name".into()),
                ],
                token,
            )
            .await?;
        v.get("exchange_token")
            .or_else(|| v.get("exchangeToken"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| VkError::Parse("Missing exchange token".into()))
    }
    fn persist_session(
        &self,
        id: i64,
        previous: &str,
        next: &str,
        exchange: &str,
        expires_at: i64,
    ) -> Result<(), VkError> {
        #[cfg(test)]
        if self.replies.is_some() {
            return Ok(());
        }
        let mut secret = crate::accounts::read_secret(id).ok_or(VkError::Cancelled)?;
        if secret.access_token != previous {
            return Err(VkError::Cancelled);
        }
        secret.access_token = next.into();
        secret.exchange_token = exchange.into();
        secret.expires_at = expires_at;
        secret.saved_at = crate::accounts::now_ts();
        match crate::accounts::replace_secret(id, previous, &secret) {
            Ok(true) => Ok(()),
            Ok(false) => Err(VkError::Cancelled),
            Err(_) => Err(VkError::Unsupported(
                (if cfg!(target_os="linux") { "Не удалось сохранить обновлённую сессию в связке ключей" } else { "Не удалось сохранить обновлённую сессию в Windows" }).into(),
            )),
        }
    }
    pub async fn prepare_session(&self) {
        let Some(r) = &self.renewal else { return };
        let now = crate::accounts::now_ts();
        self.renew_if_due(now).await;
        let mut exchange = r.exchange.lock().await;
        if exchange.is_empty() {
            let token = self.token();
            if let Ok(key) = self.exchange(&token).await {
                let _ = self.persist_session(
                    r.id,
                    &token,
                    &token,
                    &key,
                    r.expires_at.load(Ordering::Acquire),
                );
                *exchange = key;
            }
        }
    }
    // Check wall time on wake and on the first API call after sleep. Only
    // proactively rotate a key if VK provided an actual expiry.
    async fn renew_if_due(&self, now: i64) {
        let Some(r) = &self.renewal else { return };
        let token = self.token();
        let end = r.expires_at.load(Ordering::Acquire);
        if end == 0 || end > now + 90 {
            return;
        }
        let retry = r.next_attempt.load(Ordering::Acquire);
        if retry > now
            || r.next_attempt
                .compare_exchange(retry, now + 60, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
        {
            return;
        }
        // An early refresh can fail while the current token still works.
        let _ = self.renew(&token).await;
    }

    async fn renew(&self, previous: &str) -> Result<(), VkError> {
        let r = self.renewal.as_ref().ok_or(VkError::TokenExpired)?;
        let mut key = r.exchange.lock().await;
        // A parallel request may have already rotated the pair.
        if self.token() != previous {
            return Ok(());
        }
        if key.is_empty() {
            *key = self.exchange(previous).await?;
        }
        let params = [
            ("exchange_tokens", key.clone()),
            ("scope", "all".into()),
            ("initiator", "expired_token".into()),
            ("active_index", "0".into()),
            ("api_id", super::CLIENT_ID.into()),
            ("client_id", super::CLIENT_ID.into()),
            ("client_secret", super::CLIENT_SECRET.into()),
        ];
        let v = self
            // This method authenticates with the exchange key only.
            // Supplying an expired access_token can cause error 5 before rotation.
            .call_once("auth.refreshTokens", &params, "")
            .await?;
        let slot = &v["success"][0];
        if let Some(owner) = super::val_i64(slot, "user_id")
            .or_else(|| super::val_i64(&slot["access_token"], "user_id"))
            && owner != r.id
        {
            return Err(VkError::TokenExpired);
        }
        let access = &slot["access_token"];
        let Some(next) = access
            .get("token")
            .unwrap_or(access)
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            if v.get("success").is_some() {
                return Err(VkError::TokenExpired);
            }
            return Err(VkError::Parse("Invalid renewal response".into()));
        };
        // Save the new access token even if obtaining the next exchange key fails.
        let ttl = super::val_i64(access, "expires_in")
            .or_else(|| super::val_i64(slot, "expires_in"))
            .unwrap_or_default();
        let expires_at = expiry(crate::accounts::now_ts(), ttl);
        self.persist_session(r.id, previous, next, "", expires_at)?;
        r.expires_at.store(expires_at, Ordering::Release);
        self.set_token(next);
        key.clear();
        if let Ok(new_key) = self.exchange(next).await {
            self.persist_session(r.id, next, next, &new_key, expires_at)?;
            *key = new_key;
        }
        Ok(())
    }

    pub fn new(token: impl Into<String>, device_id: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            token: Arc::new(RwLock::new(token.into())),
            device_id: device_id.into(),
            user_agent: USER_AGENT.into(),
            renewal: None,
            #[cfg(test)]
            replies: None,
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn token(&self) -> String {
        self.token.read().map(|t| t.clone()).unwrap_or_default()
    }

    pub fn set_token(&self, token: impl Into<String>) {
        if let Ok(mut t) = self.token.write() {
            *t = token.into();
        }
    }

    /// Low level method call. Adds the standard auth/version/device parameters.
    pub async fn call(&self, method: &str, params: &[(&str, String)]) -> Result<Value, VkError> {
        self.renew_if_due(crate::accounts::now_ts()).await;
        let token = self.token();
        let initial = self.call_once(method, params, &token).await;
        if self.renewal.is_none()
            || !initial.as_ref().is_err_and(|e| e.is_expired())
            || params.iter().any(|(k, _)| *k == "access_token")
        {
            return initial;
        }
        let result = match self.renew(&token).await {
            Ok(()) => self.call_once(method, params, &self.token()).await,
            Err(e) => Err(e),
        };
        // One endpoint rejecting an otherwise valid login must not log out
        // the entire app. Verify identity without passing an explicit user id.
        if result.as_ref().is_err_and(VkError::is_expired) {
            let profile = self.call_once("users.get", &[], &self.token()).await?;
            if self
                .renewal
                .as_ref()
                .is_some_and(|r| super::val_i64(&profile[0], "id") == Some(r.id))
            {
                return Err(VkError::Unsupported(
                    "VK отклонил запрос. Попробуйте позже".into(),
                ));
            }
        }
        result
    }
    async fn call_once(
        &self,
        method: &str,
        params: &[(&str, String)],
        token: &str,
    ) -> Result<Value, VkError> {
        let mut form: Vec<(String, String)> = params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        if !form.iter().any(|(k, _)| k == "v") {
            form.push(("v".into(), API_VERSION.into()));
        }
        if !form.iter().any(|(k, _)| k == "lang") {
            form.push(("lang".into(), "ru".into()));
        }
        if !self.device_id.is_empty() && !form.iter().any(|(k, _)| k == "device_id") {
            form.push(("device_id".into(), self.device_id.clone()));
        }
        if !token.is_empty() && !form.iter().any(|(k, _)| k == "access_token") {
            form.push(("access_token".into(), token.into()));
        }
        self.call_raw(method, &form).await
    }

    /// Convenience wrapper for callers that build owned `(String, String)` pairs.
    pub async fn call_s(
        &self,
        method: &str,
        params: &[(String, String)],
    ) -> Result<Value, VkError> {
        let pairs: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        self.call(method, &pairs).await
    }

    /// Raw method call without automatic token/version injection (for auth methods).
    pub async fn call_raw(
        &self,
        method: &str,
        form: &[(String, String)],
    ) -> Result<Value, VkError> {
        #[cfg(test)]
        if let Some(replies) = &self.replies {
            let (expected, reply) = replies.lock().unwrap().pop_front().unwrap();
            assert_eq!(method, expected);
            if method == "auth.refreshTokens" {
                assert!(!form.iter().any(|(k, _)| k == "access_token"));
                assert!(
                    form.iter()
                        .any(|(k, v)| k == "exchange_tokens" && !v.is_empty())
                );
            }
            return unwrap_vk_response(reply);
        }
        let url = format!("{API_BASE}{method}");
        let method = diagnostics::method(method);
        let mut attempt = 0u32;
        loop {
            let started = std::time::Instant::now();
            let log = |http, vk, result| {
                diagnostics::record(Event::Api {
                    method,
                    attempt: attempt + 1,
                    http,
                    vk,
                    result,
                    ms: started.elapsed().as_millis(),
                })
            };
            let response = self
                .http
                .post(&url)
                .header(reqwest::header::USER_AGENT, &self.user_agent)
                .header(reqwest::header::ACCEPT, "application/json")
                .form(form)
                .send()
                .await;
            let (body, retry_after) = match response {
                Ok(resp) => {
                    let retry = resp
                        .headers()
                        .get(reqwest::header::RETRY_AFTER)
                        .and_then(|h| h.to_str().ok())
                        .and_then(|s| s.trim().parse::<f64>().ok());
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    if text.trim().is_empty() {
                        log(status.as_u16(), 0, "empty_response");
                    }
                    if !status.is_success() && text.trim().is_empty() {
                        if attempt < 3 {
                            attempt += 1;
                            tokio::time::sleep(Duration::from_millis(350 * (1 << attempt))).await;
                            continue;
                        }
                        return Err(VkError::Network(format!("HTTP {status}")));
                    }
                    let value: Value = serde_json::from_str(&text).map_err(|_| {
                        if !text.trim().is_empty() {
                            log(status.as_u16(), 0, "invalid_json");
                        }
                        VkError::Parse(format!("HTTP {status}: invalid JSON"))
                    })?;
                    let code = super::val_i64(&value["error"], "error_code").unwrap_or(0);
                    if !status.is_success() || value.get("error").is_some() {
                        log(status.as_u16(), code, "rejected");
                    } else if method != "other" {
                        log(
                            status.as_u16(),
                            0,
                            if value["response"].is_null() {
                                "missing_response"
                            } else {
                                "ok"
                            },
                        );
                    }
                    (value, retry)
                }
                Err(e) => {
                    log(
                        0,
                        0,
                        if e.is_timeout() {
                            "timeout"
                        } else if e.is_connect() {
                            "connect_failed"
                        } else if e.is_redirect() {
                            "redirect_failed"
                        } else {
                            "request_failed"
                        },
                    );
                    if attempt < 3 && (e.is_timeout() || e.is_connect() || e.is_request()) {
                        attempt += 1;
                        tokio::time::sleep(Duration::from_millis(350 * (1 << attempt))).await;
                        continue;
                    }
                    return Err(e.into());
                }
            };
            match unwrap_vk_response(body) {
                Ok(v) => return Ok(v),
                Err(VkError::Api { code, .. })
                    if (matches!(code, 6 | 9 | 10 | 29) || code >= 500) && attempt < 3 =>
                {
                    attempt += 1;
                    let delay = retry_after
                        .map(|s| s.clamp(0.3, 15.0))
                        .unwrap_or(0.4 * (1u64 << attempt) as f64);
                    tokio::time::sleep(Duration::from_secs_f64(delay)).await;
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_vk_errors_to_user_messages() {
        let expired = unwrap_vk_response(
            json!({"error": {"error_code": 5, "error_msg": "User authorization failed"}}),
        );
        assert!(matches!(expired, Err(VkError::TokenExpired)));
        assert!(expired.unwrap_err().is_expired());
        let denied =
            unwrap_vk_response(json!({"error": {"error_code": 15, "error_msg": "Access denied"}}));
        assert_eq!(
            denied.unwrap_err().user_message(),
            "Доступ запрещён: это действие недоступно для вашего аккаунта"
        );
        let unavailable = unwrap_vk_response(
            json!({"error": {"error_code": 18, "error_msg": "Audio not found"}}),
        );
        assert_eq!(
            unavailable.unwrap_err().user_message(),
            "Эта композиция недоступна"
        );
        let ok = unwrap_vk_response(json!({"response": {"count": 1}}));
        assert_eq!(ok.unwrap()["count"], 1);
    }
}

#[cfg(test)]
mod renewal_tests {
    use super::*;
    use serde_json::json;
    fn mock(rows: Vec<(&str, Value)>) -> VkClient {
        let mut c = VkClient::new("old", "test").with_session(1, String::new(), 0);
        c.replies = Some(Arc::new(std::sync::Mutex::new(
            rows.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        )));
        c
    }
    #[tokio::test]
    async fn renewed_once_and_retried() {
        let c = mock(vec![
            (
                "execute.getUserInfo",
                json!({"response":{"exchange_token":"first"}}),
            ),
            ("audio.get", json!({"error":{"error_code":5}})),
            (
                "auth.refreshTokens",
                json!({"response":{"success":[{"user_id":1,"access_token":{"token":"next"}}]}}),
            ),
            (
                "execute.getUserInfo",
                json!({"response":{"exchange_token":"second"}}),
            ),
            ("audio.get", json!({"response":42})),
        ]);
        c.prepare_session().await;
        let other = c.clone();
        assert_eq!(c.call("audio.get", &[]).await.unwrap(), 42);
        other.renew("old").await.unwrap();
        assert_eq!(other.token(), "next");
        assert_eq!(*other.renewal.unwrap().exchange.lock().await, "second");
    }
    #[tokio::test]
    async fn resumes_after_seven_hours_with_saved_exchange_key() {
        let c = mock(vec![
            ("auth.refreshTokens", json!({"response":{"success":[{"access_token":{"token":"next","expires_in":10800}}]}})),
            ("execute.getUserInfo", json!({"response":{"exchange_token":"second"}})),
            ("audio.get", json!({"response":42})),
        ]).with_session(1, "saved".into(), expiry(crate::accounts::now_ts()-7*3600,10800));
        assert_eq!(c.call("audio.get", &[]).await.unwrap(), 42);
        assert_eq!(c.token(), "next");
        assert!(
            c.renewal.unwrap().expires_at.load(Ordering::Acquire)
                > crate::accounts::now_ts() + 10790
        );
    }
    #[tokio::test]
    async fn method_error_does_not_log_out_a_valid_session() {
        let c = mock(vec![
            ("audio.get", json!({"error":{"error_code":1117}})),
            ("auth.refreshTokens", json!({"response":{"success":[]}})),
            ("users.get", json!({"response":[{"id":1}]})),
        ])
        .with_session(1, "saved".into(), 0);
        assert!(!c.call("audio.get", &[]).await.unwrap_err().is_expired());
    }
    #[tokio::test]
    async fn renewal_rejects_another_account() {
        let c = mock(vec![
            (
                "execute.getUserInfo",
                json!({"response":{"exchange_token":"first"}}),
            ),
            (
                "auth.refreshTokens",
                json!({"response":{"success":[{"access_token":{"token":"foreign","user_id":2}}]}}),
            ),
        ]);
        assert!(c.renew("old").await.unwrap_err().is_expired());
        assert_eq!(c.token(), "old");
    }
    #[tokio::test]
    async fn retries_missing_key_after_outage() {
        let c = mock(vec![
            ("execute.getUserInfo", json!({"error":{"error_code":29}})),
            (
                "execute.getUserInfo",
                json!({"response":{"exchange_token":"recovered"}}),
            ),
        ]);
        c.prepare_session().await;
        c.prepare_session().await;
        c.prepare_session().await;
        assert_eq!(*c.renewal.unwrap().exchange.lock().await, "recovered");
    }
    #[tokio::test]
    async fn rejected_or_temporary() {
        let c = mock(vec![
            ("audio.get", json!({"error":{"error_code":15}})),
            ("audio.get", json!({"error":{"error_code":5}})),
            ("execute.getUserInfo", json!({"error":{"error_code":5}})),
            ("users.get", json!({"error":{"error_code":5}})),
        ]);
        assert!(!c.call("audio.get", &[]).await.unwrap_err().is_expired());
        assert!(c.call("audio.get", &[]).await.unwrap_err().is_expired());
        assert_eq!(c.token(), "old");
    }
}

#[cfg(all(test, windows))]
#[tokio::test]
#[ignore = "Rotates the active Wavely session. Close the client and opt in first."]
async fn verify_live_rotation() {
    assert!(std::env::var("WAVELY_TEST_ROTATION").as_deref() == Ok("1"));
    let store = crate::accounts::AccountStore::load();
    let account = store
        .active()
        .filter(|a| a.has_session && !a.needs_reauth)
        .unwrap();
    let id = account.id;
    let original = crate::accounts::read_secret(id).unwrap();
    assert!(!original.exchange_token.is_empty());
    let client = VkClient::new(original.access_token.clone(), store.device_id.clone())
        .with_session(id, original.exchange_token, original.expires_at);
    let response = client.renew(&original.access_token).await;
    if let Err(e) = response {
        panic!("VK did not rotate: {}", e.user_message());
    }
    let saved = crate::accounts::read_secret(id).unwrap();
    assert!(saved.access_token == client.token());
    assert!(!saved.exchange_token.is_empty());
    let reloaded = VkClient::new(saved.access_token.clone(), store.device_id);
    let user = reloaded
        .call("users.get", &[])
        .await
        .map_err(|e| e.user_message())
        .unwrap();
    assert!(super::val_i64(&user[0], "id") == Some(id));
    println!(
        "Restored account verified, rotated={}, remaining={}s",
        saved.access_token != original.access_token,
        saved
            .expires_at
            .saturating_sub(crate::accounts::now_ts())
            .max(0)
    );
}
