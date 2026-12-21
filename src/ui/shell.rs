use super::*;
use Page::*;
#[derive(Clone, Copy)]
struct Reorder(usize);
impl App {
    fn grip(u: &mut Ui, x: f32, h: f32, width: &mut f32, right: bool) {
        let a = u
            .interact(
                rect(x - 4., 56., 8., h),
                Id::new(("divider", right)),
                Sense::drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if a.hovered() || a.dragged() {
            fill(u, rect(x - 1., 60., 2., h - 8.), 1., glass(80))
        }
        if a.dragged() {
            let delta = a.drag_delta().x;
            *width = if right {
                (*width - delta).clamp(300., 380.)
            } else {
                (*width + delta).clamp(240., 300.)
            }
        }
    }
    pub(super) fn shell(&mut self, u: &mut Ui, r: Rect) {
        let c = u.ctx().clone();
        let (w, h) = (r.width(), r.height());
        let maximized = u.input(|i| i.viewport().maximized.unwrap_or(false));
        if !maximized && !self.fs && w >= 710. && h >= 470. {
            self.s.settings.size = [w * c.zoom_factor(), h * c.zoom_factor()];
        }
        let cfg = &self.s.settings;
        let nav = cfg.design.nav;
        let bar_h = cfg.design.bar;
        let hover = c.pointer_hover_pos().is_some_and(|p| {
            p.y > 56.
                && p.y < h - bar_h
                && p.x
                    < if self.prefs.nav_override {
                        cfg.left + 8.
                    } else {
                        80.
                    }
        });
        if hover && cfg.design.hover_open {
            let start = self.prefs.hovered.get_or_insert(self.now);
            self.prefs.nav_override = self.now - *start >= cfg.design.wait as f64 / 1000.;
            if !self.prefs.nav_override {
                c.request_repaint_after(Duration::from_millis(40))
            }
        } else {
            self.prefs.hovered = None;
            self.prefs.nav_override = false;
        }
        let wide = (!cfg.collapsed || self.prefs.nav_override)
            && nav != 3
            && (w >= 940. || !cfg.design.collapse && w >= 780.);
        let t = c.animate_bool_with_time(Id::new("sidebar"), wide, self.duration(0.36));
        let side = lerp(
            (if nav == 3 { 56. } else { 72. })..=cfg.left.clamp(220., 300.),
            t,
        )
        .round();
        let push = w >= 1280.;
        let open = self.panel != 0 && (push || self.panel != 5);
        let pt = c.animate_bool_with_time(Id::new("panel-slide"), open, self.duration(0.39));
        let pw = cfg.right.clamp(300., 380.).min((w - side - 712.).max(300.));
        let pw = if push {
            pw
        } else {
            cfg.right.clamp(300., 380.)
        };
        let rail = rect(8., 56., side, h - 56. - bar_h);
        let shift = if push { ((pw + 8.) * pt).round() } else { 0. };
        let area = rect(side + 16., 56., w - side - 24. - shift, rail.height());
        let shade = if cfg.theme == 1 || !cfg.dynamic {
            0.
        } else {
            cfg.tint.clamp(0., 0.12)
        };
        let theme = self.colors();
        let base = color(theme.rgb[2]);
        let surface = color(theme.rgb[1]);
        fill(u, rect(0., 0., w, 56.), 0., color(theme.rgb[3]));
        let hue = tint(self.palette[0], 1.);
        fill(u, rail, theme.radius, base.lerp_to_gamma(hue, shade));
        fill(u, area, theme.radius, self.bg());
        if nav == 0 {
            self.sidebar(&mut child(u, rail, "nav"))
        } else {
            let mut v = child(u, rail, "categories");
            let end = self.nav_categories(&mut v, nav);
            if nav == 2 {
                let b = rail.with_min_y(end);
                self.sidebar(&mut child(&mut v, b, "with-library"));
            }
        }
        self.top(&mut child(u, rect(0., 0., w, 56.), "top"), maximized);
        let area = if self.real && !self.browse.tabs.is_empty() {
            let mut strip = child(u, area.with_max_y(area.top() + 42.), "collection-tabs");
            ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(&mut strip, |v| {
                    let tabs = self.browse.tabs.clone();
                    let row = block(v, 36.);
                    v.set_min_width(tabs.len() as f32 * 182.);
                    for (i, p) in tabs.into_iter().enumerate() {
                        let b = rect(row.left() + 6. + 182. * i as f32, row.top() + 3., 176., 32.);
                        let a = hit(v, b.with_max_x(b.right() - 32.));
                        let selected = p == self.s.page;
                        fill(
                            v,
                            b,
                            9.,
                            if selected {
                                accent(v).gamma_multiply(0.18)
                            } else if a.hovered() {
                                CARD
                            } else {
                                glass(10)
                            },
                        );
                        fit(
                            v,
                            b.shrink2(vec2(10., 0.)).with_max_x(b.right() - 34.),
                            &self.page_name(p),
                            14.,
                            selected,
                            if selected { accent(v) } else { WHITE },
                        );
                        if a.clicked() {
                            self.go(p)
                        }
                        if btn(
                            v,
                            b.right() - 16.,
                            b.center().y,
                            "x",
                            "Закрыть вкладку",
                            MUTED,
                            14.,
                        ) || a.middle_clicked()
                        {
                            self.browse.tabs.retain(|&t| t != p);
                            if selected {
                                self.go(self
                                    .browse
                                    .tabs
                                    .get(i)
                                    .or_else(|| self.browse.tabs.last())
                                    .copied()
                                    .unwrap_or(Home))
                            }
                        }
                    }
                });
            area.with_min_y(area.top() + 42.)
        } else {
            area
        };
        let page = self.s.page;
        let table = matches!(
            page,
            Tracks
                | Downloads
                | History
                | Shelf(_)
                | Station(_)
                | Album(_)
                | List(_)
                | Artist(_)
                | ArtistTracks(_)
        ) && !(self.real && page != Shelf(1) && matches!(page, Shelf(_) | Station(_)));
        let pad = if table {
            0.
        } else if area.width() >= 800. {
            24.
        } else {
            16.
        };
        let entrance = ease((self.now - self.page_time) as f32 / self.duration(0.42));
        let mut v = child(u, area.translate(vec2(0., (1. - entrance) * 8.)), "main");
        v.set_clip_rect(area);
        if self.motion() {
            let fade = entrance;
            if fade < 1. {
                v.multiply_opacity(0.24 + 0.76 * fade);
                c.request_repaint();
            }
        }
        if page == Settings {
            self.settings(&mut v)
        } else if let Artist(k) = page {
            self.artist_home(&mut v, k)
        } else if let ArtistTracks(k) = page {
            self.table(&mut v, Artist(k))
        } else if table {
            self.table(&mut v, page)
        } else {
            ScrollArea::vertical()
                .id_salt(page)
                .auto_shrink([false, false])
                .show(&mut v, |v| {
                    if page != Home {
                        v.add_space(16.)
                    }
                    let start = v.next_widget_position();
                    let mut content = child(
                        v,
                        rect(start.x + pad, start.y, area.width() - 2. * pad, 1e6),
                        page,
                    );
                    content.set_clip_rect(area);
                    self.page(&mut content, page);
                    let height = content.min_rect().height();
                    block(v, height);
                    v.add_space(36.);
                });
        }
        if wide {
            Self::grip(
                u,
                rail.right() + 4.,
                area.height(),
                &mut self.s.settings.left,
                false,
            )
        }
        if open {
            self.last_panel = self.panel;
        }
        if pt > 0. {
            let panel = rect(w - (pw + 8.) * pt, 56., pw, area.height());
            if !push {
                fill(u, area, 7., black((pt * 125.) as u8));
                if hit(u, area.with_max_x(panel.left())).clicked() {
                    self.close_panel();
                }
            }
            let mut v = child(u, panel, "panel");
            v.interact(panel, Id::new("block-panel"), Sense::click_and_drag());
            fill(&v, panel, 7., surface.lerp_to_gamma(hue, shade));
            if !open {
                v.disable();
            }
            self.right_panel(&mut v, panel.shrink(16.), false);
            if open {
                Self::grip(
                    u,
                    panel.left() - 4.,
                    area.height(),
                    &mut self.s.settings.right,
                    true,
                );
            }
        }
        let bar = rect(0., h - bar_h, w, bar_h);
        // The animated side panels change the number of preceding widgets.
        // Keep transport button IDs stable from pointer press to release.
        let mut controls = u.new_child(
            UiBuilder::new()
                .id("main-player-bar")
                .max_rect(bar)
                .layout(Layout::top_down(Align::Min)),
        );
        controls.set_clip_rect(bar.intersect(u.clip_rect()));
        controls.spacing_mut().item_spacing = Vec2::ZERO;
        self.bottom(&mut controls, bar);
        if !maximized && !self.fs {
            resize(u, r)
        }
    }
    fn sidebar(&mut self, u: &mut Ui) {
        let r = u.max_rect();
        let d = self.s.settings.design.clone();
        let wide = r.width() >= 218.;
        let labels = ((r.width() - 110.) / 125.).clamp(0., 1.);
        let x = r.left() + 36.;
        let y = r.top() + 28.;
        if btn(
            u,
            x,
            y,
            "library-big",
            "Моя музыка • раскрыть или свернуть",
            WHITE,
            24.,
        ) {
            if u.ctx().content_rect().width() < 940. {
                self.go(Music)
            } else {
                self.s.settings.collapsed = !self.s.settings.collapsed;
            }
        }
        let mut top = y + 28.;
        if wide {
            label(u, x + 24., y, "Моя музыка", 15., true, WHITE);
            if hit(u, rect(x + 21., y - 17., 100., 34.)).clicked() {
                self.go(Music)
            }
            if btn(
                u,
                r.right() - 22.,
                y,
                "panel-left-close",
                "Свернуть",
                MUTED,
                18.,
            ) {
                self.s.settings.collapsed = true;
            }
            for (i, (ic, t, p)) in [
                ("library", "Все", Music),
                ("list-music", "Плейлисты", Lists),
                ("disc-3", "Альбомы", Albums),
                ("mic-vocal", "Артисты", Artists),
                ("download", "Скачанное", Downloads),
                ("history", "История", History),
            ]
            .iter()
            .enumerate()
            {
                let cx = r.left() + (i as f32 + 0.5) * r.width() / 6.;
                if btn(
                    u,
                    cx,
                    top + 14.,
                    ic,
                    t,
                    if self.lib_filter == i {
                        accent(u)
                    } else {
                        MUTED
                    },
                    18.,
                ) {
                    self.lib_filter = i;
                    self.go(*p)
                }
            }
            top += 40.;
            field(
                u,
                rect(r.left() + 12., top, r.width() - 60., 34.),
                "library",
                &mut self.lib_search,
                "В медиатеке",
                true,
            );
            if btn(
                u,
                r.right() - 24.,
                top + 17.,
                "arrow-down-up",
                "По названию / свой порядок",
                if self.lib_sort { accent(u) } else { MUTED },
                18.,
            ) {
                self.lib_sort = !self.lib_sort
            }
            top += 44.;
        } else {
            top += 38.;
        }
        if btn(
            u,
            if wide { r.right() - 58. } else { x },
            if wide { y } else { y + 44. },
            "plus",
            "Создать плейлист",
            MUTED,
            22.,
        ) {
            self.open_edit(None)
        }
        let mut items = if d.first {
            vec![Tracks, Music]
        } else {
            vec![Music]
        };
        items.push(Explore);
        let mut lists: Vec<_> = (0..self.s.playlists.len())
            .filter(|&k| self.s.playlists[k].owned)
            .collect();
        let prefs = &self.s.settings;
        lists.sort_by_key(|k| {
            (
                d.pinned && !prefs.pins.contains(k),
                prefs
                    .order
                    .iter()
                    .position(|v| v == k)
                    .unwrap_or(usize::MAX),
            )
        });
        items.extend(lists.iter().copied().map(List));
        if !d.first {
            items.push(Tracks);
        }
        items.extend(self.s.saved_albums.iter().copied().map(Album));
        items.extend(self.s.follows.iter().copied().map(Artist));
        if wide {
            let query = self.lib_search.to_lowercase();
            match self.lib_filter {
                4 => items = vec![Downloads],
                5 => items = vec![History],
                _ => {}
            }
            items.retain(|p|match self.lib_filter{1=>matches!(p,List(_)),2=>matches!(p,Album(_)),3=>matches!(p,Artist(_)),_=>true}&&self.page_name(*p).to_lowercase().contains(&query));
            if self.lib_sort {
                items.sort_by_key(|p| self.page_name(*p).to_lowercase())
            }
        }
        let mut body = child(
            u,
            rect(r.left(), top, r.width(), r.bottom() - top),
            "covers",
        );
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(&mut body, d.cover + d.gap, items.len(), |v, range| {
                for i in range {
                    let page = items[i];
                    let row = block(v, d.cover + d.gap);
                    let y = row.center().y;
                    let art = center(x, y, d.cover);
                    let a = v
                        .interact(row, v.id().with(page), Sense::click_and_drag())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if a.hovered() || a.contains_pointer() || self.s.page == page {
                        fill(v, row.shrink(3.), 5., glass(15))
                    }
                    if self.s.page == page {
                        fill(v, rect(row.left(), y - 14., 3., 28.), 1., accent(v))
                    }
                    let name = if page == Music {
                        "Сохранённое".into()
                    } else {
                        self.page_name(page)
                    };
                    let sub = match page {
                        Explore => {
                            fill(v, art, 7., accent(v).gamma_multiply(0.15));
                            icon(v, x, y, d.cover * 0.54, "compass", accent(v));
                            "Каталог VK Музыки".into()
                        }
                        Tracks | Music => {
                            special(v, art, page == Music);
                            if page == Tracks {
                                format!("Плейлист · {} треков", count(self.s.library.len()))
                            } else {
                                "Моя музыка".into()
                            }
                        }
                        List(k) => {
                            if k == 0
                                && let Some(test) = self.review.as_mut()
                            {
                                test.playlist_center = art.center();
                            }
                            let l = &self.s.playlists[k];
                            self.images.draw(v, l.cover, art, 4.);
                            let pinned = self.s.settings.pins.contains(&k);
                            if pinned {
                                fill(v, center(x + 15., y + 15., 18.), 4., black(210));
                                icon(v, x + 15., y + 15., 14., "pin", accent(v))
                            }
                            if a.drag_started() {
                                a.dnd_set_drag_payload(Reorder(k));
                            }
                            if let Some(from) = a.dnd_release_payload::<Reorder>()
                                && let Some(src) = lists.iter().position(|v| *v == from.0)
                                && let Some(dst) = lists.iter().position(|v| *v == k)
                            {
                                let moved = lists.remove(src);
                                lists.insert(dst, moved);
                                self.s.settings.order = lists.clone();
                                if pinned {
                                    self.s.settings.pins.insert(moved);
                                } else {
                                    self.s.settings.pins.remove(&moved);
                                }
                            }
                            let desc = l.count_label();
                            if let Some(id) = a.dnd_release_payload::<usize>() {
                                self.add_to(k, *id)
                            }
                            desc
                        }
                        Album(k) => {
                            let album = &self.cat.albums[k];
                            self.images.draw(v, album.cover, art, 4.);
                            format!("Альбом · {}", self.cat.artists[album.artist].name)
                        }
                        Artist(k) => {
                            self.images.draw(
                                v,
                                self.cat.artists[k].photo,
                                art,
                                if d.round { d.cover / 2. } else { 4. },
                            );
                            "Артист".into()
                        }
                        _ => {
                            icon(
                                v,
                                x,
                                y,
                                24.,
                                if page == Downloads {
                                    "download"
                                } else {
                                    "history"
                                },
                                WHITE,
                            );
                            "Библиотека".into()
                        }
                    };
                    if d.indicator && self.s.play.playing && self.s.play.queue.source == name {
                        self.eq(v, art);
                    }
                    if labels > 0. && d.labels {
                        let space =
                            (r.width() - if a.contains_pointer() { 110. } else { 84. }).max(1.);
                        fit(
                            v,
                            rect(x + 36., y - if d.counts { 21. } else { 11. }, space, 22.),
                            &name,
                            14.,
                            true,
                            WHITE.gamma_multiply(labels),
                        );
                        fit(
                            v,
                            rect(x + 36., y + 1., space, 20.),
                            if d.counts { &sub } else { "" },
                            12.,
                            false,
                            MUTED.gamma_multiply(labels),
                        )
                    }
                    if a.clicked() {
                        self.go(page)
                    }
                    if matches!(page, List(_) | Album(_) | Artist(_))
                        && (a.secondary_clicked()
                            || wide
                                && a.contains_pointer()
                                && btn(v, row.right() - 20., y, "ellipsis", "Ещё", WHITE, 17.))
                    {
                        self.popup(Menu::Collection(page), pos2(row.right() - 8., y))
                    }
                    if !wide || !d.labels {
                        tip(&a, format!("{name}  ·  {sub}"));
                    }
                }
            });
    }
    fn top(&mut self, u: &mut Ui, maximized: bool) {
        let r = u.max_rect();
        let w = r.width();
        let y = 28.;
        let c = u.ctx().clone();
        if btn(u, 25., y, "ellipsis", "Меню VK Музыки", WHITE, 22.) {
            self.popup(Menu::Nav, pos2(8., 49.))
        }
        let x = 32.;
        if btn(
            u,
            x + 32.,
            y,
            "chevron-left",
            "Назад",
            if self.back.is_empty() { DIM } else { WHITE },
            22.,
        ) {
            self.navigate(true)
        }
        if btn(
            u,
            x + 70.,
            y,
            "chevron-right",
            "Вперёд",
            if self.forward.is_empty() { DIM } else { WHITE },
            22.,
        ) {
            self.navigate(false);
        }
        let profile = w - 166.;
        let sw = (w - 560.).clamp(190., 468.);
        let search = rect((w - sw) * 0.5, 8., sw, 40.);
        let home = search.left() - 32.;
        fill(u, center(home, y, 42.), 21., CARD);
        if btn(
            u,
            home,
            y,
            "house",
            "Главная",
            if self.s.page == Home { WHITE } else { MUTED },
            22.,
        ) {
            self.go(Home)
        }
        let a = field(
            u,
            search,
            "global",
            &mut self.s.query,
            "Что хотите послушать?",
            true,
        );
        if self.focus == Some("global") {
            a.request_focus();
            self.focus = None;
        }
        if self.s.query.is_empty()
            && btn(
                u,
                search.right() - 24.,
                y,
                "compass",
                "Обзор",
                if self.s.page == Explore { WHITE } else { MUTED },
                20.,
            )
        {
            self.go(Explore);
        } else if a.gained_focus() || a.changed() || a.clicked() {
            self.go(Search)
        }
        window_drag(u, rect(129., 3., home - 154., 50.), true);
        window_drag(
            u,
            rect(
                search.right() + 3.,
                3.,
                (profile - 22. - search.right()).max(0.),
                50.,
            ),
            true,
        );
        self.images
            .draw(u, self.s.user.photo, center(profile, y, 32.), 16.);
        if hit(u, center(profile, y, 36.))
            .vk_tip(&self.s.user.name)
            .clicked()
        {
            self.popup(Menu::Profile, pos2(profile, 50.))
        }
        fill(u, rect(w - 137., 22., 1., 24.), 0., glass(26));
        if btn(u, w - 110., y, "minus", "Свернуть", MUTED, 17.) {
            c.send_viewport_cmd(ViewportCommand::Minimized(true))
        }
        if btn(
            u,
            w - 68.,
            y,
            if maximized { "copy" } else { "square" },
            "Развернуть",
            MUTED,
            15.,
        ) {
            c.send_viewport_cmd(ViewportCommand::Maximized(!maximized))
        }
        if btn(u, w - 26., y, "x", "Закрыть", MUTED, 19.) {
            c.send_viewport_cmd(ViewportCommand::Close)
        }
    }
    pub(super) fn keys(&mut self, c: &Context) {
        let key = |k| c.input(|i| i.key_pressed(k));
        if self.menu.is_some() {
            return;
        }
        if self.dialog.is_none() && c.input(|i| i.modifiers.ctrl) {
            let zoom = self.s.settings.design.zoom;
            if key(Key::Plus) || key(Key::Equals) {
                self.s.settings.design.zoom = (zoom + 1).min(7);
                return;
            }
            if key(Key::Minus) {
                self.s.settings.design.zoom = zoom.saturating_sub(1);
                return;
            }
            if key(Key::Num0) {
                self.s.settings.design.zoom = 2;
                return;
            }
        }
        if key(Key::Escape) {
            if self.home_edit && self.s.page == Home {
                self.home_edit = false;
                return;
            }
            if self.s.page == Settings && !self.prefs.query.is_empty() {
                self.prefs.query.clear();
                return;
            }
            if self.binding.take().is_some()
                || self.menu.take().is_some()
                || self.dialog.take().is_some()
            {
                return;
            }
            if self.mini > 0 {
                self.set_mini(c, 0)
            } else if self.full {
                self.full = false
            } else if self.fs {
                self.toggle_fs(c)
            } else if matches!(self.s.page, Page::Search | Page::Settings) {
                self.navigate(true)
            } else if self.panel > 0 {
                self.close_panel()
            } else {
                self.filters.selected.clear();
                self.filters.edit = false
            }
            c.memory_mut(|m| m.stop_text_input());
            return;
        }
        let event = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = e
                {
                    Some(format!(
                        "{}{}{}{}",
                        if modifiers.ctrl { "Ctrl+" } else { "" },
                        if modifiers.alt { "Alt+" } else { "" },
                        if modifiers.shift { "Shift+" } else { "" },
                        match key {
                            Key::ArrowLeft => "Left",
                            Key::ArrowRight => "Right",
                            Key::ArrowDown => "Down",
                            Key::ArrowUp => "Up",
                            _ => key.name(),
                        }
                    ))
                } else {
                    None
                }
            })
        });
        if let Some(i) = self.binding {
            if let Some(k) = event {
                if self
                    .s
                    .settings
                    .keys
                    .iter()
                    .enumerate()
                    .any(|(j, x)| i != j && x == &k)
                {
                    self.notify("Сочетание уже занято")
                } else {
                    self.s.settings.keys[i] = k;
                    self.binding = None;
                }
            }
            return;
        }
        if self.dialog.is_some() || self.menu.is_some() {
            return;
        }
        if c.input(|i| i.pointer.button_clicked(PointerButton::Extra1)) {
            self.navigate(true)
        }
        if c.input(|i| i.pointer.button_clicked(PointerButton::Extra2)) {
            self.navigate(false)
        }
        let Some(k) = event else { return };
        let Some(i) = self.s.settings.keys.iter().position(|x| *x == k) else {
            return;
        };
        if c.wants_keyboard_input() && ![1, 2, 14].contains(&i) {
            return;
        }
        if c.memory(|m| {
            ["global", "local", "library", "name", "desc"]
                .iter()
                .any(|key| m.has_focus(Id::new(key)))
        }) && ![1, 2, 14].contains(&i)
        {
            return;
        }
        if self.mini != 0 && matches!(i, 1 | 2 | 11 | 12 | 13 | 14) {
            self.set_mini(c, 0)
        }
        match i {
            0 => self.toggle(),
            1 => {
                self.full = false;
                self.go(Page::Search);
                self.focus = Some("global")
            }
            2 => {
                self.full = false;
                if let Page::Artist(k) = self.s.page {
                    self.go(Page::ArtistTracks(k));
                }
                if !matches!(
                    self.s.page,
                    Page::Tracks
                        | Page::Downloads
                        | Page::List(_)
                        | Page::Album(_)
                        | Page::Artist(_)
                        | Page::ArtistTracks(_)
                ) {
                    self.go(Page::Tracks)
                }
                self.focus = Some("local")
            }
            3 | 4 => self.step(i == 3),
            5 | 6 => {
                let pos = (self.s.play.pos + if i == 5 { 5. } else { -5. })
                    .min(self.cat.tracks[self.s.play.id()].length as f32);
                self.seek_real(pos)
            }
            7 | 8 => {
                self.s.play.volume =
                    (self.s.play.volume + if i == 7 { 0.05 } else { -0.05 }).clamp(0., 1.);
                self.s.play.muted = false
            }
            9 => self.s.play.muted = !self.s.play.muted,
            10 => self.save_track(self.s.play.id()),
            11 => self.open_edit(None),
            12 | 13 => self.navigate(i == 12),
            14 => self.toggle_fs(c),
            _ => {}
        }
    }
}
pub(super) fn window_drag(u: &mut Ui, r: Rect, double: bool) {
    let a = u.interact(
        r,
        u.next_auto_id().with(("drag", r.left().round() as i32)),
        Sense::click_and_drag(),
    );
    if a.drag_started() {
        u.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
    }
    if double && a.double_clicked() {
        u.ctx().send_viewport_cmd(ViewportCommand::Maximized(
            !u.input(|i| i.viewport().maximized.unwrap_or(false)),
        ))
    }
}
fn resize(u: &Ui, r: Rect) {
    use ResizeDirection::*;
    let Some(p) = u.ctx().pointer_hover_pos() else {
        return;
    };
    let (x, y) = (p.x, p.y);
    let (w, h) = (r.width(), r.height());
    let dir = match (x < 6., x > w - 6., y < 6., y > h - 6.) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => SouthWest,
        (_, true, true, _) => NorthEast,
        (_, true, _, true) => SouthEast,
        (true, ..) => West,
        (_, true, ..) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return,
    };
    u.ctx().set_cursor_icon(match dir {
        West | East => CursorIcon::ResizeHorizontal,
        South | North => CursorIcon::ResizeVertical,
        NorthWest | SouthEast => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    });
    if u.input(|i| i.pointer.primary_pressed()) {
        u.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir))
    }
}
