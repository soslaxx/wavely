use super::*;
use crate::vk::{CatalogLink, player_url};

pub(super) struct Player {
    title: String,
    url: String,
    #[cfg(any(windows, target_os = "linux"))]
    view: Option<wry::WebView>,
    bounds: [i32; 4],
    failed: bool,
}
impl App {
    pub(super) fn video_grid(&mut self, u: &mut Ui, clips: &[(usize, CatalogLink)]) {
        heading(u, "Музыкальные видео");
        let cols = ((u.available_width() + 16.) / 248.).floor().clamp(1., 5.) as usize;
        let width = (u.available_width() + 16.) / cols as f32 - 16.;
        let h = width * 9. / 16.;
        for row in clips.chunks(cols) {
            let r = block(u, h + 70.);
            if !u.is_rect_visible(r) {
                continue;
            }
            for (j, (art, link)) in row.iter().enumerate() {
                let x = r.left() + j as f32 * (width + 16.);
                let cover = rect(x, r.top(), width, h);
                let response = hit(u, cover.with_max_y(cover.bottom() + 54.));
                self.images.draw(u, *art, cover, 10.);
                let t = hover(u, &response);
                fill(u, cover, 10., black((22. + t * 40.) as u8));
                let radius = 20. + t * 2.;
                u.painter()
                    .circle_filled(cover.center(), radius, black(172));
                glyph(u, cover.center(), radius, false, WHITE);
                fit(
                    u,
                    rect(x, cover.bottom() + 6., width, 23.),
                    &link.title,
                    15.,
                    true,
                    WHITE,
                );
                fit(
                    u,
                    rect(x, cover.bottom() + 29., width, 19.),
                    &link.subtitle,
                    13.,
                    false,
                    MUTED,
                );
                if response.vk_tip(&link.title).clicked()
                    && let Some(url) = link.destination.strip_prefix("video:")
                    && player_url(url)
                {
                    if self.s.play.playing || self.backend.desired_playing {
                        self.toggle();
                    }
                    self.video = Some(Player {
                        title: link.title.clone(),
                        url: url.into(),
                        #[cfg(any(windows, target_os = "linux"))]
                        view: None,
                        bounds: [0; 4],
                        failed: !cfg!(any(windows, target_os = "linux")),
                    });
                    u.ctx().request_repaint();
                }
            }
        }
    }
}
impl Player {
    pub(super) fn screen(&mut self, c: &Context, frame: &eframe::Frame) -> bool {
        let mut close = c.input(|i| i.key_pressed(Key::Escape));
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(c, |u| {
                let r = u.max_rect();
                let y = r.top() + 28.;
                close |= btn(u, 28., y, "arrow-left", "Вернуться к музыке", WHITE, 22.);
                fit(
                    u,
                    rect(58., y - 16., r.width() - 238., 32.),
                    &self.title,
                    17.,
                    true,
                    WHITE,
                );
                if chip(
                    u,
                    rect(r.right() - 170., y - 18., 154., 36.),
                    "",
                    "Открыть в VK ↗",
                    CARD,
                    WHITE,
                ) {
                    c.open_url(OpenUrl::new_tab(&self.url));
                }
                #[cfg(any(windows,target_os="linux"))]
                {
                    let scale = c.pixels_per_point();
                    let bounds = [
                        0,
                        (56. * scale).round() as i32,
                        (r.width() * scale).round() as i32,
                        ((r.height() - 56.) * scale).max(1.).round() as i32,
                    ];
                    let b = wry::Rect {
                        position: wry::dpi::PhysicalPosition::new(bounds[0], bounds[1]).into(),
                        size: wry::dpi::PhysicalSize::new(bounds[2] as u32, bounds[3] as u32)
                            .into(),
                    };
                    if !self.failed && self.view.is_none() {
                        let mut context =
                            wry::WebContext::new(Some(crate::accounts::data_dir().join("video")));
                        let result = wry::WebViewBuilder::new_with_web_context(&mut context)
                            .with_bounds(b)
                            .with_incognito(true)
                            .with_url(&self.url)
                            .with_navigation_handler(|s| player_url(&s) || s == "about:blank")
                            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                            .build_as_child(frame);
                        match result {
                            Ok(view) => self.view = Some(view),
                            Err(_) => self.failed = true,
                        }
                    }
                    if self.bounds != bounds
                        && let Some(view) = &self.view
                    {
                        let _ = view.set_bounds(b);
                        self.bounds = bounds;
                    }
                }
                if self.failed {
                    mid(
                        u,
                        r.center().x,
                        r.center().y,
                        if cfg!(target_os = "linux") { "Не удалось открыть плеер VK. Проверьте WebKitGTK или откройте клип в VK." } else { "Не удалось открыть плеер VK. Проверьте WebView2 или откройте клип в VK." },
                        16.,
                        false,
                        MUTED,
                    );
                }
            });
        close
    }
}
