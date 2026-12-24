//! VK authorization flows mirrored from the Music M reference client.
//!
//! Two flows are available:
//!  * VK ID QR web flow (`auth.getAuthCode` → `auth.checkAuthCode` →
//!    `login.vk.ru/?act=connect_code_auth`);
//!  * the official Android app flow (`auth.validateAccount`, ecosystem OTP,
//!    `/oauth/token` with `grant_type=password|without_password|phone_confirmation_sid`).

use super::client::{VkClient, VkError, unwrap_vk_response};
use super::models::{VkProfile, pick_photo, val_i64, val_str};
use super::{
    ANDROID_AUTH_HEADERS, ANON_TOKEN_ENDPOINT, API_BASE, API_VERSION, CLIENT_ID, CLIENT_SECRET,
    CONNECT_CODE_AUTH_ENDPOINT, QR_API_VERSION, TOKEN_ENDPOINT, USER_AGENT, WEB_USER_AGENT,
};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone)]
pub struct AuthApi {
    challenges: Option<std::sync::mpsc::Sender<Challenge>>,
    http: reqwest::Client,
    pub device_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct QrAuthCode {
    pub auth_code: String,
    pub auth_hash: String,
    pub auth_hash_token: String,
    pub auth_id: String,
    pub auth_url: String,
    pub qr_code_url: String,
    pub expires_in: i64,
    pub anon_token: String,
}

#[derive(Clone, Debug)]
pub enum QrPoll {
    Waiting,
    Scanned,
    Confirmed {
        super_app_token: Option<String>,
        access_token: Option<String>,
        expires_in: i64,
        user_id: Option<i64>,
    },
    Expired,
    WrongCode,
}

#[derive(Clone, Debug, Default)]
pub struct TokenBundle {
    pub access_token: String,
    pub expires_in: i64,
    pub user_id: Option<i64>,
    pub refresh_token: Option<String>,
}

#[derive(Clone, Debug)]
pub enum TokenOutcome {
    Token(TokenBundle),
    NeedValidation {
        validation_type: String,
        validation_sid: String,
        phone_mask: String,
        code_length: Option<u32>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct ValidateAccount {
    pub sid: String,
    pub next_method: Option<String>,
    pub flow_names: Vec<String>,
    pub has_another: bool,
    pub is_phone: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OtpSent {
    pub sid: String,
    pub info: String,
    pub code_length: u32,
}

#[derive(Clone, Debug, Default)]
pub struct VerificationMethod {
    pub name: String,
    pub priority: i64,
    pub info: String,
    pub can_fallback: bool,
}

#[derive(Clone, Debug, Default)]
pub struct OtpChecked {
    pub sid: String,
    pub profile_exist: bool,
    pub can_skip_password: bool,
}

impl AuthApi {
    pub fn new(device_id: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            challenges: None,
            http,
            device_id: device_id.into(),
        }
    }

    pub fn interactive(mut self, challenges: std::sync::mpsc::Sender<Challenge>) -> Self {
        self.challenges = Some(challenges);
        self
    }

    async fn post_json(
        &self,
        url: &str,
        form: &[(String, String)],
        user_agent: &str,
        extra_headers: &[(&str, &str)],
    ) -> Result<Value, VkError> {
        let mut reply = self.send_form(url, form, user_agent, extra_headers).await?;
        // Each challenge belongs only to this request. Preserve the anonymous
        // session, login step and form until the user completes or cancels it.
        for _ in 0..3 {
            let Some(challenge) = Captcha::parse(&reply)? else {
                return Ok(reply);
            };
            let tx = self.challenges.as_ref().ok_or_else(|| {
                VkError::AuthRequired("VK требует проверку. Откройте вход заново".into())
            })?;
            let (answer, rx) = tokio::sync::oneshot::channel();
            tx.send(Challenge {
                url: challenge.url.clone(),
                web: challenge.web,
                answer,
            })
            .map_err(|_| VkError::Cancelled)?;
            let response = tokio::time::timeout(Duration::from_secs(240), rx)
                .await
                .map_err(|_| {
                    VkError::AuthRequired("Время проверки истекло. Попробуйте ещё раз".into())
                })?
                .map_err(|_| VkError::Cancelled)?;
            if response.is_empty() {
                return Err(VkError::AuthRequired(
                    "Не удалось открыть проверку VK. Проверьте WebView2 или войдите по QR-коду"
                        .into(),
                ));
            }
            let mut fields = form.to_vec();
            challenge.append(&mut fields, response);
            let mut headers = extra_headers.to_vec();
            let cookie;
            if challenge.web && !challenge.stlid.is_empty() {
                cookie = format!("remixstlid={}", challenge.stlid);
                headers.push(("Cookie", &cookie));
            }
            reply = self.send_form(url, &fields, user_agent, &headers).await?;
        }
        if Captcha::parse(&reply)?.is_some() {
            return Err(VkError::AuthRequired(
                "VK не принял проверку. Попробуйте позже или войдите по QR-коду".into(),
            ));
        }
        Ok(reply)
    }

    async fn send_form(
        &self,
        url: &str,
        form: &[(String, String)],
        user_agent: &str,
        extra_headers: &[(&str, &str)],
    ) -> Result<Value, VkError> {
        let mut req = self
            .http
            .post(url)
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "application/json")
            .form(form);
        if user_agent == USER_AGENT {
            for (k, v) in ANDROID_AUTH_HEADERS {
                req = req.header(k, v);
            }
        }
        for (k, v) in extra_headers {
            req = req.header(*k, *v);
        }
        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if text.trim().is_empty() {
            return Err(VkError::Network(format!("HTTP {status}")));
        }
        serde_json::from_str(&text).map_err(|_| VkError::Parse(format!("HTTP {status}")))
    }

    /// Calls a VK API method with explicit form fields (no automatic token injection).
    async fn api_call_raw(
        &self,
        method_with_query: &str,
        token: &str,
        mut params: Vec<(String, String)>,
    ) -> Result<Value, VkError> {
        let url = format!("{API_BASE}{method_with_query}");
        for key in ["v", "lang", "device_id"] {
            if !params.iter().any(|(k, _)| k == key) {
                let value = match key {
                    "v" => API_VERSION.to_string(),
                    "lang" => "ru".to_string(),
                    _ => self.device_id.clone(),
                };
                if !value.is_empty() {
                    params.push((key.to_string(), value));
                }
            }
        }
        if !token.is_empty() {
            params.push(("access_token".to_string(), token.to_string()));
        }
        let value = self.post_json(&url, &params, USER_AGENT, &[]).await?;
        unwrap_vk_response(value)
    }

    fn common_token_params(&self, anon_token: &str) -> Vec<(String, String)> {
        vec![
            ("client_id".into(), CLIENT_ID.into()),
            ("api_id".into(), CLIENT_ID.into()),
            ("client_secret".into(), CLIENT_SECRET.into()),
            ("device_id".into(), self.device_id.clone()),
            ("https".into(), "1".into()),
            ("lang".into(), "ru".into()),
            ("v".into(), QR_API_VERSION.into()),
            ("anonymous_token".into(), anon_token.into()),
        ]
    }

    /// `POST /oauth/get_anonym_token` — the anonymous token used by the Android app.
    pub async fn get_anon_token(&self) -> Result<String, VkError> {
        let form = vec![
            ("client_id".to_string(), CLIENT_ID.to_string()),
            ("api_id".to_string(), CLIENT_ID.to_string()),
            ("client_secret".to_string(), CLIENT_SECRET.to_string()),
            ("device_id".to_string(), self.device_id.clone()),
            ("https".to_string(), "1".to_string()),
            ("lang".to_string(), "ru".to_string()),
            ("v".to_string(), API_VERSION.to_string()),
        ];
        let value = self
            .post_json(ANON_TOKEN_ENDPOINT, &form, USER_AGENT, &[])
            .await?;
        if let Some(err) = value.get("error") {
            if err.is_object() {
                return Err(super::client::api_error_from_value(err));
            }
            return Err(VkError::AuthRequired(format!(
                "Не удалось получить анонимный токен VK: {}",
                err.as_str().unwrap_or("ошибка")
            )));
        }
        let payload = value.get("response").unwrap_or(&value);
        let token = payload
            .get("token")
            .or_else(|| payload.get("anonymous_token"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if token.is_empty() {
            return Err(VkError::AuthRequired(
                "VK не выдал анонимный токен. Попробуйте позже".into(),
            ));
        }
        Ok(token)
    }

    /// `auth.getAuthCode` — starts the VK ID QR web flow.
    pub async fn get_auth_code(
        &self,
        anon_token: &str,
        force_regenerate: bool,
    ) -> Result<QrAuthCode, VkError> {
        let params = vec![
            ("anonymous_token".into(), anon_token.into()),
            ("device_name".into(), (if cfg!(target_os="linux") { "Wavely Linux" } else { "Wavely Windows" }).into()),
            ("auth_code_flow".into(), "0".into()),
            ("verification_hash".into(), String::new()),
            (
                "force_regenerate".into(),
                if force_regenerate { "1" } else { "0" }.into(),
            ),
            ("is_switcher_flow".into(), String::new()),
        ];
        let method = format!("auth.getAuthCode?v={QR_API_VERSION}&client_id={CLIENT_ID}");
        let v = self.api_call_raw(&method, "", params).await?;
        let code = QrAuthCode {
            auth_code: val_str(&v, "auth_code"),
            auth_hash: val_str(&v, "auth_hash"),
            auth_hash_token: val_str(&v, "auth_hash_token"),
            auth_id: val_str(&v, "auth_id"),
            auth_url: val_str(&v, "auth_url"),
            qr_code_url: val_str(&v, "qr_code_url"),
            expires_in: val_i64(&v, "expires_in").unwrap_or(180),
            anon_token: anon_token.to_string(),
        };
        if code.auth_url.is_empty() && code.qr_code_url.is_empty() {
            return Err(VkError::Parse("VK не вернул ссылку для QR-кода".into()));
        }
        Ok(code)
    }

    /// `auth.checkAuthCode` — polls the QR login state.
    pub async fn check_auth_code(
        &self,
        anon_token: &str,
        auth_hash: &str,
    ) -> Result<QrPoll, VkError> {
        let params = vec![
            ("auth_hash".into(), auth_hash.into()),
            ("web_auth".into(), "1".into()),
            ("anonymous_token".into(), anon_token.into()),
        ];
        let method = format!("auth.checkAuthCode?v={QR_API_VERSION}&client_id={CLIENT_ID}");
        let v = self.api_call_raw(&method, "", params).await?;
        let status = val_i64(&v, "status").unwrap_or(0);
        Ok(match status {
            2 => QrPoll::Confirmed {
                super_app_token: v
                    .get("super_app_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                access_token: v
                    .get("access_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string),
                user_id: val_i64(&v, "user_id"),
                expires_in: val_i64(&v, "expires_in").unwrap_or_default(),
            },
            1 => QrPoll::WrongCode,
            4 => QrPoll::Expired,
            5 => QrPoll::Scanned,
            _ => QrPoll::Waiting,
        })
    }

    /// `auth.validateAuthCode` — submits the code shown on the phone after scanning the QR.
    pub async fn validate_auth_code(
        &self,
        anon_token: &str,
        auth_hash: &str,
        code: &str,
    ) -> Result<bool, VkError> {
        let params = vec![
            ("auth_hash".into(), auth_hash.into()),
            ("validation_code".into(), code.trim().into()),
            ("access_token".into(), anon_token.into()),
            ("anonymous_token".into(), anon_token.into()),
        ];
        let method = format!("auth.validateAuthCode?v={QR_API_VERSION}&client_id={CLIENT_ID}");
        let v = self.api_call_raw(&method, "", params).await?;
        // status 0 = code accepted, 1 = wrong code
        Ok(val_i64(&v, "status").unwrap_or(1) == 0)
    }

    /// Exchanges `super_app_token` from QR confirmation for a user `access_token`.
    pub async fn connect_code_auth(
        &self,
        super_app_token: &str,
        uuid: &str,
    ) -> Result<TokenBundle, VkError> {
        let form = vec![
            ("token".into(), super_app_token.into()),
            ("uuid".into(), uuid.into()),
            ("version".into(), "1".into()),
            ("app_id".into(), CLIENT_ID.into()),
            ("flow_start_state".into(), String::new()),
            ("is_external_carousel".into(), String::new()),
            ("oauth_version".into(), String::new()),
            ("sid".into(), String::new()),
            ("oauth_force_hash".into(), "0".into()),
            ("is_registration".into(), "0".into()),
            ("oauth_response_type".into(), "silent_token".into()),
            ("vkid_oauth_hash".into(), String::new()),
            ("is_oauth_migrated_flow".into(), "0".into()),
            ("oauth_state".into(), String::new()),
            ("to".into(), "aHR0cHM6Ly92ay5ydS8=".into()),
        ];
        let v = self
            .post_json(
                CONNECT_CODE_AUTH_ENDPOINT,
                &form,
                WEB_USER_AGENT,
                &[("Origin", "https://id.vk.ru")],
            )
            .await?;
        let mut token = v
            .get("access_token")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                v.get("data")
                    .and_then(|d| d.get("access_token"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        if token.is_empty() && v.get("data").and_then(|d| d.get("token")).is_some() {
            token = String::new();
        }
        if token.is_empty() {
            return Err(VkError::AuthRequired(
                "VK не выдал токен доступа после подтверждения входа".into(),
            ));
        }
        if let Some(next) = v
            .get("data")
            .and_then(|d| d.get("next_step_url"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            && let Ok(parsed) = url::Url::parse(next)
        {
            let _ = self
                .http
                .get(parsed)
                .header(reqwest::header::USER_AGENT, WEB_USER_AGENT)
                .send()
                .await;
        }
        Ok(TokenBundle {
            access_token: token,
            expires_in: val_i64(&v, "expires_in")
                .or_else(|| val_i64(&v["data"], "expires_in"))
                .unwrap_or(0),
            user_id: None,
            refresh_token: None,
        })
    }

    /// `auth.validateAccount` — first step of the Android password/OTP flow.
    pub async fn validate_account(
        &self,
        anon_token: &str,
        login: &str,
    ) -> Result<ValidateAccount, VkError> {
        let params = vec![
            ("login".into(), login.trim().into()),
            ("force_password".into(), "0".into()),
            (
                "supported_ways".into(),
                "push,sms,callreset,reserve_code,codegen,email,passkey".into(),
            ),
            ("flow_type".into(), "auth_without_password".into()),
            ("api_id".into(), CLIENT_ID.into()),
            ("passkey_supported".into(), "1".into()),
        ];
        let v = self
            .api_call_raw("auth.validateAccount", anon_token, params)
            .await?;
        let next = v.get("next_step").filter(|x| x.is_object());
        let next_method = next
            .map(|n| val_str(n, "verification_method"))
            .filter(|s| !s.is_empty());
        let flow_names = v
            .get("flow_names")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        Ok(ValidateAccount {
            sid: val_str(&v, "sid"),
            next_method,
            flow_names,
            has_another: next
                .map(|n| {
                    n.get("has_another_verification_methods")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                })
                .unwrap_or(false),
            is_phone: v.get("is_phone").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// `ecosystem.getVerificationMethods` — available confirmation methods and hints.
    pub async fn get_verification_methods(
        &self,
        anon_token: &str,
        sid: &str,
    ) -> Result<Vec<VerificationMethod>, VkError> {
        let url = format!(
            "{API_BASE}ecosystem.getVerificationMethods?v={API_VERSION}&client_id={CLIENT_ID}"
        );
        let form = vec![
            ("sid".to_string(), sid.to_string()),
            ("device_id".to_string(), self.device_id.clone()),
            ("anonymous_token".to_string(), anon_token.to_string()),
        ];
        let value = self.post_json(&url, &form, USER_AGENT, &[]).await?;
        let v = unwrap_vk_response(value)?;
        let list = v
            .get("methods")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(list
            .into_iter()
            .filter_map(|m| {
                let name = val_str(&m, "name");
                (!name.is_empty()).then(|| VerificationMethod {
                    name,
                    priority: val_i64(&m, "priority").unwrap_or(0),
                    info: val_str(&m, "info"),
                    can_fallback: m
                        .get("can_fallback")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                })
            })
            .collect())
    }

    /// `ecosystem.sendOtpSms` / `sendOtpPush` / `sendOtpCallReset`.
    pub async fn send_otp(
        &self,
        anon_token: &str,
        sid: &str,
        method: &str,
    ) -> Result<OtpSent, VkError> {
        let api_method = match method {
            "sms" => "ecosystem.sendOtpSms",
            "push" => "ecosystem.sendOtpPush",
            "callreset" => "ecosystem.sendOtpCallReset",
            other => {
                return Err(VkError::Unsupported(format!(
                    "Способ подтверждения «{other}» пока недоступен. Используйте QR-код или другой способ"
                )));
            }
        };
        let params = vec![
            ("sid".into(), sid.into()),
            ("api_id".into(), CLIENT_ID.into()),
        ];
        let v = self.api_call_raw(api_method, anon_token, params).await?;
        Ok(OtpSent {
            sid: val_str(&v, "sid"),
            info: val_str(&v, "info"),
            code_length: val_i64(&v, "code_length").unwrap_or(6).clamp(4, 8) as u32,
        })
    }

    /// `ecosystem.checkOtp`.
    pub async fn check_otp(
        &self,
        anon_token: &str,
        sid: &str,
        verification_method: &str,
        code: &str,
    ) -> Result<OtpChecked, VkError> {
        let params = vec![
            ("sid".into(), sid.into()),
            ("api_id".into(), CLIENT_ID.into()),
            ("verification_method".into(), verification_method.into()),
            ("code".into(), code.trim().into()),
        ];
        let v = self
            .api_call_raw("ecosystem.checkOtp", anon_token, params)
            .await?;
        Ok(OtpChecked {
            sid: val_str(&v, "sid"),
            profile_exist: v
                .get("profile_exist")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_skip_password: v
                .get("can_skip_password")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }

    /// Builds the form for `/oauth/token` (mirrors `VkAndroidAuthorizationBase.BuildParameters`).
    pub fn token_form(
        &self,
        anon_token: &str,
        grant_type: &str,
        sid: &str,
        username: &str,
        password: Option<&str>,
        code: Option<&str>,
    ) -> Vec<(String, String)> {
        let mut form = vec![
            ("grant_type".into(), grant_type.into()),
            ("libverify_support".into(), "false".into()),
            ("sid".into(), sid.into()),
            ("scope".into(), "all".into()),
            ("supported_ways".into(), "push,email".into()),
            ("device_id".into(), self.device_id.clone()),
            ("device_os".into(), "android".into()),
            ("client_id".into(), CLIENT_ID.into()),
            ("api_id".into(), CLIENT_ID.into()),
            ("client_secret".into(), CLIENT_SECRET.into()),
            ("https".into(), "true".into()),
            ("lang".into(), "ru".into()),
            ("v".into(), API_VERSION.into()),
            ("anonymous_token".into(), anon_token.into()),
            ("username".into(), username.trim().into()),
        ];
        match grant_type {
            "password" | "phone_confirmation_sid" => {
                form.push(("flow_type".into(), "tg_flow".into()));
                if let Some(p) = password {
                    form.push(("password".into(), p.into()));
                }
                form.push(("2fa_supported".into(), "true".into()));
                form.push(("vk_connect_auth".into(), "true".into()));
            }
            "without_password" => {
                form.push(("flow_type".into(), "auth_without_password".into()));
                form.push(("2fa_supported".into(), "true".into()));
                form.push(("vk_connect_auth".into(), "true".into()));
            }
            _ => {}
        }
        if let Some(c) = code.filter(|c| !c.is_empty()) {
            form.push(("code".into(), c.into()));
        }
        form
    }

    /// Calls `/oauth/token`. A `need_validation` reply is returned as `TokenOutcome::NeedValidation`.
    pub async fn request_token(&self, form: &[(String, String)]) -> Result<TokenOutcome, VkError> {
        let v = self
            .post_json(TOKEN_ENDPOINT, form, USER_AGENT, &[])
            .await?;
        if let Some(err) = v.get("error") {
            if err.as_str() == Some("need_validation") {
                return Ok(TokenOutcome::NeedValidation {
                    validation_type: val_str(&v, "validation_type"),
                    validation_sid: val_str(&v, "validation_sid"),
                    phone_mask: val_str(&v, "phone_mask"),
                    code_length: val_i64(&v, "code_length").map(|x| x.clamp(4, 8) as u32),
                });
            }
            // Standard API-style error object
            if err.is_object() {
                return Err(super::client::api_error_from_value(err));
            }
            let code = err.as_str().unwrap_or("error");
            let desc = v
                .get("error_description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let text = match code {
                "invalid_grant" | "invalid_request" => {
                    if desc.to_lowercase().contains("password")
                        || desc.to_lowercase().contains("username")
                    {
                        "Неверный логин или пароль".to_string()
                    } else if desc.is_empty() {
                        "Не удалось выполнить вход. Проверьте данные и попробуйте снова".to_string()
                    } else {
                        format!("Не удалось выполнить вход: {desc}")
                    }
                }
                "invalid_client" => "VK отклонил параметры приложения".to_string(),
                _ => {
                    if desc.is_empty() {
                        format!("Не удалось выполнить вход ({code})")
                    } else {
                        format!("Не удалось выполнить вход: {desc}")
                    }
                }
            };
            return Err(VkError::AuthRequired(text));
        }
        let token = val_str(&v, "access_token");
        if token.is_empty() {
            return Err(VkError::AuthRequired(
                "VK не выдал токен доступа. Попробуйте войти снова".into(),
            ));
        }
        Ok(TokenOutcome::Token(TokenBundle {
            access_token: token,
            expires_in: val_i64(&v, "expires_in").unwrap_or(0),
            user_id: val_i64(&v, "user_id"),
            refresh_token: v
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(str::to_string),
        }))
    }

    /// Fetches the user profile with an access token (`users.get`).
    pub async fn fetch_profile(
        &self,
        token: &str,
        user_id: Option<i64>,
    ) -> Result<VkProfile, VkError> {
        let client = VkClient::new(token, self.device_id.clone());
        self.profile_with(&client, user_id).await
    }
    pub async fn profile_with(
        &self,
        client: &VkClient,
        user_id: Option<i64>,
    ) -> Result<VkProfile, VkError> {
        let mut params = vec![(
            "fields".to_string(),
            "photo_max,photo_400_orig,photo_200,screen_name,first_name,last_name".to_string(),
        )];
        if let Some(id) = user_id {
            params.push(("user_ids".to_string(), id.to_string()));
        }
        let v = client.call_s("users.get", &params).await?;
        let arr = v.as_array().cloned().unwrap_or_default();
        let profile_val = if let Some(found) = arr
            .iter()
            .find(|u| user_id.is_none_or(|id| val_i64(u, "id") == Some(id)))
        {
            found.clone()
        } else if let Some(first) = arr.first() {
            first.clone()
        } else {
            return Err(VkError::AuthRequired(
                "Не удалось получить профиль пользователя".into(),
            ));
        };
        let mut profile = VkProfile {
            id: val_i64(&profile_val, "id").unwrap_or(0),
            first_name: val_str(&profile_val, "first_name"),
            last_name: val_str(&profile_val, "last_name"),
            screen_name: val_str(&profile_val, "screen_name"),
            photo: pick_photo(&profile_val).unwrap_or_default(),
        };
        if profile.id == 0 {
            return Err(VkError::AuthRequired(
                "Не удалось получить профиль пользователя".into(),
            ));
        }
        if profile.photo.is_empty() {
            profile.photo = "https://vk.ru/images/camera_200.png".into();
        }
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn probe_anon_and_qr_flow() {
        let api = AuthApi::new("0123456789abcdef:0123456789abcdef0123456789abcdef");
        let anon = api.get_anon_token().await.expect("anonymous token");
        assert!(anon.len() > 20);
        let code = api.get_auth_code(&anon, true).await.expect("QR auth code");
        assert!(!code.auth_hash.is_empty());
        assert!(!code.auth_url.is_empty() || !code.qr_code_url.is_empty());
        println!(
            "QR ok: url_len={} hash_len={} auth_id_len={}",
            code.auth_url.len(),
            code.auth_hash.len(),
            code.auth_id.len()
        );
        let poll = api.check_auth_code(&anon, &code.auth_hash).await;
        assert!(matches!(poll, Ok(QrPoll::Waiting) | Ok(QrPoll::Scanned)));
    }
}

/// A single, user-operated VK verification. No challenge state is persisted.
pub struct Challenge {
    pub url: String,
    pub web: bool,
    pub answer: tokio::sync::oneshot::Sender<String>,
}

pub fn verification_url(raw: &str) -> bool {
    url::Url::parse(raw).is_ok_and(|u| {
        u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.host_str().is_some_and(|host| {
                [
                    "vk.ru",
                    "vk.com",
                    "vk.me",
                    "vkid.ru",
                    "vkuserphoto.ru",
                    "userapi.com",
                ]
                .iter()
                .any(|base| host == *base || host.ends_with(&format!(".{base}")))
            })
    })
}
struct Captcha {
    sid: String,
    url: String,
    web: bool,
    stlid: String,
}
impl Captcha {
    fn parse(value: &Value) -> Result<Option<Self>, VkError> {
        let Some(err) = value.get("error") else {
            return Ok(None);
        };
        let body = if err.is_object() { err } else { value };
        if val_i64(body, "error_code") != Some(14)
            && !matches!(err.as_str(), Some("need_captcha" | "captcha_needed"))
            && !val_str(body, "error_msg").eq_ignore_ascii_case("captcha needed")
        {
            return Ok(None);
        }
        let field = |key: &str| {
            let result = val_str(body, key);
            if result.is_empty() {
                val_str(value, key)
            } else {
                result
            }
        };
        let redirect = field("redirect_uri");
        let web = !redirect.is_empty();
        let url = if web { redirect } else { field("captcha_img") };
        let sid = field("captcha_sid");
        if !verification_url(&url) || (!web && sid.is_empty()) {
            return Err(VkError::AuthRequired(
                "VK запросил проверку без доступной страницы. Попробуйте вход по QR-коду".into(),
            ));
        }
        let mut stlid = field("remixstlid");
        if stlid.len() > 256
            || !stlid
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            stlid.clear();
        }
        Ok(Some(Self {
            url,
            sid,
            web,
            stlid,
        }))
    }
    fn append(&self, form: &mut Vec<(String, String)>, response: String) {
        form.retain(|(key, _)| {
            !matches!(
                key.as_str(),
                "captcha_sid" | "captcha_key" | "confirm" | "remixstlid" | "success_token"
            )
        });
        if !self.sid.is_empty() {
            form.push(("captcha_sid".into(), self.sid.clone()));
        }
        form.push(("confirm".into(), "1".into()));
        if self.web {
            form.push(("success_token".into(), response));
            if !self.stlid.is_empty() {
                form.push(("remixstlid".into(), self.stlid.clone()));
            }
        } else {
            form.push(("captcha_key".into(), response));
        }
    }
}
#[cfg(test)]
mod challenge_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn picture_and_web_verification_preserve_session() {
        let mut f = vec![("anonymous_token".into(), "test".into())];
        let image=Captcha::parse(&json!({"error":"need_captcha","captcha_sid":123,"captcha_img":"https://api.vk.ru/captcha.php"})).unwrap().unwrap();
        image.append(&mut f, "text".into());
        assert!(f.contains(&("captcha_key".into(), "text".into())));
        let web=Captcha::parse(&json!({"error":{"error_code":14,"captcha_sid":"a","redirect_uri":"https://id.vk.com/captcha","remixstlid":"sample"}})).unwrap().unwrap();
        web.append(&mut f, "done".into());
        assert!(f.contains(&("anonymous_token".into(), "test".into())));
        assert!(f.contains(&("success_token".into(), "done".into())));
        assert!(!f.iter().any(|(key, _)| key == "captcha_key"));
        assert!(
            Captcha::parse(&json!({"error":"need_validation"}))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn rejects_external_challenge_urls() {
        for url in [
            "http://vk.ru",
            "https://vk.ru.invalid",
            "https://evilvk.com",
            "https://id.vk.ru@evil.org",
            "javascript:alert(1)",
        ] {
            assert!(!verification_url(url));
        }
    }
}
