use super::shell::window_drag;
use super::*;

#[derive(Clone, Copy)]
struct QueueDrag(usize);
impl App {
    pub(super) fn bottom(&mut self, u: &mut Ui, r: Rect) {
        let w = r.width();
        let y = r.center().y;
        let id = self.s.play.id();
        let d = self.s.settings.design.clone();
        if !self.full {
            fill(u, r, 0., color(self.colors().rgb[4]));
        }
        let sz = d.art.min(r.height() - 8.);
        let left = sz + 28.;
        let art = center(16. + sz * 0.5, y, sz);
        self.cover(u, art, 5.);
        let a = hit(u, art);
        if a.hovered() {
            fill(u, art, 5., black(110));
            icon(u, art.center().x, y, 22., "chevron-up", WHITE)
        }
        if a.secondary_clicked() {
            self.popup(Menu::Track(id), art.left_top());
        }
        if a.clicked() {
            if self.full {
                self.full = false
            } else {
                self.expand()
            }
        }
        let narrow = w < 1110.;
        let width = (w * 0.39)
            .min(700.)
            .min(w - if narrow { 520. } else { 640. })
            .max(190.);
        let x = w / 2.;
        let max = (x - width / 2. - left - 51.).max(52.);
        let span = if d.album {
            max
        } else {
            u.painter()
                .layout_no_wrap(self.cat.tracks[id].title.clone(), font(15., true), WHITE)
                .size()
                .x
                .max(
                    u.painter()
                        .layout_no_wrap(self.cat.artist(id).into(), font(13., false), WHITE)
                        .size()
                        .x,
                )
                .min(max)
        };
        let tags = rect(
            left,
            y - if d.artist || d.album { 21. } else { 10. },
            span + 1.,
            21.,
        );
        fit(u, tags, &self.cat.tracks[id].title, 15., true, WHITE);
        let a = hit(u, tags);
        if a.clicked() {
            self.expand()
        }
        if a.secondary_clicked() {
            self.popup(Menu::Track(id), tags.center())
        }
        let sub = tags.translate(vec2(0., 21.));
        let mut by = if d.artist {
            self.cat.artist(id).to_string()
        } else {
            String::new()
        };
        if d.album {
            if d.artist {
                by.push_str(" · ")
            }
            by.push_str(&self.cat.albums[self.cat.tracks[id].album].name);
        }
        fit(u, sub, &by, 13., false, MUTED);
        if (d.artist || d.album) && hit(u, sub).clicked() {
            self.go(if d.album {
                Page::Album(self.cat.tracks[id].album)
            } else {
                Page::Artist(self.cat.tracks[id].artist)
            })
        }
        if let Some(test) = self.review.as_mut() {
            test.like_x = span + left + 24.;
        }
        if d.like && w > 700. {
            self.like(u, span + left + 24., y, id);
        }
        self.controls(u, x, y - if d.across { 0. } else { 10. }, false);
        if d.across {
            self.timeline(u, -48., r.top() + 5., w + 96.);
            mid(u, x - 139., y, time(self.s.play.pos), 12., false, MUTED);
            if d.clock < 2 {
                mid(
                    u,
                    x + 139.,
                    y,
                    time(
                        self.cat.tracks[id].length as f32
                            - if d.clock == 1 { self.s.play.pos } else { 0. },
                    ),
                    12.,
                    false,
                    MUTED,
                );
            }
        } else {
            self.timeline(u, x - width / 2., y + r.height() * 0.2625, width);
        }
        let vx = w - if narrow { 133. } else { 206. };
        for (i, (ic, t, p)) in [
            ("panel-right-close", "Сейчас играет", 5),
            ("mic-vocal", "Текст песни", 2),
            ("list-music", "Очередь", 1),
            ("monitor-speaker", "Устройства", 7),
        ]
        .into_iter()
        .enumerate()
        {
            if narrow && i == 3
                || !d.pane && i == 0
                || !d.show_words && i == 1
                || !d.devices && i == 3
                || w < 790. && i < 2
            {
                continue;
            }
            let selected = if self.full {
                self.stage == 0 && (self.full_tab == p || p == 5 && self.full_tab == 3)
            } else {
                self.panel == p && (p != 5 || w >= 1280.) || p == 5 && self.panel == 6
            };
            let cx = vx - (if narrow { 3 } else { 4 } - i) as f32 * 34.;
            if btn(
                u,
                cx,
                y,
                ic,
                t,
                if selected { accent(u) } else { MUTED },
                18.,
            ) {
                if self.full && p == 7 {
                    self.dialog = Some(Dialog::Devices)
                } else if self.full {
                    self.stage = 0;
                    self.full_tab = if p == 5 { 3 } else { p };
                } else if selected {
                    self.close_panel();
                } else {
                    self.panel = if p == 5 { 6 } else { p };
                }
                self.manual = false;
                self.lyric = usize::MAX;
            }
        }
        let vol = self.s.play.volume;
        let ic = if self.s.play.muted || vol == 0. {
            "volume-x"
        } else if vol < 0.42 {
            "volume-1"
        } else {
            "volume-2"
        };
        if btn(u, vx, y, ic, "Звук", WHITE, 21.) {
            self.s.play.muted = !self.s.play.muted;
        }
        let area = rect(vx + 19., y - 14., if narrow { 60. } else { 100. }, 28.);
        if u.rect_contains_pointer(area.expand(8.)) {
            let d = u.input(|i| i.smooth_scroll_delta.y);
            if d != 0. {
                self.s.play.volume = (vol + d * 0.002).clamp(0., 1.);
                self.s.play.muted = false;
            }
        }
        let mut v = if self.s.play.muted { 0. } else { vol };
        if (!d.volume || u.rect_contains_pointer(area.expand(40.)))
            && slider(u, area, &mut v, 1., false)
        {
            self.s.play.volume = v;
            self.s.play.muted = false;
        }
        if narrow {
            if btn(u, w - 29., y, "ellipsis", "Режимы плеера", WHITE, 20.) {
                self.popup(Menu::More, pos2(w - 20., y))
            }
        } else {
            if btn(
                u,
                w - 65.,
                y,
                "picture-in-picture-2",
                "Мини-плеер",
                MUTED,
                20.,
            ) {
                self.set_mini(u.ctx(), 1)
            }
            if btn(u, w - 24., y, "maximize-2", "Большой плеер", MUTED, 20.) {
                if self.full {
                    self.toggle_fs(u.ctx())
                } else {
                    self.expand();
                }
            }
        }
    }
    fn cover(&mut self, u: &mut Ui, r: Rect, radius: f32) {
        let t = if self.motion() && self.cover_time >= 0. {
            ((self.now - self.cover_time) / self.duration(0.48) as f64).clamp(0., 1.) as f32
        } else {
            1.
        };
        self.images
            .draw(u, self.cat.cover(self.s.play.id()), r, radius);
        if t < 1. {
            let mut v = u.new_child(UiBuilder::new().id_salt("cover-fade").max_rect(r));
            v.multiply_opacity(1. - t);
            self.images.draw(&v, self.old_cover, r, radius);
            u.ctx().request_repaint();
        }
    }
    fn controls(&mut self, u: &mut Ui, x: f32, y: f32, big: bool) {
        let d = if big { 77. } else { 45. };
        let s = if big { 27. } else { self.s.settings.design.ctl };
        if btn(
            u,
            x - d * 2.,
            y,
            "shuffle",
            "Перемешать",
            if self.s.play.queue.original.is_some() {
                accent(u)
            } else {
                MUTED
            },
            s - 2.,
        ) {
            self.queue_cache = None;
            self.s.play.shuffle()
        }
        for sign in [-1., 1.] {
            let cx = x + sign * d;
            let a = hit(u, center(cx, y, s + 15.));
            let color = if a.hovered() { accent(u) } else { WHITE };
            let z = s * 0.85;
            let p = pos2(cx, y);
            let points = [(-0.4, -0.46), (0.32, 0.), (-0.4, 0.46)]
                .map(|(xx, yy)| p + vec2(xx * z * sign, yy * z));
            u.painter()
                .add(Shape::convex_polygon(points.to_vec(), color, Stroke::NONE));
            fill(
                u,
                Rect::from_center_size(p + vec2(z * 0.37 * sign, 0.), vec2(z * 0.14, z * 0.9)),
                1.5,
                color,
            );
            if a.vk_tip(if sign > 0. {
                "Следующий"
            } else {
                "Предыдущий"
            })
            .clicked()
            {
                self.step(sign > 0.)
            }
        }
        if play(
            u,
            x,
            y,
            if big {
                58.
            } else {
                self.s
                    .settings
                    .design
                    .play_size
                    .min(self.s.settings.design.bar - 33.)
            },
            self.s.play.playing,
        ) {
            self.toggle()
        }
        let rep = self.s.play.repeat;
        if btn(
            u,
            x + d * 2.,
            y,
            if rep == 2 { "repeat-1" } else { "repeat" },
            ["Повтор выключен", "Повтор очереди", "Повтор трека"][rep as usize],
            if rep != 0 { accent(u) } else { MUTED },
            s - 2.,
        ) {
            self.s.play.repeat = (rep + 1) % 3;
        }
    }
    fn timeline(&mut self, u: &mut Ui, x: f32, y: f32, w: f32) {
        let tid = self.s.play.id();
        let len = self
            .cat
            .tracks
            .get(tid)
            .map(|t| t.length as f32)
            .unwrap_or(0.0);
        let max = len
            .max(if self.s.play.duration > 1.0 {
                self.s.play.duration
            } else {
                0.0
            })
            .max(1.0);
        let mut pos = self.s.play.pos;
        mid(u, x + 19., y, time(pos), 12., false, MUTED);
        let d = &self.s.settings.design;
        if d.clock < 2 {
            mid(
                u,
                x + w - 19.,
                y,
                if d.clock == 1 {
                    format!("-{}", time(max - pos))
                } else {
                    time(max)
                },
                12.,
                false,
                MUTED,
            );
        }
        let col = match d.progress {
            1 => accent(u),
            2 => tint(self.palette[0], 1.).lerp_to_gamma(WHITE, 0.28),
            _ => WHITE,
        };
        u.data_mut(|m| m.insert_temp(Id::new("timeline"), (d.thick, d.knob, col)));
        if slider(u, rect(x + 48., y - 10., w - 96., 20.), &mut pos, max, true) {
            self.seek_real(pos)
        }
    }
    pub(super) fn backdrop(&mut self, u: &mut Ui, r: Rect) {
        let cfg = &self.s.settings;
        let d = &cfg.design;
        let cover = self.cat.cover(self.s.play.id());
        let motion = self.motion();
        let delta = if motion {
            vec2(
                (self.now * 0.16).sin() as f32,
                (self.now * 0.24).cos() as f32,
            ) * d.drift
        } else {
            Vec2::ZERO
        };
        let zoom = r.size() * ((d.bg_scale - 1. + 0.08 * d.drift) * 0.5);
        let bg = r.expand2(zoom).translate(delta * zoom);
        match cfg.backdrop {
            0 | 4 => {
                let fade = if motion && self.cover_time >= 0. {
                    ((self.now - self.cover_time) / self.duration(d.transition) as f64)
                        .clamp(0., 1.) as f32
                } else {
                    1.
                };
                let blur = if cfg.blur && cfg.backdrop == 0 {
                    cfg.softness
                } else {
                    0.
                };
                if fade < 1. {
                    self.images
                        .background(u, self.old_cover, bg, blur, cfg.saturation, 1.);
                    u.ctx().request_repaint();
                }
                self.images
                    .background(u, cover, bg, blur, cfg.saturation, fade);
            }
            1 => self.visual(u, r, 2., 0., self.palette),
            3 => fill(u, r, 0., color(d.static_bg)),
            5 => {
                if let Some(h) = &self.prefs.wallpaper {
                    let size = h.size_vec2();
                    let factor = (bg.size() / size).max_elem();
                    u.painter().image(
                        h.id(),
                        Rect::from_center_size(bg.center(), size * factor),
                        rect(0., 0., 1., 1.),
                        WHITE,
                    );
                }
            }
            _ => fill(u, r, 0., Color32::BLACK),
        }
        if matches!(cfg.backdrop, 0 | 4 | 5) {
            fill(u, r, 0., black((cfg.darkness * 255.) as u8));
        }
        if motion && d.drift > 0. {
            u.ctx().request_repaint_after(Duration::from_millis(16));
        }
        let shade = |x: f32| black((x * d.vignette) as u8);
        gradient(
            u,
            r.with_min_y(r.top() + r.height() * 0.58),
            CLEAR,
            shade(218.),
        );
        side_gradient(
            u,
            r.with_max_x(r.left() + r.width() * 0.32),
            shade(102.),
            CLEAR,
        );
        side_gradient(
            u,
            r.with_min_x(r.left() + r.width() * 0.38),
            CLEAR,
            shade(136.),
        );
        gradient(
            u,
            r.with_max_y(r.top() + r.height() * 0.25),
            shade(96.),
            CLEAR,
        );
    }
    pub(super) fn big_player(&mut self, u: &mut Ui, r: Rect, progress: f32) {
        let opacity = ease(progress * 1.35);
        let mut bg = child(u, r, "ambient");
        bg.multiply_opacity(opacity);
        fill(&bg, r, 0., Color32::BLACK);
        self.backdrop(&mut bg, r);
        let content = ease((progress - 0.18) / 0.82);
        let d = self.s.settings.design.clone();
        let id = self.s.play.id();
        let w = r.width();
        let h = r.height();
        let idle = d.hide && self.now - self.last_activity > d.idle as f64 && self.s.play.playing;
        let fade = u
            .ctx()
            .animate_bool_with_time(Id::new("idle"), idle, self.duration(0.42));
        let mut top = child(u, rect(0., 0., w, 76.), "big-top");
        top.multiply_opacity(content * (1. - fade));
        window_drag(&mut top, rect(92., 0., w - 324., 70.), true);
        if btn(
            &mut top,
            42.,
            36.,
            "chevron-down",
            "Свернуть плеер",
            WHITE,
            28.,
        ) {
            self.full = false;
            self.lyric = usize::MAX;
        }
        mid(&top, w / 2., 23., "ИСТОЧНИК", 11., true, MUTED);
        let width = top
            .painter()
            .layout_no_wrap(self.s.play.queue.source.clone(), font(16., true), WHITE)
            .size()
            .x
            .min(w - 454.);
        fit(
            &top,
            rect((w - width) * 0.5, 31., width + 1., 28.),
            &self.s.play.queue.source,
            16.,
            true,
            WHITE,
        );
        if btn(&mut top, w - 99., 36., "share", "Поделиться", WHITE, 23.) {
            let link = if self.real {
                self.cat.tracks[id]
                    .source
                    .as_ref()
                    .map(|s| format!("https://vk.com/audio{}_{}", s.owner_id, s.audio_id))
                    .unwrap_or_default()
            } else {
                format!("vkmusic-demo://track/{id}")
            };
            if link.is_empty() {
                self.notify("Ссылка недоступна")
            } else {
                self.share(u, link)
            }
        }
        if btn(
            &mut top,
            w - 42.,
            36.,
            if self.fs { "minimize-2" } else { "maximize" },
            "Полный экран",
            WHITE,
            22.,
        ) {
            self.toggle_fs(u.ctx())
        }
        if btn(
            &mut top,
            w - 154.,
            36.,
            "disc-3",
            "Погружение",
            if self.stage == 1 { accent(u) } else { WHITE },
            21.,
        ) {
            self.stage = if self.stage == 1 { 0 } else { 1 }
        }
        if btn(
            &mut top,
            w - 202.,
            36.,
            "mic-vocal",
            "Только текст",
            if self.stage == 2 { accent(u) } else { WHITE },
            21.,
        ) {
            self.stage = if self.stage == 2 { 0 } else { 2 };
            self.manual = false;
            self.lyric = usize::MAX;
        }
        let bar = rect(0., h - d.bar, w, d.bar);
        let focus = ease(u.ctx().animate_bool_with_time(
            Id::new("immersive-center"),
            self.stage == 1,
            self.duration(0.54),
        ));
        if self.stage != 2 {
            let cx = lerp(
                (w * if d.flip {
                    1. - d.ratio / 2.
                } else {
                    d.ratio / 2.
                })..=w / 2.,
                focus,
            );
            let size = (w * (d.ratio - 0.1))
                .min(h - 168. - d.bar)
                .clamp(130., d.large);
            let y = (h - d.bar - size) * 0.5;
            let sz = d.art.min(d.bar - 8.);
            let art = center(16. + sz / 2., h - d.bar / 2., sz)
                .lerp_towards(&rect(cx - size / 2., y, size, size), progress);
            u.painter().add(
                Shadow {
                    offset: [0, 8],
                    blur: 32,
                    spread: 1,
                    color: black((d.shadow * 255.) as u8),
                }
                .as_shape(art, CornerRadius::same(d.corner as u8)),
            );
            self.cover(u, art, lerp(5.0..=d.corner, progress));
            u.multiply_opacity(content);
            if hit(u, art).vk_tip("Режим погружения").clicked() {
                self.stage = if self.stage == 1 { 0 } else { 1 }
            }
            let b = rect(
                cx - size / 2.,
                y + size + 13. + (1. - content) * 16.,
                size - 82.,
                32.,
            );
            fit(u, b, &self.cat.tracks[id].title, 27., true, WHITE);
            let sub = b.translate(vec2(0., 29.));
            let by = if d.record {
                format!(
                    "{} · {}",
                    self.cat.artist(id),
                    self.cat.albums[self.cat.tracks[id].album].name
                )
            } else {
                self.cat.artist(id).to_string()
            };
            fit(u, sub, &by, 16., false, glass(212));
            if hit(u, sub).clicked() {
                self.go(Page::Artist(self.cat.tracks[id].artist))
            }
            self.like(u, b.right() + 26., b.bottom(), id);
            if btn(
                u,
                b.right() + 64.,
                b.bottom(),
                "ellipsis",
                "Ещё",
                WHITE,
                21.,
            ) {
                self.popup(Menu::Track(id), b.right_bottom())
            }
        }
        if self.stage == 0 {
            let area = rect(
                if d.flip { w * 0.045 } else { w * d.ratio },
                (h * 0.125).clamp(72., 162.),
                (w * (0.945 - d.ratio)).min(868.),
                h - (h * 0.125).clamp(72., 162.) - 24. - d.bar,
            );
            let area = area.translate(vec2(0., 18. * (1. - content)));
            let mut v = child(u, area, "main-tab");
            v.multiply_opacity(1. - focus);
            self.right_panel(&mut v, area, true)
        } else if self.stage == 2 {
            let width = (w * 0.8).min(830.);
            self.lyrics(u, rect((w - width) / 2., 78., width, h - d.bar - 86.), true)
        }
        let mut bottom = child(u, bar, "bar");
        if d.hide {
            bottom.multiply_opacity(1. - fade * 0.8);
        }
        self.bottom(&mut bottom, bar);
    }
    fn related(&self, id: usize, rank: usize) -> usize {
        if self.cat.real {
            let n = self.cat.tracks.len();
            if n <= 2 {
                return id;
            }
            let id = id.min(n - 1);
            let artist = self.cat.tracks[id].artist;
            let mut seen = 0usize;
            for d in 1..=n.min(500) {
                let k = (id + d) % n;
                if k == 0 || k == id || self.s.hidden.contains(&k) {
                    continue;
                }
                if self.cat.tracks[k].artist == artist || rank <= 1 {
                    seen += 1;
                    if seen >= rank.max(1) || self.cat.tracks[k].artist == artist {
                        return k;
                    }
                }
            }
            return id;
        }
        let genre = self.cat.tracks[id].genre;
        (1..=COUNT)
            .map(|d| (id + 17 * d) % COUNT)
            .filter(|&k| {
                k != id && self.cat.tracks[k].genre == genre && !self.s.hidden.contains(&k)
            })
            .nth(rank - 1)
            .unwrap_or((id + rank) % COUNT)
    }
    fn now_playing(&mut self, v: &mut Ui) {
        let id = self.s.play.id();
        let k = self.cat.tracks[id].artist;
        let w = v.available_width();
        let art = block(v, w);
        self.cover(v, art, 6.);
        if hit(v, art).vk_tip("Большой плеер").clicked() {
            self.expand()
        }
        let b = block(v, 80.);
        let x = b.left();
        let y = b.center().y;
        fit(
            v,
            rect(x, y - 26., w - 68., 29.),
            &self.cat.tracks[id].title,
            22.,
            true,
            WHITE,
        );
        let sub = rect(x, y + 3., w - 68., 22.);
        if let Some(err) = self.s.play.error.clone() {
            fit(v, sub, &err, 13.5, false, RED);
        } else if self.s.play.loading {
            orbit_loader(v, pos2(x + 8., y + 14.), 8.);
            fit(
                v,
                rect(x + 22., y + 3., w - 90., 22.),
                &format!("{}  ·  Загрузка…", self.cat.artist(id)),
                15.,
                false,
                MUTED,
            );
        } else {
            fit(v, sub, self.cat.artist(id), 15., false, MUTED);
        }
        if hit(v, sub).clicked() {
            self.go(Page::Artist(k))
        }
        self.like(v, b.right() - 16., y, id);
        if v.rect_contains_pointer(b) && btn(v, b.right() - 49., y, "ellipsis", "Ещё", MUTED, 18.)
        {
            self.popup(Menu::Track(id), b.center());
        }
        let card = block(v, 152.);
        let hue = if self.s.settings.dynamic {
            self.palette[0]
        } else {
            DEFAULT[0]
        };
        fill(v, card, 6., tint(hue, 0.49));
        gradient(v, card.shrink(1.), CLEAR, black(97));
        let y = card.top();
        label(v, x + 16., y + 23., "Текст песни", 14., true, WHITE);
        icon(v, card.right() - 23., y + 23., 17., "expand", WHITE);
        let t = self.lyric_time();
        if self.sing.engine.lines.is_empty() {
            let loading = self.real
                && !self.s.lyrics.contains_key(&id)
                && self.cat.tracks.get(id).is_some_and(|t| t.source.is_some());
            if loading {
                orbit_loader(v, pos2(x + 32., y + 80.), 14.);
                fit(
                    v,
                    rect(x + 56., y + 50., w - 72., 60.),
                    "Загружаем текст песни…",
                    15.,
                    true,
                    glass(190),
                );
            } else {
                fit(
                    v,
                    rect(x + 16., y + 50., w - 32., 60.),
                    "Для этого трека пока нет текста",
                    15.,
                    true,
                    glass(190),
                );
            }
        } else {
            let len = self.sing.engine.lines.len();
            let active = self.sing.engine.at(t).min(len - 1);
            for i in 0..3.min(len - active) {
                fit(
                    v,
                    rect(x + 16., y + 44. + i as f32 * 31., w - 32., 30.),
                    &self.sing.engine.lines[active + i].text,
                    17.,
                    true,
                    glass([255, 165, 72][i]),
                )
            }
        }
        if hit(v, card).vk_tip("Открыть текст песни").clicked() {
            self.panel = 2;
            self.manual = false;
            self.lyric = usize::MAX
        }
        v.add_space(20.);
        let pic = block(v, w * 0.57);
        self.images.draw(v, self.cat.artists[k].photo, pic, 6.);
        gradient(v, pic, CLEAR, black(168));
        label(
            v,
            x + 14.,
            pic.bottom() - 22.,
            self.cat.artist(id),
            19.,
            true,
            WHITE,
        );
        if hit(v, pic).clicked() {
            self.go(Page::Artist(k))
        }
        let b = block(v, 42.);
        let artist_line = if self.real {
            format!(
                "{} треков в вашем каталоге",
                count(self.cat.tracks.iter().filter(|t| t.artist == k).count())
            )
        } else {
            format!("{} слушателей", count(1240500 + k * 4213))
        };
        label(v, x, b.center().y, artist_line, 13., false, MUTED);
        let follow = self.s.follows.contains(&k);
        if btn(
            v,
            b.right() - 17.,
            b.center().y,
            if follow {
                "circle-check"
            } else {
                "circle-plus"
            },
            if follow {
                "Отписаться"
            } else {
                "Подписаться"
            },
            if follow { accent(v) } else { WHITE },
            20.,
        ) {
            super::tracks::toggle_set(&mut self.s.follows, k)
        }
        let b = block(v, 24.);
        let meta_line = if self.real {
            let a = &self.cat.albums[self.cat.tracks[id].album];
            match a.year {
                Some(y) => format!("{} · {}", a.name, y),
                None => format!("{} · VK Музыка", a.name),
            }
        } else {
            format!(
                "{} · {} релизов в каталоге",
                GENRES[self.cat.tracks[id].genre],
                self.cat.albums.iter().filter(|a| a.artist == k).count()
            )
        };
        fit(v, b, &meta_line, 13., false, MUTED);
        let b = block(v, 52.);
        label(v, x, b.center().y, "Далее в очереди", 17., true, WHITE);
        if btn(
            v,
            b.right() - 17.,
            b.center().y,
            "list-music",
            "Открыть очередь",
            WHITE,
            18.,
        ) {
            self.panel = 1
        }
        let first = self.s.play.queue.index + 1;
        for i in first..(first + 4).min(self.s.play.queue.ids.len()) {
            let b = block(v, 56.);
            let qid = self.s.play.queue.ids[i];
            if self.small_track(v, b, qid) {
                self.s.play.queue.index = i;
                self.s.play.pos = 0.0;
                self.manual = false;
                self.lyric = usize::MAX;
                if self.real {
                    self.backend.set_resume(0.0);
                    self.backend.load_current(qid, &self.cat);
                } else {
                    self.seek_real(0.);
                    self.s.play.playing = true;
                }
            }
        }
        let b = block(v, 54.);
        label(v, x, b.center().y, "Похожие треки", 18., true, WHITE);
        for i in 1..=4 {
            let b = block(v, 56.);
            let next = self.related(id, i);
            if self.small_track(v, b, next) {
                self.mix(next, "Похожие треки")
            }
        }
    }
    pub(super) fn right_panel(&mut self, u: &mut Ui, r: Rect, big: bool) {
        let pane = if big { self.full_tab } else { self.last_panel };
        let y = r.top();
        let x = r.left();
        let w = r.width();
        if big {
            let sw = w / 4.;
            for (i, t) in ["Очередь", "Текст", "О треке", "Похожее"]
                .iter()
                .enumerate()
            {
                let b = rect(x + i as f32 * sw, y, sw, 42.);
                let a = hit(u, b);
                mid(
                    u,
                    b.center().x,
                    b.center().y,
                    t,
                    if sw < 92. { 12. } else { 14. },
                    true,
                    if pane == i + 1 || a.hovered() {
                        WHITE
                    } else {
                        glass(154)
                    },
                );
                if a.clicked() {
                    self.full_tab = i + 1;
                    self.manual = false;
                    self.lyric = usize::MAX
                }
            }
            fill(u, rect(x, y + 42., w, 1.), 0., glass(42));
            let at = glide(
                u.ctx(),
                Id::new("tab"),
                (pane - 1) as f32,
                self.duration(0.46),
            );
            fill(u, rect(x + at * sw, y + 41., sw, 2.), 0., WHITE)
        } else {
            let name = match pane {
                1 => "Очередь",
                2 => "Текст песни",
                3 => "О треке",
                7 => "Устройства",
                _ => &self.s.play.queue.source,
            };
            fit(u, rect(x, y, w - 106., 27.), name, 15., true, WHITE);
            if btn(
                u,
                r.right() - 86.,
                y + 14.,
                "info",
                "О треке",
                if pane == 3 { accent(u) } else { MUTED },
                17.,
            ) {
                self.panel = if pane == 3 { 6 } else { 3 }
            }
            if btn(u, r.right() - 52., y + 14., "ellipsis", "Ещё", MUTED, 18.) {
                self.popup(
                    Menu::Track(self.s.play.id()),
                    pos2(r.right() - 52., y + 32.),
                )
            }
            if btn(u, r.right() - 14., y + 14., "x", "Закрыть", MUTED, 19.) {
                self.close_panel()
            }
        }
        let r = r.with_min_y(y + if big { 58. } else { 44. });
        let transition = u.id().with("pane-transition");
        let (last, prev, at) = u.data_mut(|d| {
            let state = d.get_temp_mut_or_insert_with(transition, || (pane, pane, 0.0_f64));
            if state.0 != pane {
                *state = (pane, state.0, self.now);
            }
            *state
        });
        let t = ease((self.now - at) as f32 / self.duration(0.46));
        if last != prev && t < 1. {
            u.ctx().request_repaint();
            let mut old = child(u, r, ("panel", prev));
            old.disable();
            old.multiply_opacity(1. - t);
            self.pane_content(old, r, big, prev);
        }
        let r = if last != prev {
            r.translate(vec2(0., (1. - t) * 9.))
        } else {
            r
        };
        let mut v = child(u, r, ("panel", pane));
        if last != prev {
            v.multiply_opacity(t);
        }
        self.pane_content(v, r, big, pane);
    }
    fn pane_content(&mut self, mut v: Ui, r: Rect, big: bool, pane: usize) {
        let x = r.left();
        let id = self.s.play.id();
        match pane {
            5 | 6 => {
                ScrollArea::vertical()
                    .id_salt("playing")
                    .show(&mut v, |v| self.now_playing(v));
            }
            7 => {
                if self.real {
                    let b = block(&mut v, 48.);
                    label(
                        &mut v,
                        x,
                        b.center().y,
                        if cfg!(target_os = "linux") { "Системный вывод Linux" } else { "Системный вывод Windows" },
                        15.,
                        true,
                        WHITE,
                    );
                    let b = block(&mut v, 26.);
                    fit(
                        &mut v,
                        b,
                        if cfg!(target_os = "linux") { "Устройство воспроизведения выбирается в настройках звука системы" } else { "Устройство воспроизведения выбирается в параметрах звука Windows" },
                        12.5,
                        false,
                        MUTED,
                    );
                } else {
                    for (i, name) in ["Этот компьютер", "Наушники Егора", "Телефон"]
                        .iter()
                        .enumerate()
                    {
                        let b = block(&mut v, 50.);
                        if chip(
                            &mut v,
                            b,
                            ["laptop", "headphones", "smartphone"][i],
                            name,
                            CLEAR,
                            if self.device == i {
                                ACCENTS[self.s.settings.accent]
                            } else {
                                WHITE
                            },
                        ) {
                            self.device = i;
                            self.notify("Устройство выбрано • демо")
                        }
                    }
                }
            }
            1 => self.queue(&mut v, r),
            2 => self.lyrics(&mut v, r, big),
            3 => {
                let t = &self.cat.tracks[id];
                let album = t.album;
                let artist = t.artist;
                heading(&mut v, "О треке");
                let source_label = if self.real {
                    if t.source.is_some() {
                        "VK Музыка".to_string()
                    } else {
                        "—".to_string()
                    }
                } else {
                    GENRES[t.genre].into()
                };
                let labels = if self.real {
                    ["Артист", "Альбом", "Источник", "Длительность"]
                } else {
                    ["Артист", "Альбом", "Жанр", "Длительность"]
                };
                for (i, name) in [
                    self.cat.artist(id).to_string(),
                    self.cat.albums[album].name.clone(),
                    source_label,
                    time(t.length as f32),
                ]
                .iter()
                .enumerate()
                {
                    let rr = block(&mut v, 60.);
                    label(&v, x, rr.center().y, labels[i], 14., false, MUTED);
                    fit(
                        &v,
                        rr.shrink2(vec2(0., 5.)).with_min_x(x + 122.),
                        name,
                        16.,
                        true,
                        WHITE,
                    );
                    if i < 2 && hit(&mut v, rr).clicked() {
                        self.go(if i == 0 {
                            Page::Artist(artist)
                        } else {
                            Page::Album(album)
                        });
                        self.full = false;
                        self.panel = 0;
                    }
                }
            }
            _ => {
                ScrollArea::vertical().id_salt("similar").show(&mut v, |v| {
                    for i in 1..16 {
                        let k = self.related(id, i);
                        let r = block(v, 62.);
                        if self.small_track(v, r, k) {
                            self.mix(k, "Похожее")
                        }
                    }
                });
            }
        }
    }
    fn queue(&mut self, u: &mut Ui, r: Rect) {
        let id = self.s.play.id();
        let x = r.left();
        let end = r.right();
        let y = r.top();
        fit(
            u,
            rect(x, y, r.width() - 86., 30.),
            &self.s.play.queue.source,
            15.,
            true,
            WHITE,
        );
        if btn(
            u,
            end - 60.,
            y + 15.,
            "list-plus",
            "Сохранить очередь",
            WHITE,
            19.,
        ) {
            self.open_edit(None);
            self.edit.tracks = self.s.play.queue.ids.clone();
            self.edit.name = self.s.play.queue.source.clone();
        }
        if btn(
            u,
            end - 17.,
            y + 15.,
            "ellipsis",
            "Управление очередью",
            WHITE,
            19.,
        ) {
            self.popup(Menu::Queue, pos2(end - 120., y + 35.))
        }
        let mut chips = child(u, rect(x, y + 38., r.width(), 36.), "filter-queue");
        ScrollArea::horizontal().show(&mut chips, |v| {
            let mut left = v.next_widget_position().x;
            let start = left;
            for (i, name) in [
                "Все",
                "Знакомое",
                "Популярное",
                "Рекомендации",
                "Редкие треки",
            ]
            .iter()
            .enumerate()
            {
                let width = v
                    .painter()
                    .layout_no_wrap(name.to_string(), font(14., true), WHITE)
                    .size()
                    .x
                    + 20.;
                let sel = self.queue_filter == i;
                if chip(
                    v,
                    rect(left, y + 38., width, 30.),
                    "",
                    name,
                    if sel { WHITE } else { glass(28) },
                    if sel { BASE } else { WHITE },
                ) {
                    self.queue_filter = i
                }
                left += width + 6.;
            }
            v.allocate_space(vec2(left - start, 30.));
        });
        let active = rect(x, y + 81., r.width(), 56.);
        fill(u, active, 4., glass(21));
        if self.small_track(u, active, id) {
            self.toggle()
        }
        let current = self.s.play.queue.index;
        let n = self.s.play.queue.ids.len();
        let key = (self.queue_filter, current, n);
        if self.queue_filter != 0 && self.queue_cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let recent: std::collections::HashSet<_> = self.s.history.iter().copied().collect();
            let rows = (current + 1..n)
                .filter(|&i| {
                    let k = self.s.play.queue.ids[i];
                    match self.queue_filter {
                        1 => recent.contains(&k),
                        2 => k.is_multiple_of(4),
                        3 => !recent.contains(&k),
                        _ => k % 5 == 1,
                    }
                })
                .collect::<Vec<_>>();
            self.queue_cache = Some((key, Arc::new(rows)));
        }
        let indices = self
            .queue_cache
            .as_ref()
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default();
        let next_rows = if self.queue_filter == 0 {
            n.saturating_sub(current + 1)
        } else {
            indices.len()
        };
        let len = next_rows;
        let extra = if self.real { 0 } else { 6 };
        let mut v = child(u, r.with_min_y(y + 144.), "queue-scroll");
        ScrollArea::vertical()
            .id_salt(("queue", self.queue_filter))
            .show_rows(&mut v, 60., len + extra, |v, range| {
                for j in range {
                    let i = if j >= len {
                        n + j - len
                    } else if self.queue_filter == 0 {
                        current + j + 1
                    } else {
                        indices[j]
                    };
                    let r = block(v, 60.);
                    if i >= n {
                        if i == n {
                            label(v, x, r.center().y, "Рекомендации", 17., true, WHITE)
                        } else {
                            let k = (id + i - n) % COUNT;
                            if self.small_track(v, r, k) {
                                self.mix(k, "Рекомендации")
                            }
                        }
                        continue;
                    }
                    let Some(&k) = self.s.play.queue.ids.get(i) else {
                        continue;
                    };
                    let y = r.center().y;
                    let a = v
                        .interact(rect(x, y - 22., 23., 44.), v.id().with(i), Sense::drag())
                        .on_hover_cursor(CursorIcon::Grab);
                    if v.rect_contains_pointer(r) || a.dragged() {
                        icon(v, x + 9., y, 16., "grip-vertical", MUTED);
                    }
                    a.dnd_set_drag_payload(QueueDrag(i));
                    let b = v.interact(r, v.id().with(("drop", i)), Sense::hover());
                    if b.dnd_hover_payload::<QueueDrag>().is_some() {
                        line(v, r, 10., accent(v))
                    }
                    if let Some(from) = b.dnd_release_payload::<QueueDrag>() {
                        self.queue_cache = None;
                        self.s.play.reorder(from.0, i)
                    }
                    if self.small_track(v, r.with_min_x(x + 24.).with_max_x(end - 30.), k) {
                        self.s.play.queue.index = i;
                        self.s.play.pos = 0.0;
                        self.manual = false;
                        self.lyric = usize::MAX;
                        if self.real {
                            self.backend.set_resume(0.0);
                            self.backend.load_current(k, &self.cat);
                        } else {
                            self.seek_real(0.);
                            self.s.play.playing = true;
                        }
                    }
                    if v.rect_contains_pointer(r) && btn(v, end - 14., y, "x", "Убрать", DIM, 16.)
                    {
                        self.s.play.remove(i)
                    }
                }
            });
    }
    pub(super) fn set_mini(&mut self, c: &Context, m: usize) {
        if self.fs {
            self.toggle_fs(c)
        }
        if self.mini == 0 {
            self.was_max = c.input(|i| i.viewport().maximized.unwrap_or(false));
            c.send_viewport_cmd(ViewportCommand::Maximized(false));
        }
        self.mini = m;
        c.send_viewport_cmd(ViewportCommand::MinInnerSize(if m == 0 {
            vec2(900., 600.)
        } else {
            vec2(300., 90.)
        }));
        c.send_viewport_cmd(ViewportCommand::InnerSize(match m {
            1 => vec2(378., 110.),
            2 => Vec2::splat(340.),
            _ => Vec2::from(self.s.settings.size) / c.zoom_factor(),
        }));
        if m == 0 {
            self.pinned = false;
            c.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
            if self.was_max {
                c.send_viewport_cmd(ViewportCommand::Maximized(true));
            }
        }
    }
    pub(super) fn mini_player(&mut self, u: &mut Ui, r: Rect) {
        let square = self.mini == 2;
        let id = self.s.play.id();
        let w = r.width();
        let y = r.bottom() - 55.;
        window_drag(u, r, false);
        if square {
            self.cover(u, r, 0.);
            if u.ctx().pointer_hover_pos().is_none() {
                return;
            }
            fill(u, rect(0., y - 55., w, 110.), 0., black(188));
        } else {
            self.cover(u, center(50., y, 80.), 12.)
        }
        let x = if square { 17. } else { 104. };
        let rr = rect(x, y - 47., w - x - 114., 22.);
        fit(u, rr, &self.cat.tracks[id].title, 15., true, WHITE);
        fit(
            u,
            rr.translate(vec2(0., 21.)),
            self.cat.artist(id),
            13.,
            false,
            MUTED,
        );
        if btn(
            u,
            w - 84.,
            y - 30.,
            "pin",
            "Поверх окон",
            if self.pinned { accent(u) } else { WHITE },
            16.,
        ) {
            self.pinned = !self.pinned;
            u.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }))
        }
        if btn(u, w - 52., y - 30., "square", "Сменить вид", WHITE, 15.) {
            self.set_mini(u.ctx(), if square { 1 } else { 2 })
        }
        if btn(u, w - 20., y - 30., "maximize-2", "Вернуться", WHITE, 17.) {
            self.set_mini(u.ctx(), 0)
        }
        let cx = (x + w) / 2.;
        if play(u, cx, y + 15., 32., self.s.play.playing) {
            self.toggle()
        }
        if btn(u, cx - 47., y + 15., "skip-back", "Предыдущий", WHITE, 18.) {
            self.step(false)
        }
        if btn(
            u,
            cx + 47.,
            y + 15.,
            "skip-forward",
            "Следующий",
            WHITE,
            18.,
        ) {
            self.step(true)
        }
        let mut pos = self.s.play.pos;
        if slider(
            u,
            rect(x, y + 33., w - x - 14., 20.),
            &mut pos,
            self.cat.tracks[id].length as f32,
            true,
        ) {
            self.seek_real(pos)
        }
    }
}
