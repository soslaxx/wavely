use super::*;
use rand::seq::SliceRandom;
#[derive(Clone, Copy)]
struct Move(usize);
impl App {
    pub(super) fn page_name(&self, p: Page) -> String {
        match p {
            Page::Station(_) | Page::Genre(_) | Page::Pair(_) | Page::Friends => {
                self.discovery_name(p)
            }
            Page::Album(k) => self.cat.albums[k].name.clone(),
            Page::Artist(k) | Page::ArtistTracks(k) => self.cat.artists[k].name.clone(),
            Page::List(k) => self
                .s
                .playlists
                .get(k)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            Page::Shelf(i) => SHELVES[i].into(),
            _ => NAV
                .iter()
                .find(|x| x.0 == p)
                .map(|x| x.1)
                .unwrap_or_default()
                .into(),
        }
    }
    pub(super) fn ids_for(&self, p: Page) -> Vec<usize> {
        match p {
            Page::Station(_) | Page::Genre(_) | Page::Pair(_) | Page::Friends => {
                self.discover_ids(p)
            }
            Page::Tracks => self.s.ordered_library(),
            Page::Downloads => self
                .jobs
                .keys()
                .copied()
                .chain(self.s.downloads.iter().copied())
                .collect(),
            Page::History => self.s.history.clone(),
            Page::List(k) => self
                .s
                .playlists
                .get(k)
                .map(|p| p.tracks.clone())
                .unwrap_or_default(),
            Page::Album(k) => self
                .cat
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.album == k)
                .map(|x| x.0)
                .collect(),
            Page::Artist(k) | Page::ArtistTracks(k) => {
                let mut ordered = self.artist_songs(k);
                let mut seen: BTreeSet<_> = ordered.iter().copied().collect();
                ordered.extend(
                    self.cat
                        .tracks
                        .iter()
                        .enumerate()
                        .filter(|(i, t)| t.artist == k && seen.insert(*i))
                        .map(|x| x.0),
                );
                ordered
            }
            Page::Shelf(i) => self.shelf_ids(i),
            _ => vec![],
        }
    }
    pub(super) fn preview(&mut self, u: &mut Ui, ids: &[usize], rows: usize, source: &str) {
        if ids.is_empty() {
            empty(u, "Добавьте треки в медиатеку");
            return;
        }
        let cols = (u.available_width() / 338.).floor().clamp(1., 4.) as usize;
        let r = block(u, rows as f32 * 60.);
        if !u.is_rect_visible(r) {
            return;
        }
        let w = (r.width() + 16.) / cols as f32;
        for (i, &id) in ids.iter().enumerate().take(cols * rows) {
            let rr = rect(
                r.left() + (i / rows) as f32 * w,
                r.top() + (i % rows) as f32 * 60.,
                w - 16.,
                60.,
            );
            if self.small_track(u, rr, id) {
                if self.s.play.id() == id && self.s.play.queue.source == source {
                    self.toggle()
                } else {
                    let queue = if source == "Мои треки" {
                        self.s.ordered_library()
                    } else {
                        ids.to_vec()
                    };
                    self.start(queue, i, source)
                }
            }
        }
    }
    pub(super) fn small_track(&mut self, u: &mut Ui, r: Rect, id: usize) -> bool {
        let x = r.left();
        let y = r.center().y;
        let a = hit(u, r);
        let active = self.s.play.id() == id;
        if a.hovered() {
            fill(u, r, 10., glass(15))
        }
        let art = center(x + 28., y, 44.);
        self.images.draw(u, self.cat.cover(id), art, 4.);
        if active {
            self.eq(u, art)
        }
        let end = r.right();
        let save = r.width() >= 310.;
        let text = rect(
            x + 62.,
            y - 22.,
            r.width() - if save { 144. } else { 117. },
            22.,
        );
        fit(
            u,
            text,
            &self.cat.tracks[id].title,
            15.,
            true,
            if active { accent(u) } else { WHITE },
        );
        let artist = text.translate(vec2(0., 21.));
        fit(u, artist, self.cat.artist(id), 13., false, MUTED);
        let link = hit(u, artist);
        if link.clicked() {
            self.go(Page::Artist(self.cat.tracks[id].artist))
        }
        if save && u.rect_contains_pointer(r) {
            self.like(u, end - 52., y, id);
        }
        if !u.rect_contains_pointer(r) {
            mid(
                u,
                end - 24.,
                y,
                time(self.cat.tracks[id].length as f32),
                12.,
                false,
                MUTED,
            )
        }
        if link.secondary_clicked()
            || a.secondary_clicked()
            || u.rect_contains_pointer(r) && btn(u, end - 18., y, "ellipsis", "Ещё", MUTED, 19.)
        {
            self.popup(
                Menu::Track(id),
                u.ctx().pointer_hover_pos().unwrap_or(r.center()),
            );
        }
        a.clicked()
    }
    pub(super) fn eq(&self, u: &Ui, r: Rect) {
        if r.width() > 30. {
            fill(u, r, 4., black(108));
        }
        let p = r.center();
        let live = self.s.play.playing && self.motion();
        let strength = ease(u.ctx().animate_bool_with_time(
            Id::new("eq-live"),
            live,
            self.duration(0.4),
        ));
        if live && u.is_rect_visible(r) && u.input(|i| i.focused) {
            u.ctx().request_repaint();
        }
        let t = (self.now * self.animation_rate() as f64) as f32;
        for i in 0..4 {
            let phase = i as f32 * 1.73;
            let h = lerp(
                [8., 14., 11., 7.][i]
                    ..=(12. + 4.8 * (t * 5.1 + phase).sin() + 2.1 * (t * 3.2 - phase).cos()),
                strength,
            );
            fill(
                u,
                rect(p.x - 9. + 5. * i as f32, p.y - h / 2., 3., h),
                2.,
                if r.width() > 30. { WHITE } else { accent(u) },
            );
        }
    }
    pub(super) fn like(&mut self, u: &mut Ui, x: f32, y: f32, id: usize) {
        let liked = self.s.liked(id);
        let a = hit(u, center(x, y, 31.));
        let t = u.ctx().animate_bool_with_time(
            a.id.with(("liked", id)),
            liked,
            u.style().animation_time,
        );
        if a.hovered() {
            fill(u, a.rect, 16., glass(19))
        }
        icon(
            u,
            x,
            y,
            20. + 3. * (1. - (2. * t - 1.).abs()),
            if liked { "circle-check" } else { "circle-plus" },
            if liked { accent(u) } else { MUTED },
        );
        if a.vk_tip(if self.s.duplicate_likes.contains(&id) {
            "Несколько копий в моей музыке"
        } else if liked {
            "Удалить из моей музыки"
        } else {
            "В мою музыку"
        })
        .clicked()
        {
            self.save_track(id)
        }
    }
    fn filtered(&mut self, page: Page) -> Arc<Vec<usize>> {
        if self.filters.dirty || self.filters.page != page {
            let mut ids = self.ids_for(page);
            let f = &mut self.filters;
            let q = f.text.to_lowercase();
            let tracks = &self.cat.tracks;
            ids.retain(|i| {
                let t = &tracks[*i];
                (!matches!(page, Page::Tracks | Page::Station(_) | Page::Shelf(_))
                    || ((page != Page::Tracks || !f.downloaded || self.s.downloads.contains(i))
                        && (f.genre == 0 || t.genre == f.genre)))
                    && t.search.contains(q.trim())
            });
            {
                match f.sort {
                    1 => ids.sort_by_cached_key(|&i| tracks[i].title.to_lowercase()),
                    2 => ids.sort_by_key(|&i| self.cat.artist(i)),
                    3 => ids.sort_by_key(|&i| &self.cat.albums[tracks[i].album].name),
                    4 => ids.sort_by_key(|i| std::cmp::Reverse(self.s.liked_date(*i))),
                    5 => ids.sort_by_key(|&i| tracks[i].length),
                    _ => {}
                }
                if f.reverse {
                    ids.reverse()
                }
            }
            f.selected.retain(|i| self.s.library.contains(i));
            f.seconds = ids.iter().map(|&id| tracks[id].length).sum();
            f.cache = Arc::new(ids);
            f.dirty = false;
            f.page = page;
        }
        self.filters.cache.clone()
    }
    pub(super) fn table(&mut self, u: &mut Ui, page: Page) {
        if let Page::List(i) = page
            && i >= self.s.playlists.len()
        {
            self.go(Page::Lists);
            return;
        }
        if self.real && page == Page::Shelf(1) && !self.browse.loaded.contains_key("for-you") {
            let area = u.max_rect().shrink(24.);
            let mut v = child(u, area, "for-you-status");
            title(&mut v, "Для вас");
            self.section_rows(&mut v, "for-you".into());
            return;
        }
        let name = self.page_name(page);
        if self.filters.page != page {
            self.filters.text.clear();
            self.filters.sort = 0;
            self.filters.reverse = false;
        }
        let ids = self.filtered(page);
        let h = if self.s.settings.compact { 48. } else { 56. };
        let bounds = u.max_rect();
        let mut sticky = false;
        let mut reveal = 0.;
        let scroll = ScrollArea::vertical()
            .id_salt(("tracks", page))
            .auto_shrink([false, false]);
        let scroll = if let Some(offset) = self.review.as_ref().and_then(review::Review::scroll) {
            scroll.vertical_scroll_offset(offset)
        } else {
            scroll
        };
        let visible = scroll.show(u, |v| {
            let offset = bounds.top() - v.next_widget_position().y;
            if matches!(
                page,
                Page::Station(_)
                    | Page::Shelf(_)
                    | Page::List(_)
                    | Page::Album(_)
                    | Page::Artist(_)
            ) || page == Page::Tracks
            {
                self.collection_header(v, page, &name, &ids);
            } else {
                let b = block(v, 72.);
                label(v, b.left() + 24., b.center().y, &name, 30., true, WHITE);
            }
            let slot = block(v, 0.);
            let outer = v;
            let mut inner = child(
                outer,
                rect(slot.left() + 20., slot.top(), slot.width() - 40., 1e6),
                "table-inner",
            );
            inner.set_clip_rect(outer.clip_rect());
            let v = &mut inner;
            if !self.real && matches!(page, Page::Tracks | Page::Station(_) | Page::Shelf(_)) {
                let u = &mut *v;
                let r = block(u, 46.);
                let mut strip = child(u, r, "genres");
                ScrollArea::horizontal().show(&mut strip, |u| {
                    let mut x = u.next_widget_position().x;
                    let start = x;
                    for (i, g) in GENRES.iter().enumerate() {
                        let w = u
                            .painter()
                            .layout_no_wrap(g.to_string(), font(14., true), WHITE)
                            .size()
                            .x
                            + 27.;
                        let sel = self.filters.genre == i;
                        if chip(
                            u,
                            rect(x, r.top(), w, 30.),
                            "",
                            g,
                            if sel { WHITE } else { glass(21) },
                            if sel { BASE } else { WHITE },
                        ) {
                            self.filters.genre = i;
                            self.filters.dirty = true;
                        }
                        x += w + 5.;
                    }
                    u.allocate_space(vec2(x - start, 36.));
                });
            }
            let top = block(v, 35.);
            let x = top.left();
            let w = top.width();
            sticky = top.top() < bounds.top() + 48. && offset > 56.;
            reveal = ((offset - 100.) / 125.).clamp(0., 1.);
            if !sticky {
                Self::column_names(v, top)
            }
            if ids.is_empty() {
                empty(v, "Здесь пока нет треков — только звёзды и тишина");
            }
            {
                let from = 0;
                let to = ids.len();
                // Reserve the entire scroll extent but instantiate only rows intersecting the viewport.
                let all = block(v, (to - from) as f32 * h);
                let clip = v.clip_rect();
                let start = ((clip.top() - all.top()) / h).floor().max(0.) as usize;
                let end =
                    (((clip.bottom() - all.top()) / h).ceil().max(0.) as usize + 1).min(to - from);
                for n in start.saturating_sub(1)..end {
                    let i = n + from;
                    if let Some(test) = self.review.as_mut() {
                        test.observe_row(i);
                    }
                    let r = rect(x, all.top() + n as f32 * h, w, h);
                    let mut row = child(v, r, ("track", page, i));
                    self.row(&mut row, r, &ids, i, page);
                }
            }
            let height = v.min_rect().height();
            let _ = v;
            drop(inner);
            block(outer, height);
        });
        if sticky
            || reveal > 0.
                && matches!(
                    page,
                    Page::Tracks
                        | Page::Station(_)
                        | Page::Shelf(_)
                        | Page::Album(_)
                        | Page::Artist(_)
                        | Page::List(_)
                )
        {
            let bar = visible
                .inner_rect
                .with_max_y(bounds.top() + if sticky { 85. } else { 50. });
            let t = if sticky { 1. } else { reveal };
            let mut strip = child(u, bar, "sticky");
            strip.multiply_opacity(t);
            let u = &mut strip;
            if t > 0.8 {
                u.interact(bar, Id::new("block-sticky"), Sense::click());
            }
            fill(
                u,
                bar,
                0.,
                if page == Page::Tracks {
                    Color32::from_rgb(28, 27, 64)
                } else {
                    self.bg()
                },
            );
            let x = bar.left() + 40.;
            let y = bar.top() + 26.;
            if play(
                u,
                x,
                y,
                34.,
                self.s.play.playing && self.s.play.queue.source == name,
            ) {
                self.play_page(&ids, &name)
            }
            fit(
                u,
                rect(x + 30., y - 20., bar.width() - 200., 40.),
                &name,
                20.,
                true,
                WHITE,
            );
            if btn(u, bar.right() - 66., y, "search", "Поиск", WHITE, 19.) {
                self.focus = Some("local")
            }
            if btn(
                u,
                bar.right() - 26.,
                y,
                "arrow-down-up",
                "Сортировка",
                WHITE,
                19.,
            ) {
                self.popup(Menu::Sort, pos2(bar.right() - 180., y + 18.))
            }
            Self::column_names(
                u,
                rect(bar.left() + 20., bar.top() + 50., bar.width() - 40., 35.),
            );
        }
        if self.focus == Some("local")
            || !self.filters.text.is_empty()
            || u.memory(|m| m.has_focus(Id::new("local")))
        {
            let b = rect(bounds.right() - 400., bounds.top() + 6., 300., 38.);
            let before = self.filters.text.clone();
            let a = field(
                u,
                b,
                "local",
                &mut self.filters.text,
                "Поиск по трекам",
                true,
            );
            if self.focus == Some("local") {
                a.request_focus();
                self.focus = None
            }
            if before != self.filters.text {
                self.filters.dirty = true;
            }
        }
        if !self.filters.selected.is_empty() {
            let b = rect(bounds.center().x - 165., bounds.bottom() - 58., 330., 48.);
            fill(u, b, 8., CARD);
            label(
                u,
                b.left() + 14.,
                b.center().y,
                format!("Выбрано {}", self.filters.selected.len()),
                14.,
                true,
                WHITE,
            );
            if btn(
                u,
                b.right() - 100.,
                b.center().y,
                "list-plus",
                "В плейлист",
                WHITE,
                19.,
            ) {
                self.dialog = Some(Dialog::Add(*self.filters.selected.first().unwrap()))
            }
            if btn(
                u,
                b.right() - 60.,
                b.center().y,
                "trash-2",
                "Удалить",
                RED,
                18.,
            ) {
                if self.real {
                    self.selected_library()
                } else {
                    self.dialog = Some(Dialog::Confirm)
                }
            }
            if btn(
                u,
                b.right() - 20.,
                b.center().y,
                "x",
                "Снять выделение",
                MUTED,
                18.,
            ) {
                self.filters.selected.clear()
            }
        }
    }
    pub(super) fn play_page(&mut self, ids: &[usize], name: &str) {
        if self.s.play.queue.source == name && self.s.play.queue.ids == ids {
            self.toggle()
        } else {
            self.start(ids.to_vec(), 0, name)
        }
    }
    fn column_names(v: &Ui, top: Rect) {
        let y = top.center().y;
        let x = top.left();
        let w = top.width();
        label(v, x + 20., y, "#", 13., false, DIM);
        label(v, x + 108., y, "Название", 13., false, MUTED);
        if w > 685. {
            label(v, x + w * 0.43, y, "Альбом", 13., false, MUTED)
        }
        if w > 885. {
            label(
                v,
                top.right() - 330.,
                y,
                "Дата добавления",
                13.,
                false,
                MUTED,
            )
        }
        icon(v, top.right() - 28., y, 16., "clock-3", MUTED);
        fill(v, rect(x, top.bottom() - 1., w, 1.), 0., glass(18));
    }
    fn row(&mut self, u: &mut Ui, r: Rect, ids: &[usize], i: usize, page: Page) {
        let id = ids[i];
        let x = r.left();
        let w = r.width();
        let y = r.center().y;
        let end = r.right();
        let active = self.s.play.id() == id;
        let selected = self.filters.selected.contains(&id);
        let a = u
            .interact(r, u.id().with("row"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        if a.drag_started() {
            if matches!(page, Page::List(_)) {
                a.dnd_set_drag_payload(Move(i))
            } else {
                a.dnd_set_drag_payload(id)
            }
        }
        if a.dnd_hover_payload::<Move>().is_some() {
            line(u, r, 10., accent(u))
        }
        if let Some(from) = a.dnd_release_payload::<Move>()
            && let Page::List(k) = page
            && self.s.playlists[k].owned
            && self.filters.text.is_empty()
            && self.filters.sort == 0
            && !self.filters.reverse
        {
            let mut reordered = false;
            {
                let l = &mut self.s.playlists[k].tracks;
                if from.0 < l.len() && i < l.len() {
                    let t = l.remove(from.0);
                    l.insert(i, t);
                    self.filters.dirty = true;
                    reordered = true;
                }
            }
            if reordered
                && self.real
                && let Some(pl) = self.s.playlists.get(k).cloned()
                && pl.owned
                && let Some(pid) = pl.server_id
            {
                let keys: Vec<String> = pl
                    .tracks
                    .iter()
                    .filter_map(|&t| self.cat.vk_audio(t))
                    .map(|a| a.key())
                    .collect();
                self.backend.edit_playlist(
                    pid,
                    pl.owner_id.unwrap_or(self.active_account_id()),
                    pl.name.clone(),
                    pl.desc.clone(),
                    keys,
                );
            }
        }
        let hot = u.rect_contains_pointer(r);
        if selected || hot {
            fill(
                u,
                r.shrink(1.),
                4.,
                if selected {
                    accent(u).gamma_multiply(0.20)
                } else {
                    glass(15)
                },
            )
        }
        if self.filters.edit && page == Page::Tracks {
            icon(
                u,
                x + 24.,
                y,
                18.,
                if selected { "circle-check" } else { "square" },
                accent(u),
            )
        } else if hot {
            glyph(
                u,
                pos2(x + 24., y),
                15.,
                active && self.s.play.playing,
                WHITE,
            )
        } else if active {
            self.eq(u, center(x + 24., y, 23.))
        } else {
            mid(u, x + 24., y, (i + 1).to_string(), 13., false, DIM)
        }
        let art = center(x + 69., y, (r.height() - 10.).min(42.));
        self.images.draw(u, self.cat.cover(id), art, 4.);
        let t = &self.cat.tracks[id];
        let album = t.album;
        let artist = t.artist;
        let name = rect(
            x + 108.,
            y - 22.,
            if w > 685. { w * 0.43 - 124. } else { w - 298. },
            22.,
        );
        fit(
            u,
            name,
            &t.title,
            15.,
            true,
            if active { accent(u) } else { WHITE },
        );
        let sub = name.translate(vec2(0., 21.));
        let selecting = u.input(|i| i.modifiers.ctrl || i.modifiers.shift) || self.filters.edit;
        let mut secondary = a.secondary_clicked();
        if let Some(guest) = self.cat.albums[album]
            .guest(album)
            .filter(|_| id == album && matches!(page, Page::Album(_)))
        {
            fit(
                u,
                sub,
                &format!(
                    "{} · feat. {}",
                    self.cat.artist(id),
                    self.cat.artists[guest].name
                ),
                13.,
                false,
                MUTED,
            );
        } else {
            fit(u, sub, self.cat.artist(id), 13., false, MUTED);
        }
        mid(u, end - 28., y, time(t.length as f32), 13., false, MUTED);
        if w > 685. {
            let rr = rect(
                x + w * 0.43,
                y - 14.,
                w * 0.57 - if w > 885. { 346. } else { 199. },
                28.,
            );
            fit(u, rr, &self.cat.albums[album].name, 14., false, MUTED);
            if !selecting {
                let link = hit(u, rr);
                secondary |= link.secondary_clicked();
                if link.clicked() {
                    self.go(Page::Album(album))
                }
            }
        }
        if w > 885. {
            label(
                u,
                end - 330.,
                y,
                library_date(self.s.liked_date(id)),
                13.,
                false,
                MUTED,
            )
        }
        if !selecting {
            let link = hit(u, sub);
            secondary |= link.secondary_clicked();
            if link.clicked() {
                self.go(Page::Artist(artist))
            }
        }
        if hot {
            self.like(u, end - 145., y, id);
            self.download_button(u, end - 108., y, id);
            secondary |= btn(u, end - 72., y, "ellipsis", "Ещё", MUTED, 18.);
        }
        if secondary {
            self.popup(
                Menu::Track(id),
                u.ctx().pointer_hover_pos().unwrap_or(r.center()),
            );
        }
        if a.clicked() {
            let m = u.input(|i| i.modifiers);
            let f = &mut self.filters;
            if m.shift {
                let from = f.anchor.min(i);
                let to = f.anchor.max(i).min(ids.len() - 1);
                f.selected.extend(&ids[from..=to]);
            } else if m.ctrl || (f.edit && page == Page::Tracks) {
                if !f.selected.insert(id) {
                    f.selected.remove(&id);
                }
                f.anchor = i;
            } else {
                f.selected.clear();
                f.anchor = i;
                if active
                    && self.s.play.queue.source == self.page_name(page)
                    && self.s.play.queue.ids == ids
                {
                    self.toggle()
                } else {
                    self.start(ids.to_vec(), i, self.page_name(page))
                }
            }
        }
    }
    fn download_button(&mut self, u: &mut Ui, x: f32, y: f32, id: usize) {
        let saved = self.s.downloads.contains(&id);
        if let Some(t) = self.jobs.get(&id) {
            mid(
                u,
                x,
                y,
                format!("{}%", ((self.now - *t) / 2.6 * 100.) as i32),
                11.,
                true,
                accent(u),
            );
            if hit(u, center(x, y, 32.)).clicked() {
                self.jobs.remove(&id);
                self.filters.dirty = true;
            }
        } else if btn(
            u,
            x,
            y,
            if saved {
                "circle-arrow-down"
            } else {
                "arrow-down-to-line"
            },
            if saved {
                "Удалить загрузку"
            } else {
                "Скачать"
            },
            if saved { accent(u) } else { DIM },
            18.,
        ) {
            self.download(id)
        }
    }
    pub(super) fn collection_header(&mut self, u: &mut Ui, p: Page, name: &str, ids: &[usize]) {
        let (cover, kind, desc, saved, artist) = match p {
            Page::Artist(k) => (
                self.cat.artists[k].photo,
                "Артист",
                if self.real {
                    format!("{} треков в вашем каталоге", ids.len())
                } else {
                    format!("{} слушателей в месяц", count(1240500 + k * 4213))
                },
                self.s.follows.contains(&k),
                true,
            ),
            Page::Album(k) => {
                let a = &self.cat.albums[k];
                let kind = if self.real {
                    "Альбом"
                } else if k >= 84 {
                    "Шоу"
                } else if k >= 80 {
                    "Аудиокнига"
                } else {
                    "Альбом"
                };
                let sub = if self.real {
                    match a.year {
                        Some(y) => format!("{}   •   {}", self.cat.artists[a.artist].name, y),
                        None => self.cat.artists[a.artist].name.clone(),
                    }
                } else {
                    format!("{}   •   {}", self.cat.artists[a.artist].name, a.year(k))
                };
                (a.cover, kind, sub, self.s.saved_albums.contains(&k), false)
            }
            Page::List(k) => {
                let l = &self.s.playlists[k];
                let owner = if l.owned {
                    let n = self.s.user.name.trim();
                    if n.is_empty() { "Вы" } else { n }
                } else {
                    "VK Музыка"
                };
                let desc_line = if l.desc.trim().is_empty() {
                    owner.to_owned()
                } else {
                    format!("{owner}  ·  {}", l.desc)
                };
                (l.cover, "Плейлист", desc_line, l.owned, false)
            }
            Page::Station(_) | Page::Shelf(_) => (
                self.ids_for(p)
                    .first()
                    .map(|&id| self.cat.cover(id))
                    .unwrap_or_default(),
                "Плейлист",
                "VK Музыка  ·  Персональная подборка".into(),
                false,
                false,
            ),
            Page::Tracks => (
                0,
                "Плейлист",
                if self.s.user.name.trim().is_empty() {
                    "Мои треки".into()
                } else {
                    self.s.user.name.clone()
                },
                false,
                false,
            ),
            _ => return,
        };
        let tracks = p == Page::Tracks;
        let size = (u.available_width() * 0.22)
            .clamp(174., 232.)
            .min(u.clip_rect().height() * 0.33);
        let r = block(u, size + 56.);
        let color = if tracks {
            Color32::from_rgb(75, 58, 161)
        } else {
            tint(self.images.colors.get(&cover).unwrap_or(&DEFAULT)[0], 0.7)
        };
        gradient(u, r, color, color.gamma_multiply(0.52));
        if tracks {
            side_gradient(
                u,
                r,
                Color32::from_rgba_unmultiplied(35, 90, 248, 78),
                CLEAR,
            );
        }
        gradient(
            u,
            rect(r.left(), r.bottom(), r.width(), 210.),
            color.gamma_multiply(0.52),
            CLEAR,
        );
        let art = rect(r.left() + 24., r.bottom() - size - 24., size, size);
        if let Page::Station(k @ 0..=6) = p {
            self.station_art(u, art, k);
        } else if tracks {
            special(u, art, false)
        } else {
            self.images
                .draw(u, cover, art, if artist { size / 2. } else { 7. })
        }
        let x = art.right() + 22.;
        let width = r.right() - x - 16.;
        let bottom = art.bottom();
        let measure = u
            .painter()
            .layout_no_wrap(name.into(), font(80., true), WHITE)
            .size()
            .x;
        let fs = (78. * width / measure.max(1.)).clamp(26., size.min(232.) * 0.38);
        label(u, x, bottom - fs * 1.35 - 57., kind, 13., true, WHITE);
        fit(
            u,
            rect(x, bottom - fs * 1.35 - 37., width, fs * 1.35),
            name,
            fs,
            true,
            WHITE,
        );
        let shift = if tracks {
            self.images.draw(
                u,
                self.s.user.photo,
                center(x + 12., bottom - 14., 24.),
                12.,
            );
            32.
        } else {
            0.
        };
        let d = rect(x + shift, bottom - 28., width - shift, 28.);
        let overview = matches!(self.s.page, Page::Artist(_));
        let seconds = if overview {
            ids.iter().map(|&id| self.cat.tracks[id].length).sum()
        } else {
            self.filters.seconds
        };
        let meta = if let Page::List(k) = p
            && self.real
            && !self.s.playlists[k].loaded
        {
            format!("{}  ·  {}", desc, self.s.playlists[k].count_label())
        } else {
            format!(
                "{}  ·  {} треков  ·  {} ч {} мин",
                desc,
                count(ids.len()),
                seconds / 3600,
                seconds / 60 % 60
            )
        };
        fit(u, d, &meta, 13., true, glass(220));
        if let Page::Album(k) = p
            && hit(u, d).clicked()
        {
            self.go(Page::Artist(self.cat.albums[k].artist))
        }
        let b = block(u, 86.);
        let x = b.left() + 50.;
        let y = b.center().y;
        let a = hit(u, center(x, y, 52.));
        fill(
            u,
            a.rect,
            26.,
            if a.hovered() {
                accent(u).lerp_to_gamma(WHITE, 0.2)
            } else {
                accent(u)
            },
        );
        glyph(
            u,
            a.rect.center(),
            25.,
            self.s.play.playing && self.s.play.queue.source == name,
            BASE,
        );
        if a.vk_tip("Слушать").clicked() {
            self.play_page(ids, name)
        }
        if btn(u, x + 64., y, "shuffle", "Перемешать", WHITE, 20.) {
            let mut all = ids.to_vec();
            all.shuffle(&mut rand::rng());
            self.start(all, 0, name)
        }
        if !tracks
            && btn(
                u,
                x + 104.,
                y,
                if saved && matches!(p, Page::List(_)) {
                    "pencil"
                } else if saved {
                    "circle-check"
                } else {
                    "circle-plus"
                },
                if saved && matches!(p, Page::List(_)) {
                    "Редактировать"
                } else if artist {
                    if saved {
                        "Отписаться"
                    } else {
                        "Подписаться"
                    }
                } else {
                    "Добавить"
                },
                if saved { accent(u) } else { WHITE },
                21.,
            )
        {
            match p {
                Page::Station(_) | Page::Shelf(_) => {
                    self.open_edit(None);
                    self.edit.name = name.to_owned();
                    self.edit.cover = cover;
                    self.edit.tracks = ids.to_vec();
                }
                Page::Album(k) => toggle_set(&mut self.s.saved_albums, k),
                Page::Artist(k) => toggle_set(&mut self.s.follows, k),
                Page::List(k) => {
                    if saved {
                        self.open_edit(Some(k))
                    } else {
                        let mut l = self.s.playlists[k].clone();
                        if self.real {
                            if let Some((owner, id)) = l.owner_id.zip(l.server_id) {
                                self.backend.follow_playlist(owner, id, l.access_key);
                                self.notify("Сохраняем плейлист в VK");
                            }
                            return;
                        }
                        l.owned = true;
                        self.s.playlists.push(l);
                        self.notify("Плейлист добавлен")
                    }
                }
                _ => {}
            }
        }
        let action = if tracks { x + 104. } else { x + 144. };
        if btn(
            u,
            action,
            y,
            if artist { "radio" } else { "download" },
            if artist {
                "Микс по артисту"
            } else {
                "Скачать"
            },
            WHITE,
            19.,
        ) {
            if artist {
                if let Some(&id) = ids.first() {
                    self.mix(id, name)
                }
            } else {
                for &id in ids {
                    if !self.s.downloads.contains(&id) {
                        self.jobs.insert(id, self.now);
                    }
                }
                self.notify("Загружаем подборку")
            }
        }
        if btn(u, action + 40., y, "ellipsis", "Ещё", MUTED, 22.) {
            self.popup(
                if tracks {
                    Menu::Tools
                } else {
                    Menu::Collection(p)
                },
                pos2(action + 40., y + 20.),
            )
        }
        if btn(
            u,
            b.right() - 122.,
            y,
            "search",
            "Поиск по трекам",
            MUTED,
            19.,
        ) {
            if let Page::Artist(k) = self.s.page {
                self.go(Page::ArtistTracks(k));
            }
            self.focus = Some("local")
        }
        if overview {
            if let Page::Artist(k) = p
                && chip(
                    u,
                    rect(b.right() - 101., y - 17., 84., 34.),
                    "",
                    "Все треки",
                    glass(19),
                    WHITE,
                )
            {
                self.go(Page::ArtistTracks(k))
            }
            return;
        }
        if btn(
            u,
            b.right() - 80.,
            y,
            "arrow-down-up",
            "Сортировка",
            MUTED,
            20.,
        ) {
            self.popup(Menu::Sort, pos2(b.right() - 210., y + 18.))
        }
        if btn(
            u,
            b.right() - 38.,
            y,
            "rows-3",
            "Плотность списка",
            MUTED,
            20.,
        ) {
            self.s.settings.compact = !self.s.settings.compact
        }
    }
}
pub(super) fn toggle_set(set: &mut BTreeSet<usize>, k: usize) {
    if !set.remove(&k) {
        set.insert(k);
    }
}

fn library_date(timestamp: Option<i64>) -> String {
    let Some(value) = timestamp
        .filter(|&t| t > 0)
        .and_then(|t| ::time::OffsetDateTime::from_unix_timestamp(t).ok())
    else {
        return "—".into();
    };
    let local = ::time::UtcOffset::local_offset_at(value)
        .ok()
        .and_then(|offset| value.checked_to_offset(offset))
        .unwrap_or(value);
    format!(
        "{:02}.{:02}.{}",
        local.day(),
        local.month() as u8,
        local.year()
    )
}
#[test]
fn no_synthetic_dates() {
    for invalid in [None, Some(0), Some(-1), Some(i64::MAX)] {
        assert_eq!(library_date(invalid), "—");
    }
    assert!(library_date(Some(1797455624)).ends_with(".2026"));
}
