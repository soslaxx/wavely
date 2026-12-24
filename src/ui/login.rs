//! In-app Wavely login screen: VK ID QR flow and the Android app password/OTP flow.

use super::kit::*;
use crate::backend::Backend;
use crate::vk::{
    AuthApi, QrAuthCode, QrPoll, TokenBundle, TokenOutcome, ValidateAccount, VkError, VkProfile,
};
use eframe::egui::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct AuthCtx {
    auth: AuthApi,
    anon: Arc<Mutex<Option<String>>>,
}

async fn get_anon(ctx: &AuthCtx) -> Result<String, VkError> {
    if let Some(t) = ctx.anon.lock().ok().and_then(|g| g.clone()) {
        return Ok(t);
    }
    let t = ctx.auth.get_anon_token().await?;
    if let Ok(mut g) = ctx.anon.lock() {
        *g = Some(t.clone());
    }
    Ok(t)
}

fn clear_anon(ctx: &AuthCtx) {
    if let Ok(mut g) = ctx.anon.lock() {
        *g = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Choice,
    Qr,
    Phone,
    Password,
    OtpPre,
    Otp2fa,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TokenKind {
    Password,
    PhoneConfirmation,
    WithoutPassword,
}

impl TokenKind {
    fn grant(self) -> &'static str {
        match self {
            TokenKind::Password => "password",
            TokenKind::PhoneConfirmation => "phone_confirmation_sid",
            TokenKind::WithoutPassword => "without_password",
        }
    }
}

fn unwrap_two_factor(way: &str) -> &str {
    match way {
        "2fa_sms" => "sms",
        "2fa_push" => "push",
        "2fa_callreset" => "callreset",
        "2fa_email" => "email",
        other => other,
    }
}

fn supported_otp_method(method: &str) -> bool {
    matches!(
        method,
        "sms" | "push" | "callreset" | "email" | "codegen" | "reserve_code"
    )
}

#[derive(Debug)]
enum LoginEvent {
    QrCode {
        gen_id: u64,
        result: Result<QrAuthCode, String>,
    },
    QrPoll {
        gen_id: u64,
        result: Result<QrPoll, String>,
    },
    QrValidated {
        gen_id: u64,
        ok: bool,
        error: Option<String>,
    },
    QrDone {
        gen_id: u64,
        result: Result<(VkProfile, TokenBundle), String>,
    },
    Validated {
        result: Result<ValidateAccount, String>,
    },
    Methods {
        sid: String,
        result: Result<Vec<crate::vk::VerificationMethod>, String>,
    },
    OtpSent {
        method: String,
        result: Result<crate::vk::auth::OtpSent, String>,
    },
    OtpChecked {
        result: Result<crate::vk::auth::OtpChecked, String>,
    },
    Token {
        kind: TokenKind,
        result: Result<TokenOutcome, String>,
    },
    ProfileReady {
        result: Result<(VkProfile, TokenBundle), String>,
    },
}

mod verification;
pub struct LoginUi {
    challenges: Receiver<crate::vk::auth::Challenge>,
    verification: Option<verification::Dialog>,
    pub adding: bool,
    step: Step,
    error: Option<String>,
    status: String,
    busy: bool,
    login: String,
    password: String,
    code: String,
    phone_hint: String,
    sid: String,
    otp_method: String,
    otp_sid: String,
    token_kind: TokenKind,
    in_otp_2fa: bool,
    // QR
    qr: Option<QrAuthCode>,
    qr_scanned: bool,
    qr_code_sent: bool,
    qr_gen: u64,
    qr_active: Arc<AtomicU64>,
    poll_started_for: u64,
    // infra
    ctx: Arc<AuthCtx>,
    tx: Sender<LoginEvent>,
    rx: Receiver<LoginEvent>,
    focus: Option<&'static str>,
    success: Option<(VkProfile, TokenBundle)>,
    cancel: bool,
}

impl LoginUi {
    pub fn new(adding: bool, device_id: &str) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let (verify, challenges) = std::sync::mpsc::channel();
        Self {
            challenges,
            verification: None,
            adding,
            step: Step::Choice,
            error: None,
            status: String::new(),
            busy: false,
            login: String::new(),
            password: String::new(),
            code: String::new(),
            phone_hint: String::new(),
            sid: String::new(),
            otp_method: String::new(),
            otp_sid: String::new(),
            token_kind: TokenKind::Password,
            in_otp_2fa: false,
            qr: None,
            qr_scanned: false,
            qr_code_sent: false,
            qr_gen: 0,
            qr_active: Arc::new(AtomicU64::new(0)),
            poll_started_for: 0,
            ctx: Arc::new(AuthCtx {
                auth: AuthApi::new(device_id).interactive(verify),
                anon: Arc::new(Mutex::new(None)),
            }),
            tx,
            rx,
            focus: None,
            success: None,
            cancel: false,
        }
    }

    fn set_error(&mut self, msg: impl Into<String>) {
        self.error = Some(msg.into());
        self.busy = false;
    }

    pub fn set_initial_error(&mut self, msg: impl Into<String>) {
        self.error = Some(msg.into());
    }

    fn back_to_choice(&mut self) {
        self.qr_gen += 1;
        self.qr_active.store(self.qr_gen, Ordering::Release);
        self.step = Step::Choice;
        self.error = None;
        self.busy = false;
        self.status.clear();
        self.password.clear();
        self.code.clear();
        self.qr = None;
        self.qr_scanned = false;
        self.qr_code_sent = false;
        self.in_otp_2fa = false;
    }

    fn start_qr(&mut self, backend: &Backend, regen: bool) {
        self.qr_gen += 1;
        let gen_id = self.qr_gen;
        self.qr_active.store(gen_id, Ordering::Release);
        self.step = Step::Qr;
        self.error = None;
        self.busy = true;
        self.status = "Получаем QR-код…".into();
        self.qr = None;
        self.qr_scanned = false;
        self.qr_code_sent = false;
        self.code.clear();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        backend.spawn(async move {
            let result = async {
                let anon = match get_anon(&ctx).await {
                    Ok(t) => t,
                    Err(e) => {
                        return Err(e.user_message());
                    }
                };
                let res = match ctx.auth.get_auth_code(&anon, regen).await {
                    Ok(code) => Ok(code),
                    Err(_) if regen => match ctx.auth.get_auth_code(&anon, false).await {
                        Ok(code) => Ok(code),
                        Err(e) => Err(e.user_message()),
                    },
                    Err(e) => Err(e.user_message()),
                };
                if res.is_err() {
                    clear_anon(&ctx);
                }
                res
            }
            .await;
            let _ = tx.send(LoginEvent::QrCode { gen_id, result });
        });
    }

    fn start_qr_poll(&mut self, backend: &Backend, code: QrAuthCode, gen_id: u64) {
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let active = self.qr_active.clone();
        backend.spawn(async move {
            let anon = code.anon_token.clone();
            let auth_hash = code.auth_hash.clone();
            let auth_id = code.auth_id.clone();
            let mut first = true;
            loop {
                if active.load(Ordering::Acquire) != gen_id {
                    break;
                }
                if !first {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
                first = false;
                if active.load(Ordering::Acquire) != gen_id {
                    break;
                }
                match ctx.auth.check_auth_code(&anon, &auth_hash).await {
                    Ok(QrPoll::Confirmed {
                        super_app_token,
                        access_token,
                        expires_in,
                        user_id,
                    }) => {
                        let result = async {
                            let mut bundle = if let Some(tok) = access_token {
                                TokenBundle {
                                    access_token: tok,
                                    expires_in,
                                    user_id,
                                    ..Default::default()
                                }
                            } else if let Some(super_tok) = super_app_token {
                                ctx.auth
                                    .connect_code_auth(&super_tok, &auth_id)
                                    .await
                                    .map_err(|e| e.user_message())?
                            } else {
                                return Err("VK не подтвердил вход. Попробуйте ещё раз".to_string());
                            };
                            if bundle.user_id.is_none() {
                                bundle.user_id = user_id;
                            }
                            let profile = ctx
                                .auth
                                .fetch_profile(&bundle.access_token, user_id)
                                .await
                                .map_err(|e| e.user_message())?;
                            Ok((profile, bundle))
                        }
                        .await;
                        if active.load(Ordering::Acquire) == gen_id {
                            let _ = tx.send(LoginEvent::QrDone { gen_id, result });
                        }
                        break;
                    }
                    Ok(QrPoll::Expired) => {
                        if active.load(Ordering::Acquire) == gen_id {
                            let _ = tx.send(LoginEvent::QrPoll {
                                gen_id,
                                result: Ok(QrPoll::Expired),
                            });
                        }
                        break;
                    }
                    Ok(other) => {
                        if active.load(Ordering::Acquire) == gen_id {
                            let _ = tx.send(LoginEvent::QrPoll {
                                gen_id,
                                result: Ok(other),
                            });
                        }
                    }
                    Err(e) => {
                        if active.load(Ordering::Acquire) == gen_id {
                            let _ = tx.send(LoginEvent::QrPoll {
                                gen_id,
                                result: Err(e.user_message()),
                            });
                        }
                    }
                }
            }
        });
    }

    fn submit_phone(&mut self, backend: &Backend) {
        let login = self.login.trim().to_string();
        if login.is_empty() {
            self.set_error("Введите телефон или email");
            return;
        }
        self.error = None;
        self.busy = true;
        self.status = "Проверяем аккаунт…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                ctx.auth
                    .validate_account(&anon, &login)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            if result.is_err() {
                clear_anon(&ctx);
            }
            let _ = tx.send(LoginEvent::Validated { result });
        });
    }

    fn request_methods(&mut self, backend: &Backend, sid: String) {
        self.error = None;
        self.busy = true;
        self.status = "Ищем доступные способы подтверждения…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                ctx.auth
                    .get_verification_methods(&anon, &sid)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::Methods { sid, result });
        });
    }

    fn start_otp_step(&mut self, backend: &Backend, method: String) {
        let method = unwrap_two_factor(&method).to_string();
        self.step = Step::OtpPre;
        self.otp_method = method.clone();
        self.code.clear();
        self.error = None;
        self.phone_hint.clear();
        if matches!(method.as_str(), "sms" | "push" | "callreset") {
            self.request_otp(backend, method);
        } else {
            self.otp_sid = self.sid.clone();
            self.busy = false;
            self.status.clear();
            self.focus = Some("login_code");
        }
    }

    fn request_otp(&mut self, backend: &Backend, method: String) {
        self.error = None;
        self.busy = true;
        self.status = "Отправляем код подтверждения…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let sid = self.sid.clone();
        let m = method.clone();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                ctx.auth
                    .send_otp(&anon, &sid, &m)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::OtpSent { method, result });
        });
    }

    fn submit_password(&mut self, backend: &Backend) {
        if self.password.is_empty() {
            self.set_error("Введите пароль");
            return;
        }
        self.error = None;
        self.busy = true;
        self.status = "Входим в аккаунт…".into();
        let kind = if self.token_kind == TokenKind::PhoneConfirmation {
            TokenKind::PhoneConfirmation
        } else {
            TokenKind::Password
        };
        self.token_kind = kind;
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let login = self.login.trim().to_string();
        let password = self.password.clone();
        let sid = self.sid.clone();
        let code = if self.in_otp_2fa {
            Some(self.code.trim().to_string()).filter(|s| !s.is_empty())
        } else {
            None
        };
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                let form = ctx.auth.token_form(
                    &anon,
                    kind.grant(),
                    &sid,
                    &login,
                    Some(&password),
                    code.as_deref(),
                );
                ctx.auth
                    .request_token(&form)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::Token { kind, result });
        });
    }

    fn submit_otp_pre(&mut self, backend: &Backend) {
        let code = self.code.trim().to_string();
        if code.len() < 4 {
            self.set_error("Введите код из сообщения");
            return;
        }
        self.error = None;
        self.busy = true;
        self.status = "Проверяем код…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let sid = self.otp_sid.clone();
        let method = self.otp_method.clone();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                ctx.auth
                    .check_otp(&anon, &sid, &method, &code)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::OtpChecked { result });
        });
    }

    fn submit_otp_2fa(&mut self, backend: &Backend) {
        let code = self.code.trim().to_string();
        if code.len() < 4 {
            self.set_error("Введите код подтверждения");
            return;
        }
        self.error = None;
        self.busy = true;
        self.status = "Проверяем код…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let login = self.login.trim().to_string();
        let password = self.password.clone();
        let sid = self.sid.clone();
        let kind = self.token_kind;
        let grant = kind.grant();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                let pass = match kind {
                    TokenKind::Password | TokenKind::PhoneConfirmation => Some(password.as_str()),
                    TokenKind::WithoutPassword => None,
                };
                let form = ctx
                    .auth
                    .token_form(&anon, grant, &sid, &login, pass, Some(&code));
                ctx.auth
                    .request_token(&form)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::Token { kind, result });
        });
    }

    fn submit_without_password(&mut self, backend: &Backend) {
        self.error = None;
        self.busy = true;
        self.status = "Входим в аккаунт…".into();
        self.token_kind = TokenKind::WithoutPassword;
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        let login = self.login.trim().to_string();
        let sid = self.sid.clone();
        backend.spawn(async move {
            let result = async {
                let anon = get_anon(&ctx).await.map_err(|e| e.user_message())?;
                let form = ctx
                    .auth
                    .token_form(&anon, "without_password", &sid, &login, None, None);
                ctx.auth
                    .request_token(&form)
                    .await
                    .map_err(|e| e.user_message())
            }
            .await;
            let _ = tx.send(LoginEvent::Token {
                kind: TokenKind::WithoutPassword,
                result,
            });
        });
    }

    fn fetch_profile_for(&mut self, backend: &Backend, bundle: TokenBundle) {
        self.busy = true;
        self.status = "Получаем профиль…".into();
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        backend.spawn(async move {
            let result = async {
                let profile = ctx
                    .auth
                    .fetch_profile(&bundle.access_token, bundle.user_id)
                    .await
                    .map_err(|e| e.user_message())?;
                Ok((profile, bundle))
            }
            .await;
            let _ = tx.send(LoginEvent::ProfileReady { result });
        });
    }

    fn submit_qr_code(&mut self, backend: &Backend) {
        let Some(qr) = self.qr.clone() else { return };
        let code = self.code.trim().to_string();
        if code.len() < 4 {
            self.error = Some("Введите код, показанный на телефоне".into());
            return;
        }
        self.error = None;
        self.qr_code_sent = true;
        let gen_id = self.qr_gen;
        let ctx = self.ctx.clone();
        let tx = self.tx.clone();
        backend.spawn(async move {
            match ctx
                .auth
                .validate_auth_code(&qr.anon_token, &qr.auth_hash, &code)
                .await
            {
                Ok(true) => {
                    let _ = tx.send(LoginEvent::QrValidated {
                        gen_id,
                        ok: true,
                        error: None,
                    });
                }
                Ok(false) => {
                    let _ = tx.send(LoginEvent::QrValidated {
                        gen_id,
                        ok: false,
                        error: Some("Неверный код. Введите код с телефона ещё раз".into()),
                    });
                }
                Err(e) => {
                    let _ = tx.send(LoginEvent::QrValidated {
                        gen_id,
                        ok: false,
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    fn handle_events(&mut self, backend: &Backend) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                LoginEvent::QrCode { gen_id, result } => {
                    if gen_id != self.qr_gen {
                        continue;
                    }
                    self.busy = false;
                    match result {
                        Ok(code) => {
                            self.qr = Some(code.clone());
                            self.error = None;
                            self.status = "Ожидаем подтверждение входа…".into();
                            self.poll_started_for = gen_id;
                            self.start_qr_poll(backend, code, gen_id);
                        }
                        Err(e) => {
                            self.qr = None;
                            self.set_error(e);
                        }
                    }
                }
                LoginEvent::QrPoll { gen_id, result } => {
                    if gen_id != self.qr_gen || self.step != Step::Qr {
                        continue;
                    }
                    match result {
                        Ok(QrPoll::Waiting) => {
                            self.status = "Ожидаем подтверждение входа…".into();
                        }
                        Ok(QrPoll::Scanned) => {
                            self.qr_scanned = true;
                            self.status =
                                "QR-код отсканирован. Подтвердите вход на телефоне".into();
                        }
                        Ok(QrPoll::Expired) => {
                            self.start_qr(backend, true);
                            self.status = "QR-код обновлён".into();
                        }
                        Ok(QrPoll::WrongCode) => {
                            self.error =
                                Some("Неверный код. Введите код с телефона ещё раз".into());
                        }
                        Ok(QrPoll::Confirmed { .. }) => {}
                        Err(e) => {
                            self.status = format!("{e}. Пробуем снова…");
                        }
                    }
                }
                LoginEvent::QrValidated { gen_id, ok, error } => {
                    if gen_id != self.qr_gen {
                        continue;
                    }
                    if ok {
                        self.qr_code_sent = true;
                        self.code.clear();
                        self.error = None;
                        self.status = "Код принят. Завершаем вход…".into();
                    } else {
                        self.qr_code_sent = false;
                        self.error = error;
                    }
                }
                LoginEvent::QrDone { gen_id, result } => {
                    if gen_id != self.qr_gen {
                        continue;
                    }
                    self.busy = false;
                    match result {
                        Ok((profile, bundle)) => {
                            self.success = Some((profile, bundle));
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                LoginEvent::Validated { result } => {
                    self.busy = false;
                    match result {
                        Ok(v) => {
                            self.sid = v.sid.clone();
                            self.error = None;
                            let method = v
                                .next_method
                                .as_deref()
                                .map(unwrap_two_factor)
                                .unwrap_or("");
                            match method {
                                "" | "password" => {
                                    self.step = Step::Password;
                                    self.token_kind = TokenKind::Password;
                                    self.focus = Some("login_password");
                                    self.password.clear();
                                    self.code.clear();
                                    self.in_otp_2fa = false;
                                }
                                m if supported_otp_method(m) => {
                                    self.start_otp_step(backend, m.to_string());
                                }
                                _ => {
                                    self.request_methods(backend, v.sid.clone());
                                }
                            }
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                LoginEvent::Methods { sid, result } => {
                    self.busy = false;
                    match result {
                        Ok(mut methods) => {
                            methods.sort_by_key(|m| m.priority);
                            let chosen = methods
                                .iter()
                                .find(|m| supported_otp_method(unwrap_two_factor(&m.name)))
                                .map(|m| m.name.clone());
                            if let Some(method) = chosen {
                                self.sid = sid;
                                self.start_otp_step(backend, method);
                            } else if methods.iter().any(|m| m.name == "passkey") {
                                self.step = Step::Phone;
                                self.set_error(
                                    "Для этого аккаунта доступен только вход по ключу доступа. Используйте QR-код или включите другой способ подтверждения",
                                );
                            } else {
                                self.step = Step::Phone;
                                self.set_error(
                                    "Для этого аккаунта не найден подходящий способ подтверждения. Используйте вход по QR-коду",
                                );
                            }
                        }
                        Err(e) => {
                            self.step = Step::Phone;
                            self.set_error(e);
                        }
                    }
                }
                LoginEvent::OtpSent { method, result } => {
                    self.busy = false;
                    match result {
                        Ok(sent) => {
                            self.otp_sid = if sent.sid.is_empty() {
                                self.sid.clone()
                            } else {
                                sent.sid
                            };
                            self.otp_method = method;
                            self.phone_hint = sent.info;
                            self.code.clear();
                            self.error = None;
                            self.step = Step::OtpPre;
                            self.focus = Some("login_code");
                        }
                        Err(e) => {
                            self.error = Some(e);
                        }
                    }
                }
                LoginEvent::OtpChecked { result } => {
                    self.busy = false;
                    match result {
                        Ok(chk) => {
                            self.error = None;
                            self.code.clear();
                            self.sid = if chk.sid.is_empty() {
                                self.otp_sid.clone()
                            } else {
                                chk.sid.clone()
                            };
                            if !chk.profile_exist {
                                self.set_error("Не удалось подтвердить вход. Попробуйте ещё раз");
                            } else if chk.can_skip_password {
                                self.submit_without_password(backend);
                            } else {
                                self.step = Step::Password;
                                self.in_otp_2fa = false;
                                self.password.clear();
                                self.token_kind = TokenKind::PhoneConfirmation;
                                self.focus = Some("login_password");
                            }
                        }
                        Err(e) => {
                            self.set_error(e);
                            self.focus = Some("login_code");
                        }
                    }
                }
                LoginEvent::Token { kind, result } => match result {
                    Ok(TokenOutcome::Token(bundle)) => {
                        self.token_kind = kind;
                        self.fetch_profile_for(backend, bundle);
                    }
                    Ok(TokenOutcome::NeedValidation {
                        validation_type,
                        phone_mask,
                        ..
                    }) => {
                        self.busy = false;
                        let was_2fa = self.step == Step::Otp2fa;
                        self.step = Step::Otp2fa;
                        self.token_kind = kind;
                        self.in_otp_2fa = true;
                        if !phone_mask.is_empty() {
                            self.phone_hint = phone_mask;
                        }
                        let way = unwrap_two_factor(&validation_type);
                        if way == "email" {
                            self.otp_method = "email".into();
                        } else if self.otp_method.is_empty() {
                            self.otp_method = way.to_string();
                        }
                        self.code.clear();
                        self.error = Some(if was_2fa {
                            "Неверный код подтверждения. Попробуйте ещё раз".into()
                        } else {
                            "Подтвердите вход: введите код из сообщения".into()
                        });
                        self.focus = Some("login_code");
                    }
                    Err(e) => {
                        if self.step == Step::Otp2fa && self.in_otp_2fa {
                            self.busy = false;
                            self.error = Some(e);
                            self.code.clear();
                        } else {
                            self.set_error(e);
                        }
                    }
                },
                LoginEvent::ProfileReady { result } => {
                    self.busy = false;
                    match result {
                        Ok((profile, bundle)) => {
                            self.success = Some((profile, bundle));
                        }
                        Err(e) => self.set_error(e),
                    }
                }
            }
        }
    }

    pub fn take_success(&mut self) -> Option<(VkProfile, TokenBundle)> {
        self.success.take()
    }

    pub fn take_cancel(&mut self) -> bool {
        let c = self.cancel;
        self.cancel = false;
        c
    }

    pub fn poll(&mut self, backend: &Backend) {
        self.handle_events(backend);
        if self.verification.is_none()
            && let Ok(challenge) = self.challenges.try_recv()
            && self.busy
            && !challenge.answer.is_closed()
        {
            self.verification = Some(verification::Dialog::new(challenge));
        }
    }

    // ------------------------------------------------------------------
    // Rendering
    // ------------------------------------------------------------------

    fn background(&self, ui: &Ui, r: Rect, now: f64, shader: crate::effects::Shader) -> Rect {
        fill(ui, r, 0., BASE);
        let choice = matches!(self.step, Step::Choice);
        let qr = matches!(self.step, Step::Qr);
        let size = vec2(
            464_f32.min(r.width() - 32.),
            if choice {
                if self.error.is_some() { 482. } else { 454. }
            } else if qr {
                654.
            } else {
                if self.busy || self.error.is_some() {
                    510.
                } else {
                    482.
                }
            },
        );
        let panel = Rect::from_center_size(r.center(), size);
        fill(ui, panel, 20., CARD);
        let banner = panel.with_max_y(
            panel.top()
                + if choice {
                    144.
                } else if qr {
                    78.
                } else {
                    116.
                },
        );
        shader.draw(
            ui,
            banner,
            [(now * 0.22) as f32, 0., 0., 20.],
            crate::images::DEFAULT,
            [1., 1., 0.07, 0.],
        );
        gradient(ui, banner, black(20), CARD);
        line(ui, panel, 20., glass(20));
        let y = banner.center().y;
        mid(
            ui,
            panel.center().x,
            y,
            "Wavely",
            if choice { 42. } else { 30. },
            true,
            WHITE,
        );
        panel
    }

    fn form_message(ui: &Ui, field: Rect, message: &str, color: Color32) -> f32 {
        if message.is_empty() {
            return 0.;
        }
        let mut job =
            text::LayoutJob::simple(message.to_owned(), font(13., false), color, field.width());
        job.halign = Align::Center;
        job.wrap.max_rows = 3;
        let g = ui.painter().layout_job(job);
        let height = g.size().y;
        ui.painter()
            .galley(pos2(field.center().x, field.bottom() + 9.), g, color);
        (height + 19. - 37.).max(0.)
    }
    fn button(&self, ui: &mut Ui, r: Rect, text: &str, primary: bool, enabled: bool) -> bool {
        let a = ui.interact(r, ui.id().with(("login_btn", text)), Sense::click());
        let hovered = a.hovered() && enabled;
        let base = if primary {
            accent(ui)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        };
        let bg = if !enabled {
            base.gamma_multiply(0.4)
        } else if hovered {
            base.lerp_to_gamma(Color32::WHITE, 0.12)
        } else {
            base
        };
        ui.painter().rect_filled(r, 12., bg);
        if !primary {
            ui.painter().rect_stroke(
                r,
                12.,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
                StrokeKind::Inside,
            );
        }
        let color = if primary {
            Color32::from_rgb(6, 10, 18)
        } else {
            WHITE
        };
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            font(16., true),
            color,
        );
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        a.clicked() && enabled
    }

    fn link(&self, ui: &mut Ui, r: Rect, text: &str) -> bool {
        let a = ui.interact(r, ui.id().with(("login_link", text)), Sense::click());
        let hovered = a.hovered();
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            font(14., false),
            if hovered { WHITE } else { MUTED },
        );
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        a.clicked()
    }

    fn input_field(
        ui: &mut Ui,
        r: Rect,
        id: &'static str,
        value: &mut String,
        hint: &str,
        password: bool,
        focus: &mut Option<&'static str>,
    ) -> bool {
        let focused = ui.memory(|m| m.has_focus(Id::new(id)));
        ui.painter()
            .rect_filled(r, 10., Color32::from_rgba_unmultiplied(255, 255, 255, 14));
        ui.painter().rect_stroke(
            r,
            10.,
            Stroke::new(
                1.0_f32,
                if focused {
                    accent(ui)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 36)
                },
            ),
            StrokeKind::Inside,
        );
        let mut edit = TextEdit::singleline(value)
            .id(Id::new(id))
            .hint_text(RichText::new(hint).color(Color32::from_rgb(120, 126, 138)))
            .font(font(16., false))
            .text_color(WHITE)
            .frame(false)
            .vertical_align(Align::Center)
            .margin(Margin::symmetric(16, 10))
            .desired_width(r.width() - 24.);
        if password {
            edit = edit.password(true);
        }
        let resp = ui.put(r.shrink2(vec2(6., 0.)), edit);
        if *focus == Some(id) {
            resp.request_focus();
            *focus = None;
        }
        ui.input(|i| i.key_pressed(Key::Enter)) && (focused || resp.has_focus())
    }

    fn draw_qr(&self, ui: &Ui, card: Rect, data: &str) {
        let p = ui.painter();
        p.rect_filled(card, 18., Color32::from_rgb(250, 251, 255));
        let Ok(code) = qrcode::QrCode::new(data.as_bytes()) else {
            p.text(
                card.center(),
                Align2::CENTER_CENTER,
                "Не удалось построить QR-код",
                font(14., false),
                Color32::from_rgb(20, 24, 34),
            );
            return;
        };
        let colors = code.to_colors();
        let width = code.width();
        let quiet = 3usize;
        let total = width + quiet * 2;
        let inner = card.shrink(14.);
        let module = (inner.width().min(inner.height()) / total as f32)
            .floor()
            .max(1.0);
        let used = module * total as f32;
        let origin = inner.center() - Vec2::splat(used / 2.0);
        let dark = Color32::from_rgb(12, 16, 26);
        for (idx, c) in colors.iter().enumerate() {
            if *c == qrcode::types::Color::Dark {
                let x = idx % width;
                let y = idx / width;
                let pos = origin + vec2((x + quiet) as f32 * module, (y + quiet) as f32 * module);
                p.rect_filled(
                    Rect::from_min_size(pos, Vec2::splat(module + 0.2)),
                    0.,
                    dark,
                );
            }
        }
    }

    /// Draws the login screen. Returns true when the user requested to close it.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        backend: &Backend,
        now: f64,
        allow_cancel: bool,
        shader: crate::effects::Shader,
        frame: &eframe::Frame,
    ) -> bool {
        let r = ui.max_rect();
        let window = r;
        super::shell::window_drag(
            ui,
            r.with_max_y(r.top() + 36.).with_max_x(r.right() - 100.),
            true,
        );
        if btn(
            ui,
            r.right() - 65.,
            r.top() + 19.,
            "minus",
            "Свернуть",
            MUTED,
            16.,
        ) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true))
        }
        if btn(
            ui,
            r.right() - 23.,
            r.top() + 19.,
            "x",
            "Закрыть",
            MUTED,
            17.,
        ) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close)
        }
        if let Some(mut dialog) = self.verification.take() {
            match dialog.ui(ui, frame) {
                verification::Outcome::Wait => self.verification = Some(dialog),
                verification::Outcome::Done(value) => {
                    let _ = dialog.challenge.answer.send(value);
                }
                verification::Outcome::Cancel => {}
                verification::Outcome::Unavailable => {
                    let _ = dialog.challenge.answer.send(String::new());
                }
            }
            return false;
        }
        let mut scroller = child(
            ui,
            r.with_min_y(r.top() + 37.).with_max_y(r.bottom() - 12.),
            "auth-scroll",
        );
        ScrollArea::vertical().id_salt(std::mem::discriminant(&self.step)).auto_shrink([false,false]).show(&mut scroller,|ui|{
        let height=if matches!(self.step,Step::Qr){690.}else{522.};
        let r=block(ui,(window.height()-49.).max(height));
        let r=self.background(ui,r,now,shader);
        let cx=r.center().x;
        let title_y=r.top()+if matches!(self.step,Step::Qr){0.}else{64.};
        if matches!(self.step,Step::Choice){
            mid(ui,cx,r.top()+182.,if self.adding{"Добавить аккаунт"}else{"Вход в Wavely"},23.,true,WHITE);
            mid(ui,cx,r.top()+214.,"Ваш аккаунт VK — ключ к музыкальной вселенной",14.,false,MUTED);
        }
        let mut cancel = false;
        if allow_cancel && btn(ui,r.right()-26.,r.top()+26.,"x","Закрыть",WHITE,18.){cancel=true}
        let error = self.error.clone();
        let status = self.status.clone();
        match self.step {
            Step::Choice => {
                let w = 372.0_f32.min(r.width() - 48.);
                let top = r.top()+246.;
                let mut y = top;
                if let Some(e) = &error {
                    let g=ui.painter().layout(e.clone(),font(13.,false),RED,w);
                    let h=g.size().y;
                    ui.painter().galley(pos2(cx-g.size().x/2.,y-8.),g,RED);
                    y+=(h-16.).max(0.);
                    y += 28.;
                }
                let b1 = Rect::from_center_size(pos2(cx, y + 30.), vec2(w, 54.));
                if self.button(ui, b1, "Войти по номеру телефона", true, true) {
                    self.step = Step::Phone;
                    self.error = None;
                    self.status.clear();
                    self.busy = false;
                    self.focus = Some("login_phone");
                    self.password.clear();
                    self.code.clear();
                    self.in_otp_2fa = false;
                }
                let b2 = Rect::from_center_size(pos2(cx, y + 98.), vec2(w, 54.));
                if self.button(ui, b2, "Войти по QR-коду", false, true) {
                    self.start_qr(backend, true);
                }
                ui.painter().text(
                    pos2(cx, y + 156.),
                    Align2::CENTER_CENTER,
                    "Wavely — независимый клиент VK Музыки",
                    font(12.5, false),
                    DIM,
                );
            }
            Step::Qr => {
                let w = 372.0_f32.min(r.width() - 48.);
                let top = title_y + 90.;
                let card_side = if self.qr_scanned{216.}else{268.};
                let card = Rect::from_center_size(
                    pos2(cx, top + card_side / 2. + 14.),
                    Vec2::splat(card_side),
                );
                if let Some(qr) = self.qr.clone() {
                    let data = if !qr.auth_url.is_empty() {
                        qr.auth_url.as_str()
                    } else {
                        qr.qr_code_url.as_str()
                    };
                    self.draw_qr(ui, card, data);
                } else {
                    ui.painter().rect_filled(
                        card,
                        18.,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                    );
                    orbit_loader(ui, card.center(), 34.);
                }
                let mut y = card.bottom() + 30.;
                if let Some(e) = &error {
                    let g=ui.painter().layout(e.clone(),font(13.,false),RED,w);
                    let h=g.size().y;
                    ui.painter().galley(pos2(cx-g.size().x/2.,y-8.),g,RED);
                    y+=(h-16.).max(0.);
                    y += 28.;
                }
                if !status.is_empty() {
                    ui.painter().text(
                        pos2(cx, y),
                        Align2::CENTER_CENTER,
                        &status,
                        font(14.5, false),
                        if self.qr_scanned { WHITE } else { MUTED },
                    );
                    y += 28.;
                }
                ui.painter().text(
                    pos2(cx, y),
                    Align2::CENTER_CENTER,
                    "Наведите камеру VK на QR-код\nили откройте ссылку на телефоне с VK",
                    font(12.5, false),
                    DIM,
                );
                y += 42.;
                if self.qr_scanned && self.qr.is_some() {
                    let field = Rect::from_center_size(pos2(cx, y + 4.), vec2(w.min(300.), 46.));
                    let entered = Self::input_field(
                        ui,
                        field,
                        "qr_code",
                        &mut self.code,
                        "Код с телефона",
                        false,
                        &mut self.focus,
                    );
                    let btn = Rect::from_center_size(pos2(cx, y + 64.), vec2(w.min(300.), 46.));
                    if (entered || self.button(ui, btn, "Подтвердить код", true, !self.busy))
                        && !self.busy
                    {
                        self.submit_qr_code(backend);
                    }
                    y += 104.;
                }
                let b = Rect::from_center_size(pos2(cx, y + 24.), vec2(w.min(310.), 44.));
                if self.button(ui, b, "Обновить QR-код", false, true) {
                    self.start_qr(backend, true);
                }
                let back = Rect::from_center_size(pos2(cx, y + 76.), vec2(w.min(310.), 36.));
                if self.link(ui, back, "Выбрать другой способ входа") {
                    self.back_to_choice();
                }
            }
            Step::Phone => {
                let w = 372.0_f32.min(r.width() - 48.);
                let top = title_y+114.;
                ui.painter().text(
                    pos2(cx, top - 16.),
                    Align2::CENTER_CENTER,
                    "Вход через VK",
                    font(22., true),
                    WHITE,
                );
                let field = Rect::from_center_size(pos2(cx, top + 34.), vec2(w, 48.));
                let entered = Self::input_field(
                    ui,
                    field,
                    "login_phone",
                    &mut self.login,
                    "Телефон или email",
                    false,
                    &mut self.focus,
                );
                let message=if self.busy {status.as_str()}else{error.as_deref().unwrap_or("")};
                let gap=Self::form_message(ui,field,message,if self.busy{MUTED}else{RED});
                let top=top+gap;
                let btn = Rect::from_center_size(pos2(cx, top + 122.), vec2(w, 50.));
                if (entered || self.button(ui, btn, "Продолжить", true, !self.busy)) && !self.busy
                {
                    self.submit_phone(backend);
                }
                ui.painter().text(
                    pos2(cx, top + 166.), Align2::CENTER_CENTER,
                    "Код подтверждения прилетит в SMS, push или на почту",
                    font(12., false), MUTED,
                );
                let back = Rect::from_center_size(pos2(cx, top + 197.), vec2(w, 34.));
                if self.link(ui, back, "Войти по QR-коду") {
                    self.start_qr(backend, true);
                }
                let back2 = Rect::from_center_size(pos2(cx, top + 235.), vec2(w, 34.));
                if self.link(ui, back2, "Назад к способам входа") {
                    self.back_to_choice();
                }
            }
            Step::Password => {
                let w = 372.0_f32.min(r.width() - 48.);
                let top = title_y+113.;
                ui.painter().text(
                    pos2(cx, top - 20.),
                    Align2::CENTER_CENTER,
                    "Вход через VK",
                    font(22., true),
                    WHITE,
                );
                ui.painter().text(
                    pos2(cx, top + 8.),
                    Align2::CENTER_CENTER,
                    &format!("Аккаунт {}", self.login.trim()),
                    font(14., false),
                    MUTED,
                );
                let field = Rect::from_center_size(pos2(cx, top + 54.), vec2(w, 48.));
                let entered = Self::input_field(
                    ui,
                    field,
                    "login_password",
                    &mut self.password,
                    "Пароль",
                    true,
                    &mut self.focus,
                );
                let message=if self.busy {status.as_str()}else{error.as_deref().unwrap_or("")};
                let gap=Self::form_message(ui,field,message,if self.busy{MUTED}else{RED});
                let top=top+gap;
                let btn = Rect::from_center_size(pos2(cx, top + 140.), vec2(w, 50.));
                if (entered || self.button(ui, btn, "Войти", true, !self.busy)) && !self.busy {
                    self.submit_password(backend);
                }
                let back = Rect::from_center_size(pos2(cx, top + 202.), vec2(w, 34.));
                if self.link(ui, back, "Выбрать другой способ входа") {
                    self.back_to_choice();
                }
            }
            Step::OtpPre | Step::Otp2fa => {
                let w = 372.0_f32.min(r.width() - 48.);
                let top = title_y+113.;
                let is_pre = self.step == Step::OtpPre;
                ui.painter().text(
                    pos2(cx, top - 20.),
                    Align2::CENTER_CENTER,
                    "Подтверждение входа",
                    font(22., true),
                    WHITE,
                );
                let hint = if !self.phone_hint.is_empty() {
                    format!("Код отправлен: {}", self.phone_hint)
                } else if !self.login.trim().is_empty() {
                    format!("Код отправлен для {}", self.login.trim())
                } else {
                    "Введите код подтверждения из сообщения VK".into()
                };
                ui.painter().text(
                    pos2(cx, top + 8.),
                    Align2::CENTER_CENTER,
                    hint,
                    font(14., false),
                    MUTED,
                );
                let field = Rect::from_center_size(pos2(cx, top + 54.), vec2(w, 48.));
                let entered = Self::input_field(
                    ui,
                    field,
                    "login_code",
                    &mut self.code,
                    "Код из сообщения",
                    false,
                    &mut self.focus,
                );
                let message=if self.busy {status.as_str()}else{error.as_deref().unwrap_or("")};
                let gap=Self::form_message(ui,field,message,if self.busy{MUTED}else{RED});
                let top=top+gap;
                let btn = Rect::from_center_size(pos2(cx, top + 140.), vec2(w, 50.));
                if (entered || self.button(ui, btn, "Подтвердить", true, !self.busy)) && !self.busy
                {
                    if is_pre {
                        self.submit_otp_pre(backend);
                    } else {
                        self.submit_otp_2fa(backend);
                    }
                }
                let can_resend = is_pre
                    && matches!(self.otp_method.as_str(), "sms" | "push" | "callreset");
                if can_resend {
                    let again = Rect::from_center_size(pos2(cx, top + 200.), vec2(w, 34.));
                    if self.link(ui, again, "Отправить код ещё раз") && !self.busy
                    {
                        let m = self.otp_method.clone();
                        self.request_otp(backend, m);
                    }
                }
                let back = Rect::from_center_size(
                    pos2(cx, top + if can_resend { 238. } else { 200. }),
                    vec2(w, 34.),
                );
                if self.link(ui, back, "Выбрать другой способ входа") {
                    self.back_to_choice();
                }
            }
        }
        if cancel && allow_cancel {
            self.cancel = true;
        }
        cancel
        }).inner
    }
}

#[allow(dead_code)]
fn _keep_error_trait(_: &dyn Fn(&VkError) -> String) {}
