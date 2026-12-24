use super::*;
use crate::updates::State;

impl App {
    pub(super) fn update_controls(&mut self, u: &mut Ui) {
        let en = self.s.settings.language == 1;
        let choose = |ru, en_text| if en { en_text } else { ru };
        let available = matches!(self.updates.state, State::Available(_));
        let busy = matches!(self.updates.state, State::Checking | State::Installing)
            || (cfg!(windows) && matches!(self.updates.state, State::Launched));
        let text = match &self.updates.state {
            State::Idle => choose("Обновления Wavely", "Wavely updates").into(),
            State::Checking => choose("Проверяем обновления…", "Checking for updates…").into(),
            State::Current => choose("Установлена последняя версия", "Wavely is up to date").into(),
            State::Available(v) => format!(
                "{} {}",
                choose("Доступна версия", "Available version"),
                v.version
            ),
            State::Launched if cfg!(target_os = "linux") => {
                choose("Пакет скачан", "Package downloaded").into()
            }
            State::Installing | State::Launched => {
                choose("Обновляем Wavely…", "Updating Wavely…").into()
            }
            State::Error(e) => {
                if en {
                    "Update check failed".to_string()
                } else {
                    e.to_string()
                }
            }
        };
        let narrow = u.available_width() < 480.;
        let r = block(u, if narrow { 112. } else { 72. });
        fill(u, r, 14., CARD);
        let w = if narrow { r.width() - 32. } else { 165. };
        let x = r.left() + 16.;
        let y = r.top() + if narrow { 29. } else { 36. };
        icon(u, x + 10., y, 19., "download", accent(u));
        fit(
            u,
            rect(
                x + 30.,
                y - 14.,
                r.width() - if narrow { 62. } else { 230. },
                28.,
            ),
            &text,
            14.,
            true,
            WHITE,
        );
        if !busy
            && chip(
                u,
                rect(
                    r.right() - w - 16.,
                    r.bottom() - if narrow { 50. } else { 54. },
                    w,
                    36.,
                ),
                "",
                if available {
                    choose("Обновить", "Update")
                } else {
                    choose("Проверить", "Check for updates")
                },
                glass(16),
                WHITE,
            )
        {
            if available {
                self.updates.prompt = true;
            } else if self.review.is_none() {
                self.updates.check_now(u.ctx());
            }
        }
    }

    pub(super) fn update_prompt(&mut self, c: &Context) {
        if !self.updates.prompt {
            return;
        }
        let en = self.s.settings.language == 1;
        let choose = |ru, en_text| if en { en_text } else { ru };
        let busy = matches!(self.updates.state, State::Installing);
        let available = matches!(self.updates.state, State::Available(_));
        let (title, detail) = match &self.updates.state {
            State::Available(v) => (
                format!("{} {}", choose("Доступна Wavely", "Wavely"), v.version),
                if cfg!(target_os = "linux") {
                    choose(
                        "Откроется папка с пакетом для установки.",
                        "The folder with the installation package will open.",
                    )
                } else {
                    choose(
                        "После установки плеер перезапустится.",
                        "Wavely will restart after installation.",
                    )
                },
            ),
            State::Installing => (
                choose("Обновляем Wavely", "Updating Wavely").to_string(),
                choose(
                    "Загружаем и проверяем установщик…",
                    "Downloading and verifying the installer…",
                ),
            ),
            State::Error(e) => (
                choose("Не удалось обновить", "Update failed").to_string(),
                if en { "Please try again in About." } else { *e },
            ),
            State::Launched if cfg!(target_os = "linux") => (
                choose("Пакет скачан", "Package downloaded").to_owned(),
                choose(
                    "Установите обновление из открывшейся папки.",
                    "Install the update from the opened folder.",
                ),
            ),
            State::Launched => {
                self.exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            _ => return,
        };
        let mut close = false;
        let mut accept = false;
        let modal = Modal::new(Id::new("release-update"))
            .frame(Frame::NONE)
            .backdrop_color(black(162))
            .show(c, |u| {
                let r = u
                    .allocate_space(vec2(444., if busy { 122. } else { 182. }))
                    .1;
                fill(u, r, 18., PANEL);
                line(u, r, 18., glass(25));
                let x = r.left() + 24.;
                let y = r.top() + 36.;
                let col = accent(u);
                icon(u, x + 11., y, 22., "download", col);
                fit(
                    u,
                    rect(x + 34., y - 18., 344., 36.),
                    &title,
                    22.,
                    true,
                    WHITE,
                );
                fit(u, rect(x, y + 21., 396., 28.), detail, 14., false, MUTED);
                if busy {
                    orbit_loader(u, pos2(r.right() - 44., r.top() + 62.), 18.);
                    return;
                }
                close = btn(u, r.right() - 30., y, "x", "Закрыть", MUTED, 18.);
                if available {
                    close |= chip(
                        u,
                        rect(x, y + 80., 190., 42.),
                        "",
                        choose("Не сейчас", "Not now"),
                        glass(15),
                        WHITE,
                    );
                    accept = chip(
                        u,
                        rect(x + 204., y + 80., 192., 42.),
                        "",
                        choose("Обновить", "Update"),
                        col,
                        Color32::from_rgb(10, 12, 16),
                    );
                } else {
                    close |= chip(
                        u,
                        rect(x, y + 80., 396., 42.),
                        "",
                        choose("Закрыть", "Close"),
                        glass(15),
                        WHITE,
                    );
                }
            });
        if accept {
            self.updates.accept(c)
        } else if !busy && (close || modal.should_close()) {
            self.updates.prompt = false
        }
    }
}
