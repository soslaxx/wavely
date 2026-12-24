use super::*;
use Page::*;

// Each section owns a separate horizontal scroll position within the artist's page.
fn strip(
    u: &mut Ui,
    title: &str,
    n: usize,
    width: f32,
    height: f32,
    mut draw: impl FnMut(&mut Ui, usize, Rect),
) {
    if n == 0 {
        return;
    }
    let head = block(u, 60.);
    let body = block(u, height + 12.);
    if !u.is_rect_visible(head.union(body)) {
        return;
    }
    let y = head.center().y;
    label(u, head.left(), y, title, 22., true, WHITE);
    let pitch = width + 16.;
    let total = pitch * n as f32 - 16.;
    let mut delta = 0.;
    if total > body.width() + 0.5 {
        let step = (body.width() / pitch).floor().max(1.) * pitch;
        if btn(
            u,
            head.right() - 56.,
            y,
            "chevron-left",
            "Назад",
            MUTED,
            18.,
        ) {
            delta = step
        }
        if btn(
            u,
            head.right() - 17.,
            y,
            "chevron-right",
            "Дальше",
            WHITE,
            18.,
        ) {
            delta = -step
        }
    }
    let mut view = child(u, body, title);
    ScrollArea::horizontal()
        .id_salt(title)
        .auto_shrink([false, false])
        .show(&mut view, |v| {
            if delta != 0. {
                v.scroll_with_delta(vec2(delta, 0.))
            }
            let (_, area) = v.allocate_space(vec2(total, height));
            for j in 0..n {
                let r = rect(area.left() + j as f32 * pitch, area.top(), width, height);
                if v.is_rect_visible(r) {
                    draw(&mut child(v, r, j), j, r)
                }
            }
        });
}

fn popular(cat: &Catalog, ids: &[usize]) -> Vec<usize> {
    // Keep different versions of the same song out of the first three rows.
    let mut seen = BTreeSet::new();
    ids.iter()
        .copied()
        .filter(|&id| seen.insert(cat.tracks[id].title.split(" (").next().unwrap()))
        .take(18)
        .collect()
}
fn playlists(cat: &Catalog, s: &Saved, k: usize) -> Vec<Page> {
    s.playlists
        .iter()
        .enumerate()
        .filter(|(_, l)| l.tracks.iter().any(|&id| cat.tracks[id].artist == k))
        .map(|(i, _)| List(i))
        .collect()
}

impl App {
    pub(super) fn artist_home(&mut self, u: &mut Ui, k: usize) {
        if self.cat.real
            || self
                .review
                .as_ref()
                .is_some_and(review::Review::artist_preview)
        {
            self.artist_home_real(u, k);
            return;
        }
        let page = Artist(k);
        let ids = self.ids_for(page);
        let name = self.cat.artists[k].name.clone();
        let mut scroll = ScrollArea::vertical()
            .id_salt(page)
            .auto_shrink([false, false]);
        if let Some(y) = self.review.as_ref().and_then(review::Review::scroll) {
            scroll = scroll.vertical_scroll_offset(y)
        }
        scroll.show(u, |outer| {
            self.collection_header(outer, page, &name, &ids);
            let start = outer.next_widget_position();
            let mut inner = child(
                outer,
                rect(
                    start.x + 24.,
                    start.y,
                    outer.available_width() - 48.,
                    10000.,
                ),
                page,
            );
            self.artist_sections(&mut inner, k, &ids);
            block(outer, inner.min_rect().height() + 28.);
        });
    }
    fn artist_sections(&mut self, u: &mut Ui, k: usize, ids: &[usize]) {
        let name = self.cat.artists[k].name.clone();
        let photo = self.cat.artists[k].photo;
        let w = u.available_width();
        let top = popular(&self.cat, ids);
        let columns = ((w + 16.) / 290.).floor().clamp(1., 6.);
        let width = (w + 16.) / columns - 16.;
        strip(
            u,
            "Популярное",
            top.len().div_ceil(3),
            width,
            180.,
            |v, j, r| {
                for i in j * 3..(j * 3 + 3).min(top.len()) {
                    let row = rect(r.left(), r.top() + 60. * (i % 3) as f32, r.width(), 58.);
                    if self.small_track(v, row, top[i]) {
                        self.start(top.clone(), i, format!("Популярное · {name}"))
                    }
                }
            },
        );
        let mut albums = Vec::new();
        let mut guest = Vec::new();
        for (i, a) in self.cat.albums.iter().enumerate() {
            if a.artist == k {
                albums.push(i)
            }
            if a.guest(i) == Some(k) {
                guest.push(Album(i))
            }
        }
        albums.sort_by_key(|&i| std::cmp::Reverse(self.cat.albums[i].year(i)));
        guest.sort_by_key(|p| match *p {
            Album(i) => std::cmp::Reverse(self.cat.albums[i].year(i)),
            _ => unreachable!(),
        });
        if let Some(&first) = albums.first() {
            heading(u, "Последний релиз");
            let r = block(u, 102.);
            let a = &self.cat.albums[first];
            let response = hit(u, r);
            let t = hover(u, &response);
            let hue = tint(
                self.images.colors.get(&a.cover).unwrap_or(&DEFAULT)[0],
                0.55,
            );
            fill(u, r, 12., hue.lerp_to_gamma(self.bg(), 0.42 - 0.18 * t));
            self.images
                .draw(u, a.cover, center(r.left() + 51., r.center().y, 82.), 7.);
            let text = rect(r.left() + 110., r.top() + 21., w - 192., 32.);
            fit(u, text, &a.name, 22., true, WHITE);
            fit(
                u,
                text.translate(vec2(0., 29.)),
                &format!("{}  ·  {}", a.year(first), name),
                14.,
                false,
                glass(195),
            );
            let playing = self.s.play.playing && self.s.play.queue.source == a.name;
            if response.clicked() {
                self.go(Album(first))
            }
            if response.secondary_clicked() {
                self.popup(
                    Menu::Collection(Album(first)),
                    response.hover_pos().unwrap_or(r.center()),
                )
            }
            if play(u, r.right() - 40., r.center().y, 44., playing) {
                self.play_page(&self.ids_for(Album(first)), &self.page_name(Album(first)))
            }
        }
        let items = albums.iter().copied().map(Album).collect::<Vec<_>>();
        self.artist_cards(u, "Релизы", &items);
        self.artist_cards(u, "Участие в релизах", &guest);
        heading(u, "Об артисте");
        let bio = block(u, 190.);
        let mut genres = [0usize; GENRES.len()];
        for &id in ids {
            genres[self.cat.tracks[id].genre] += 1
        }
        if u.is_rect_visible(bio) {
            let bw = (w * 0.43).min(410.);
            fill(u, bio, 12., CARD);
            self.images
                .draw(u, photo, bio.with_min_x(bio.right() - bw), 12.);
            let edge = bio.right() - bw;
            side_gradient(
                u,
                rect(edge - 1., bio.top(), bw * 0.75, bio.height()),
                CARD,
                CLEAR,
            );
            let x = bio.left() + 24.;
            let text = rect(x, bio.top() + 24., w - bw - 28., 39.);
            fit(u, text, &name, 28., true, WHITE);
            let mut order: Vec<_> = (1..GENRES.len()).collect();
            order.sort_by_key(|&i| std::cmp::Reverse(genres[i]));
            let tags = order
                .iter()
                .take(3)
                .map(|&i| GENRES[i])
                .collect::<Vec<_>>()
                .join("  ·  ");
            fit(u, text.translate(vec2(0., 37.)), &tags, 15., false, MUTED);
            fit(
                u,
                text.translate(vec2(0., 65.)),
                &format!(
                    "В медиатеке  ·  {} из {}",
                    ids.iter().filter(|id| self.s.library.contains(id)).count(),
                    ids.len()
                ),
                14.,
                false,
                MUTED,
            );
            let followed = self.s.follows.contains(&k);
            if chip(
                u,
                rect(x, bio.bottom() - 54., 150., 34.),
                if followed { "check" } else { "plus" },
                if followed {
                    "Вы подписаны"
                } else {
                    "Подписаться"
                },
                glass(22),
                WHITE,
            ) {
                super::tracks::toggle_set(&mut self.s.follows, k)
            }
        }
        self.artist_cards(
            u,
            "Встречается в плейлистах",
            &playlists(&self.cat, &self.s, k),
        );
        heading(u, "Официальные страницы");
        // No verified links in the offline catalog. Show the destination before opening VK.
        let row = block(u, 68.);
        let width = ((w - 12.) / 2.).min(344.);
        for (i, (kind, caption)) in [("communities", "Сообщества"), ("people", "Люди")]
            .iter()
            .enumerate()
        {
            let r = rect(row.left() + i as f32 * (width + 12.), row.top(), width, 66.);
            let a = hit(u, r);
            let h = hover(u, &a);
            fill(u, r, 9., glass((13. + h * 13.) as u8));
            self.images
                .draw(u, photo, center(r.left() + 33., r.center().y, 44.), 22.);
            let text = rect(r.left() + 66., r.top() + 11., width - 96., 22.);
            fit(u, text, &name, 15., true, WHITE);
            fit(
                u,
                text.translate(vec2(0., 22.)),
                &format!("Поиск VK · {caption}"),
                13.,
                false,
                MUTED,
            );
            icon(
                u,
                r.right() - 19.,
                r.center().y,
                15.,
                "arrow-up-right",
                MUTED,
            );
            if a.vk_tip("Искать в VK в браузере").clicked() {
                u.ctx().open_url(OpenUrl::new_tab(format!(
                    "https://vk.com/search/{kind}?q={}",
                    name.replace(' ', "%20")
                )))
            }
        }
        let width = ((w + 16.) / ((w + 16.) / 292.).floor().max(1.) - 16.).min(390.);
        let height = width * 9. / 16.;
        strip(
            u,
            "Музыкальные видео",
            albums.len(),
            width,
            height + 55.,
            |v, i, r| {
                let album = albums[i];
                let id = ids
                    .iter()
                    .copied()
                    .find(|&id| self.cat.tracks[id].album == album)
                    .unwrap();
                let a = hit(v, r);
                let art = r.with_max_y(r.top() + height);
                self.images.draw(v, self.cat.cover(id), art, 9.);
                let t = hover(v, &a);
                let c = art.center();
                v.painter().circle_filled(c, 21. + 3. * t, black(155));
                glyph(v, c, 17., false, WHITE);
                fit(
                    v,
                    rect(r.left(), art.bottom() + 7., width, 22.),
                    &self.cat.tracks[id].title,
                    16.,
                    true,
                    WHITE,
                );
                fit(
                    v,
                    rect(r.left(), art.bottom() + 30., width, 20.),
                    &format!("{}  ·  Демо", name),
                    13.,
                    false,
                    MUTED,
                );
                if a.vk_tip("Открыть трек в режиме погружения").clicked()
                {
                    self.start(vec![id], 0, name.clone());
                    self.expand();
                    self.stage = 1;
                }
            },
        );
        let mut related: Vec<_> = (0..self.cat.artists.len())
            .filter(|&j| j != k && (j < 16) == (k < 16))
            .collect();
        let mut scores = vec![0; self.cat.artists.len()];
        for track in &self.cat.tracks {
            scores[track.artist] += genres[track.genre];
        }
        related.sort_by_key(|&j| std::cmp::Reverse(scores[j]));
        self.artist_cards(
            u,
            "Вам могут понравиться",
            &related.into_iter().map(Artist).collect::<Vec<_>>(),
        );
    }
    fn artist_cards(&mut self, u: &mut Ui, title: &str, items: &[Page]) {
        let w = u.available_width();
        let width = ((w + 16.) / ((w + 16.) / 172.).floor().max(2.) - 16.).min(206.);
        strip(u, title, items.len(), width, width + 56., |v, j, r| {
            let p = items[j];
            let (cover, caption) = match p {
                Album(i) => {
                    let a = &self.cat.albums[i];
                    (
                        a.cover,
                        format!("{}  ·  {}", a.year(i), self.cat.artists[a.artist].name),
                    )
                }
                List(i) => {
                    let l = &self.s.playlists[i];
                    (l.cover, l.desc.clone())
                }
                Artist(i) => (self.cat.artists[i].photo, "Артист".into()),
                _ => return,
            };
            let art = r.with_max_y(r.top() + width);
            let a = hit(v, r);
            let t = hover(v, &a);
            self.images.draw(
                v,
                cover,
                art,
                if matches!(p, Artist(_)) {
                    width / 2.
                } else {
                    8.
                },
            );
            let text = rect(r.left(), art.bottom() + 7., width, 22.);
            let title = self.page_name(p);
            let title = if matches!(p, Album(_)) {
                title.split(" • ").next().unwrap_or(&title)
            } else {
                &title
            };
            fit(v, text, title, 16., true, WHITE);
            fit(
                v,
                text.translate(vec2(0., 22.)),
                &caption,
                13.,
                false,
                MUTED,
            );
            if a.secondary_clicked() {
                self.popup(Menu::Collection(p), a.hover_pos().unwrap_or(r.center()))
            }
            if a.clicked() {
                self.go(p)
            }
            if t > 0.
                && play(
                    v,
                    art.right() - 28.,
                    art.bottom() - 28.,
                    37.,
                    self.s.play.playing && self.s.play.queue.source == self.page_name(p),
                )
            {
                self.play_page(&self.ids_for(p), &self.page_name(p))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artist_shelves_match_catalog() {
        let cat = Catalog::new();
        let mut s = Saved::default();
        for k in 0..cat.artists.len() {
            let ids = cat
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.artist == k)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            let top = popular(&cat, &ids);
            assert!(top.len() >= 3 && top.iter().all(|&id| cat.tracks[id].artist == k));
            for (i, a) in cat.albums.iter().enumerate().filter(|(_, a)| a.artist == k) {
                assert!(ids.iter().any(|&id| cat.tracks[id].album == i));
                assert_ne!(a.guest(i), Some(k));
            }
        }
        let before = playlists(&cat, &s, 0);
        assert!(before.contains(&List(0)));
        s.playlists[0]
            .tracks
            .retain(|&id| cat.tracks[id].artist != 0);
        assert!(!playlists(&cat, &s, 0).contains(&List(0)));
    }
}

impl App {
    pub(super) fn artist_songs(&self, k: usize) -> Vec<usize> {
        let mut ids = Vec::new();
        let mut seen = BTreeSet::new();
        for block in self
            .browse
            .artists
            .get(&k)
            .into_iter()
            .flatten()
            .filter(|b| !b.track_ids.is_empty())
        {
            ids.extend(block.track_ids.iter().copied().filter(|i| seen.insert(*i)));
            if let Some((id, _)) = &block.more
                && let Some((more, _)) = self.browse.loaded.get(id)
            {
                ids.extend(
                    more.iter()
                        .flat_map(|b| b.track_ids.iter().copied())
                        .filter(|i| seen.insert(*i)),
                );
            }
        }
        ids
    }
    fn artist_more(&mut self, u: &mut Ui, block: &RealHomeBlock, auto: bool) {
        let Some((id, first)) = &block.more else {
            return;
        };
        let Some(next) = self
            .browse
            .loaded
            .get(id)
            .map_or_else(|| Some(first.clone()), |(_, n)| n.clone())
        else {
            return;
        };
        if self.browse.pending.contains(id) {
            let r = block_rect(u);
            orbit_loader(u, pos2(r.left() + 18., r.center().y), 12.);
            fit(
                u,
                rect(r.left() + 40., r.top(), r.width() - 40., r.height()),
                "Загружаем ещё…",
                14.,
                false,
                MUTED,
            );
            return;
        }
        let retry = self.browse.errors.contains_key(id);
        if (auto && !retry) || {
            let b = block_rect(u);
            chip(
                u,
                b,
                "",
                if retry {
                    "Повторить загрузку"
                } else {
                    "Показать ещё"
                },
                CARD,
                WHITE,
            )
        } {
            self.browse.errors.remove(id);
            self.browse.pending.insert(id.clone());
            self.backend.section(id.clone(), Some(next));
        }
        fn block_rect(u: &mut Ui) -> Rect {
            let r = super::kit::block(u, 44.);
            rect(r.left(), r.top() + 2., 188., 36.)
        }
    }
    pub(super) fn artist_home_real(&mut self, u: &mut Ui, k: usize) {
        if k >= self.cat.artists.len() {
            return;
        }
        let page = Artist(k);
        let ids = self.ids_for(page);
        let server = self.artist_songs(k);
        let local = self
            .browse
            .artist_local
            .get(&k)
            .cloned()
            .unwrap_or_else(|| ids[server.len()..].to_vec());
        let sections = self.browse.artists.get(&k).cloned().unwrap_or_default();
        let loading = self.artist_pending.contains(&k);
        let name = self.cat.artists[k].name.clone();
        let photo = self.cat.artists[k].photo;
        let mut scroll = ScrollArea::vertical()
            .id_salt(page)
            .auto_shrink([false, false]);
        if let Some(y) = self.review.as_ref().and_then(review::Review::scroll) {
            scroll = scroll.vertical_scroll_offset(y)
        }
        scroll.show(u, |outer| {
            let w = outer.available_width();
            let r = block(outer, 228.);
            let accent_col = accent(outer);
            gradient(
                outer,
                r,
                accent_col.gamma_multiply(0.28),
                Color32::from_rgb(16, 18, 24),
            );
            gradient(outer, r, CLEAR, black(90));
            let art = rect(r.left() + 28., r.top() + 44., 140., 140.);
            self.images.draw(outer, photo, art, 70.);
            let x = art.right() + 28.;
            label(outer, x, r.top() + 52., "Артист", 13., false, MUTED);
            fit(
                outer,
                rect(x, r.top() + 70., (r.right() - x - 30.).max(120.), 44.),
                &name,
                32.,
                true,
                WHITE,
            );
            if loading && server.is_empty() {
                orbit_loader(outer, pos2(x + 10., r.top() + 118.), 10.);
                label(
                    outer,
                    x + 26.,
                    r.top() + 118.,
                    "Загружаем страницу VK…",
                    14.,
                    false,
                    MUTED,
                );
            } else {
                label(
                    outer,
                    x,
                    r.top() + 118.,
                    format!(
                        "Треки VK · {}     В каталоге · {}",
                        server.len(),
                        local.len()
                    ),
                    14.,
                    false,
                    MUTED,
                );
            }
            let follow = self.s.follows.contains(&k);
            let b = rect(x, r.top() + 148., 158., 38.);
            if chip(
                outer,
                b,
                if follow {
                    "circle-check"
                } else {
                    "circle-plus"
                },
                if follow {
                    "Вы подписаны"
                } else {
                    "Подписаться"
                },
                if follow {
                    accent_col.gamma_multiply(0.2)
                } else {
                    CARD
                },
                WHITE,
            ) {
                super::tracks::toggle_set(&mut self.s.follows, k);
            }
            let play_b = rect(x + 168., r.top() + 148., 142., 38.);
            if chip(outer, play_b, "play", "Слушать", WHITE, BASE) && !ids.is_empty() {
                self.start(ids.clone(), 0, name.clone());
            }
            let mut body = child(
                outer,
                rect(
                    r.left() + 24.,
                    r.bottom() + 8.,
                    (w - 48.).max(200.),
                    1000000.,
                ),
                ("artist-body", k),
            );
            let u = &mut body;
            if self.browse.artist_errors.contains_key(&k) {
                let b = block(u, 50.);
                fit(
                    u,
                    b.with_max_x(b.right() - 152.),
                    &self.browse.artist_errors[&k],
                    14.,
                    false,
                    MUTED,
                );
                if chip(
                    u,
                    rect(b.right() - 144., b.top() + 4., 144., 36.),
                    "refresh-cw",
                    "Повторить",
                    CARD,
                    WHITE,
                ) {
                    self.ensure_page_data(page);
                }
            }
            if !server.is_empty() {
                heading(u, "Популярное");
                self.preview(u, &server, 3.min(server.len()), &name);
                let b = block(u, 48.);
                if chip(
                    u,
                    rect(b.left(), b.top() + 6., 215., 36.),
                    "list-music",
                    &format!("Все треки · {}", ids.len()),
                    CARD,
                    WHITE,
                ) {
                    self.go(Page::ArtistTracks(k));
                }
                for row in sections.iter().filter(|b| !b.track_ids.is_empty()) {
                    self.artist_more(u, row, true);
                }
            }
            if !local.is_empty() && (!loading || !server.is_empty()) {
                heading(u, "Треки из каталога");
                self.preview(u, &local, 3.min(local.len()), &name);
                if local.len() > 3 {
                    let b = block(u, 44.);
                    if chip(
                        u,
                        rect(b.left(), b.top(), 204., 36.),
                        "list-music",
                        "Все треки",
                        CARD,
                        WHITE,
                    ) {
                        self.go(Page::ArtistTracks(k));
                    }
                }
            }
            if let Some(bio) = self
                .browse
                .artist_bio
                .get(&k)
                .filter(|s| !s.trim().is_empty())
            {
                heading(u, "Об артисте");
                let text = u.painter().layout(
                    bio.clone(),
                    font(16., false),
                    WHITE,
                    u.available_width() - 36.,
                );
                let b = block(u, text.size().y + 34.);
                fill(u, b, 14., glass(12));
                u.painter().galley(b.min + vec2(18., 16.), text, WHITE);
            }
            for row in sections.iter().filter(|b| b.track_ids.is_empty()) {
                let mut display = row.clone();
                if let Some((id, _)) = &row.more
                    && let Some((more, _)) = self.browse.loaded.get(id)
                {
                    for part in more {
                        for &i in &part.playlist_indices {
                            if !display.playlist_indices.contains(&i) {
                                display.playlist_indices.push(i)
                            }
                        }
                        for item in &part.links {
                            if !display
                                .links
                                .iter()
                                .any(|(_, l)| l.destination == item.1.destination)
                            {
                                display.links.push(item.clone());
                            }
                        }
                    }
                }
                u.push_id(("artist-row", &row.title, &row.data_type), |v| {
                    self.catalog_rails(v, vec![display]);
                    self.artist_more(v, row, false);
                });
            }
            let end = u.min_rect().bottom() + 32.;
            outer.add_space((end - r.bottom()).max(0.));
            if !sections.is_empty() || loading {
                return;
            }
            let albums: Vec<Page> = (1..self.cat.albums.len())
                .filter(|&i| self.cat.albums[i].artist == k)
                .map(Album)
                .collect();
            if !albums.is_empty() {
                outer.add_space(14.);
                heading(outer, "Альбомы и релизы");
                let cols = ((outer.available_width() + 18.) / 166.)
                    .floor()
                    .clamp(3., 12.) as usize;
                for row in albums.chunks(cols) {
                    self.cards(outer, row.to_vec(), false, 200 + k);
                    outer.add_space(10.);
                }
            }
            outer.add_space(30.);
        });
    }
}
