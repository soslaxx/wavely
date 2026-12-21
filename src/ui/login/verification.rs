//! VK controls the verification page. The user must finish it or cancel.
use super::*;
use crate::vk::auth::{Challenge, verification_url};

pub(super) enum Outcome {
    Wait,
    Done(String),
    Cancel,
    Unavailable,
}
pub(super) struct Dialog {
    pub challenge: Challenge,
    text: String,
    focus: Option<&'static str>,
    #[cfg(any(windows, target_os = "linux"))]
    view: Option<wry::WebView>,
    bounds: [i32; 4],
    completed: Option<Receiver<String>>,
}
impl Dialog {
    pub fn new(challenge: Challenge) -> Self {
        Self {
            challenge,
            text: String::new(),
            focus: Some("captcha-input"),
            #[cfg(any(windows, target_os = "linux"))]
            view: None,
            bounds: [0; 4],
            completed: None,
        }
    }

    pub fn ui(&mut self, u: &mut Ui, frame: &eframe::Frame) -> Outcome {
        let r = u.max_rect().shrink2(vec2(24., 38.));
        let web = self.challenge.web;
        let h = if web { r.height().min(660.) } else { 400. };
        let card = Rect::from_center_size(r.center(), vec2(if web { 540. } else { 434. }, h));
        fill(u, card, 20., Color32::from_rgb(19, 20, 24));
        let x = card.center().x;
        let y = card.top();
        mid(u, x, y + 34., "Проверка VK ID", 22., true, WHITE);
        mid(
            u,
            x,
            y + 62.,
            if web {
                "Пройдите проверку, чтобы продолжить вход"
            } else {
                "Введите символы с картинки"
            },
            14.,
            false,
            MUTED,
        );
        if self.challenge.answer.is_closed()
            || u.input(|i| i.key_pressed(Key::Escape))
            || btn(
                u,
                card.right() - 28.,
                y + 30.,
                "x",
                "Отменить проверку",
                MUTED,
                18.,
            )
        {
            return Outcome::Cancel;
        }
        let panel = rect(
            card.left() + 22.,
            y + 86.,
            card.width() - 44.,
            if web { h - 110. } else { 122. },
        );
        if !self.show_vk(frame, panel, u.ctx().pixels_per_point()) {
            return Outcome::Unavailable;
        }
        if web {
            if let Some(value) = self.completed.as_ref().and_then(|r| r.try_recv().ok()) {
                return Outcome::Done(value);
            }
        } else {
            let field = rect(card.left() + 30., y + 228., card.width() - 60., 48.);
            let enter = LoginUi::input_field(
                u,
                field,
                "captcha-input",
                &mut self.text,
                "Код с картинки",
                false,
                &mut self.focus,
            );
            let code = self.text.trim();
            let valid = !code.is_empty() && code.len() <= 64;
            let bg = if valid { accent(u) } else { MUTED };
            if (chip(
                u,
                field.translate(vec2(0., 68.)),
                "",
                "Продолжить",
                bg,
                Color32::BLACK,
            ) || enter)
                && valid
            {
                return Outcome::Done(code.into());
            }
        }
        Outcome::Wait
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn show_vk(&mut self, _: &eframe::Frame, _: Rect, _: f32) -> bool {
        false
    }
    #[cfg(any(windows, target_os = "linux"))]
    fn show_vk(&mut self, frame: &eframe::Frame, r: Rect, scale: f32) -> bool {
        let pixels = [r.left(), r.top(), r.width(), r.height()].map(|n| (n * scale).round() as i32);
        let b = wry::Rect {
            position: wry::dpi::PhysicalPosition::new(pixels[0], pixels[1]).into(),
            size: wry::dpi::PhysicalSize::new(pixels[2] as u32, pixels[3] as u32).into(),
        };
        if let Some(view) = &self.view {
            if pixels != self.bounds {
                if view.set_bounds(b).is_err() {
                    return false;
                }
                self.bounds = pixels;
            }
            return true;
        }
        let mut context =
            wry::WebContext::new(Some(crate::accounts::data_dir().join("verification")));
        let mut builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_incognito(true)
            .with_bounds(b)
            .with_url(&self.challenge.url)
            .with_navigation_handler(|s| verification_url(&s) || s == "about:blank")
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny);
        if self.challenge.web {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            self.completed = Some(rx);
            builder = builder
                .with_initialization_script(include_str!("verification.js"))
                .with_ipc_handler(move |message| {
                    let value = message.body();
                    if verification_url(&message.uri().to_string())
                        && (16..=16384).contains(&value.len())
                        && !value.contains(char::is_whitespace)
                    {
                        let _ = tx.try_send(value.clone());
                    }
                });
        }
        self.bounds = pixels;
        self.view = builder.build_as_child(frame).ok();
        self.view.is_some()
    }
}
