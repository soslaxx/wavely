use super::*;
use Page::*;
impl App {
    pub(super) fn page(&mut self, u: &mut Ui, p: Page) {
        match p {
            Home => {
                if self.real
                    || self
                        .review
                        .as_ref()
                        .is_some_and(review::Review::catalog_preview)
                {
                    self.home_real(u)
                } else {
                    self.home(u)
                }
            }
            Station(_) | Pair(_) | Genre(_) | Friends => {
                if self.real {
                    match p {
                        Friends => self.browse_vk(u, p),
                        Station(_) => self.home_real(u),
                        _ => self
                            .real_placeholder(u, "Этот раздел пока недоступен для вашего аккаунта"),
                    }
                } else {
                    self.discover_page(u, p)
                }
            }
            Music => {
                let r = block(u, 82.);
                let y = r.center().y;
                self.images
                    .draw(u, self.s.user.photo, center(r.left() + 31., y, 62.), 31.);
                label(u, r.left() + 78., y - 13., "Моя музыка", 29., true, WHITE);
                let who = if self.s.user.name.trim().is_empty() {
                    "VK".to_string()
                } else {
                    self.s.user.name.clone()
                };
                label(
                    u,
                    r.left() + 78.,
                    y + 17.,
                    format!(
                        "{}   •   {} треков   •   {} плейлистов",
                        who,
                        count(self.s.library.len()),
                        self.collection_pages(0, true).len()
                    ),
                    14.,
                    false,
                    MUTED,
                );
                self.section(
                    u,
                    &format!("Мои треки  {}", count(self.s.library.len())),
                    Tracks,
                );
                let ids: Vec<_> = self.s.ordered_library().into_iter().take(12).collect();
                self.preview(u, &ids, 3, "Мои треки");
                u.add_space(16.);
                self.hero(u, true);
                u.add_space(if u.ctx().content_rect().height() < 660. {
                    14.
                } else {
                    20.
                });

                self.collection(u, "Мои плейлисты", Lists, 0);
                self.collection(u, "Любимые альбомы", Albums, 1);
                self.collection(u, "Мои артисты", Artists, 2);
                for (t, p) in [
                    ("Скачанные треки", Downloads),
                    ("История прослушивания", History),
                ] {
                    self.section(u, t, p);
                    if p == History {
                        let ids = self.s.history.clone();
                        if ids.is_empty() {
                            empty(u, "Здесь появятся прослушанные треки");
                        } else {
                            self.preview(u, &ids, ids.len().min(3), "История прослушивания");
                        }
                    }
                }
            }
            Explore => {
                if self.real {
                    title(u, "Обзор");
                    self.browse_vk(u, p);
                } else {
                    title(u, "Обзор");
                    self.section(u, "Книги и шоу", Books);
                    self.section(u, "Детям", Kids);
                    self.shelf(u, 7);
                    self.genres(u);
                    self.shelf(u, 3);
                    self.shelf(u, 10);
                    heading(u, "По настроению");
                    self.moods(u);
                    self.shelf(u, 5);
                    self.shelf(u, 8);
                }
            }
            Books | Kids => {
                if self.real {
                    title(
                        u,
                        if p == Kids {
                            "Детям"
                        } else {
                            "Книги и шоу"
                        },
                    );
                    self.browse_vk(u, p);
                    return;
                }
                let kids = p == Kids;
                title(
                    u,
                    if kids {
                        "Детям"
                    } else {
                        "Книги и шоу"
                    },
                );
                let start = if kids { 88 } else { 80 };
                let group = if kids {
                    ["Детские песни", "Волшебные сказки", "Музыка для сна"]
                } else {
                    ["Аудиокниги", "Подкасты", "Популярные выпуски"]
                };
                let r = block(u, 44.);
                let gap = ((r.width() + 8.) / 3.).min(206.);
                for (i, t) in group.iter().enumerate() {
                    if chip(
                        u,
                        rect(r.left() + i as f32 * gap, r.top(), gap - 8., 36.),
                        "",
                        t,
                        CARD,
                        WHITE,
                    ) {
                        self.go(Album(
                            start + [0, if kids { 1 } else { 4 }, if kids { 2 } else { 6 }][i],
                        ))
                    }
                }
                heading(u, group[0]);
                self.cards(u, (start..start + 4).map(Album).collect(), !kids, 21);
                heading(
                    u,
                    if kids {
                        group[1]
                    } else {
                        "Продолжить прослушивание"
                    },
                );
                let ids = (0..12)
                    .map(|i| COUNT + (start - 80) * 12 + i * 2)
                    .collect::<Vec<_>>();
                self.preview(u, &ids, 2, group[0]);
                heading(u, if kids { group[2] } else { group[1] });
                self.cards(
                    u,
                    if kids {
                        vec![Album(90), Album(89), Album(88), Album(91)]
                    } else {
                        (84..88).map(Album).collect()
                    },
                    false,
                    22,
                );
                if !kids {
                    heading(u, group[2]);
                    self.preview(
                        u,
                        &(COUNT + 48..COUNT + 60).collect::<Vec<_>>(),
                        3,
                        "Подкасты",
                    )
                }
            }
            Lists | Albums | Artists => {
                let (t, k) = match p {
                    Lists => ("Плейлисты", 0),
                    Albums => ("Альбомы", 1),
                    _ => ("Артисты", 2),
                };
                let r = block(u, 64.);
                label(u, r.left(), r.top() + 24., t, 30., true, WHITE);
                if p == Lists
                    && chip(
                        u,
                        rect(r.right() - 206., r.top() + 6., 206., 38.),
                        "plus",
                        "Создать плейлист",
                        accent(u),
                        BASE,
                    )
                {
                    self.open_edit(None)
                }
                if p == Lists && self.real && !self.s.library.is_empty() {
                    let b = if r.width() > 618. {
                        rect(r.right() - 405., r.top() + 6., 188., 38.)
                    } else {
                        block(u, 38.)
                    };
                    if chip(u, b, "shuffle", "Сгенерировать", CARD, WHITE) {
                        use rand::seq::SliceRandom;
                        let mut ids: Vec<_> = self
                            .s
                            .library
                            .iter()
                            .copied()
                            .filter(|&t| self.cat.vk_audio(t).is_some())
                            .collect();
                        ids.shuffle(&mut rand::rng());
                        ids.truncate(30);
                        self.open_edit(None);
                        self.edit.name = "Из моей музыки".into();
                        self.edit.tracks = ids;
                    }
                }
                if p == Lists && self.real {
                    let tabs = block(u, 56.);
                    let width = ((tabs.width() - 8.) * 0.5).min(186.);
                    for (index, title) in ["Мои плейлисты", "Все плейлисты"].into_iter().enumerate()
                    {
                        let active = self.browse.all_playlists == (index == 1);
                        let b = rect(
                            tabs.left() + index as f32 * (width + 8.),
                            tabs.top() + 4.,
                            width,
                            36.,
                        );
                        if chip(
                            u,
                            b,
                            "",
                            title,
                            if active {
                                accent(u).gamma_multiply(0.17)
                            } else {
                                CARD
                            },
                            if active { accent(u) } else { MUTED },
                        ) {
                            self.browse.all_playlists = index == 1;
                        }
                    }
                }
                let mine = p == Lists && self.real && !self.browse.all_playlists;
                if p == Lists && !mine {
                    for (j, name) in self.s.folder_names.clone().iter().enumerate() {
                        let b = block(u, 42.);
                        let a = hit(u, b);
                        fit(u, b, name, 16., true, WHITE);
                        if a.clicked()
                            || a.secondary_clicked()
                            || btn(
                                u,
                                b.right() - 20.,
                                b.center().y,
                                "ellipsis",
                                "Папка",
                                WHITE,
                                19.,
                            )
                        {
                            self.popup(Menu::FolderActions(j), b.right_bottom());
                        }
                        let items = self
                            .s
                            .folders
                            .iter()
                            .filter(|(_, t)| *t == name)
                            .map(|(&i, _)| List(i))
                            .collect();
                        self.cards(u, items, false, 300 + j);
                    }
                }
                let mut pages = self.collection_pages(k, mine);
                if mine && pages.is_empty() {
                    empty(u, "Здесь появятся созданные вами плейлисты");
                }
                let n = columns(u);
                for row in pages.chunks_mut(n) {
                    self.cards(u, row.to_vec(), false, 100);
                    u.add_space(14.);
                }
            }
            Search => self.search(u),

            Settings => self.settings(u),
            _ => {}
        }
    }
    fn collection_pages(&self, k: usize, only: bool) -> Vec<Page> {
        match k {
            0 if self.real && only => {
                let owner = self.active_account_id();
                let mut seen = BTreeSet::new();
                let mut items = self
                    .s
                    .playlists
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.owned && l.owner_id == Some(owner))
                    .filter_map(|(i, l)| Some((l.server_id?, i)))
                    .filter(|(id, _)| seen.insert(*id))
                    .collect::<Vec<_>>();
                if let Some(personal) = &self.browse.personal {
                    items.retain(|(id, _)| personal.contains(id));
                    items.sort_by_key(|(id, _)| personal.iter().position(|v| v == id));
                }
                items.into_iter().map(|(_, i)| List(i)).collect()
            }
            0 => self
                .s
                .playlists
                .iter()
                .enumerate()
                .filter(|(_, l)| l.owned || !only)
                .map(|(i, _)| List(i))
                .collect(),
            1 if self.cat.real => (1..self.cat.albums.len()).map(Album).collect(),
            2 if self.cat.real => (1..self.cat.artists.len()).map(Artist).collect(),
            1 => self
                .s
                .saved_albums
                .iter()
                .copied()
                .chain((0..80).filter(|i| !only && !self.s.saved_albums.contains(i)))
                .map(Album)
                .collect(),
            _ => self
                .s
                .follows
                .iter()
                .copied()
                .chain((0..16).filter(|i| !only && !self.s.follows.contains(i)))
                .map(Artist)
                .collect(),
        }
    }
    fn collection(&mut self, u: &mut Ui, t: &str, p: Page, k: usize) {
        self.section(u, t, p);
        self.cards(u, self.collection_pages(k, true), false, 31 + k);
    }
    pub(super) fn hero(&mut self, u: &mut Ui, personal: bool) {
        if self.cat.real {
            self.hero_real(u, personal);
            return;
        }
        let d = self.s.settings.design.clone();
        let h = if personal {
            180.
        } else if d.tiny {
            142.
        } else if d.mix_height > 0. {
            d.mix_height.max(if d.personal { 244. } else { 166. })
        } else {
            (u.ctx().content_rect().height() * 0.37).clamp(274., 392.)
        };
        let mut r = block(u, h);
        if !personal {
            r.min.x = u.clip_rect().left();
            r.max.x = u.clip_rect().right();
        }
        if !u.is_rect_visible(r) {
            return;
        }
        self.visual(u, r, if personal { 1. } else { 0. }, 7., self.palette);
        // Keep the V1 shader, including its 24 second phase and pointer response.
        // Only shade the edges in the page, independently of the animation.
        if !personal {
            let shade = black(68);
            side_gradient(u, r.with_max_x(r.left() + r.width() * 0.32), shade, CLEAR);
            side_gradient(u, r.with_min_x(r.right() - r.width() * 0.32), CLEAR, shade);
            gradient(u, r.with_max_y(r.center().y), black(34), black(8));
            gradient(u, r.with_min_y(r.center().y), black(8), self.bg());
        }
        let source = if personal {
            "Микс по моей музыке"
        } else {
            "VK Микс"
        };
        let active = self.s.play.queue.source == source;
        if d.tiny && !personal {
            let x = r.center().x;
            let y = r.center().y;
            if play(u, x - 100., y, 52., active && self.s.play.playing) {
                if active {
                    self.toggle()
                } else {
                    self.start(self.cat.recommend(&self.s), 0, source)
                }
            }
            mid(u, x + 8., y, "VK Микс", 26., true, WHITE);
            if btn(
                u,
                x + 106.,
                y,
                "sliders-horizontal",
                "Настроить VK Микс",
                WHITE,
                22.,
            ) {
                self.draft = self.s.mix;
                self.dialog = Some(Dialog::Mix)
            }
            return;
        }
        let on = active && self.s.play.playing;
        let x = r.center().x;
        let y = if personal {
            r.top() + 74.
        } else {
            r.top() + (h - 108.) * 0.34
        };
        if personal {
            mid(u, x + 28., y - 12., source, 25., true, WHITE);
            mid(
                u,
                x + 28.,
                y + 20.,
                "Любимые треки и рекомендации",
                16.,
                false,
                glass(212),
            );
        } else {
            mid(u, x, y + 60., "VK Микс", 36., true, WHITE);
            if d.subtitle {
                mid(
                    u,
                    x,
                    y + 92.,
                    "Музыка специально для вас",
                    16.,
                    false,
                    glass(236),
                );
            }
        }
        if play(
            u,
            if personal { x - 165. } else { x },
            y,
            if personal { 58. } else { 62. },
            on,
        ) {
            if active {
                self.toggle()
            } else if personal {
                let mut ids: Vec<_> = self.s.ordered_library();
                use rand::seq::SliceRandom;
                ids.shuffle(&mut rand::rng());
                self.start(ids, 0, source)
            } else {
                self.start(self.cat.recommend(&self.s), 0, source)
            }
        }
        if personal {
            return;
        }
        let y = r.bottom() - 46.;
        let left = r.left() + 22.;
        let b = center(left + 29., y, 58.);
        let a = hit(u, b);
        fill(u, b, 6., glass(if a.hovered() { 82 } else { 48 }));
        line(u, b, 6., glass(42));
        icon(u, b.center().x, y, 29., "sliders-horizontal", WHITE);
        if a.vk_tip("Настроить VK Микс").clicked() {
            self.draft = self.s.mix;
            self.dialog = Some(Dialog::Mix)
        }
        if !d.personal {
            return;
        }
        let arrows = r.width() < 1540.;
        let width = r.width() - if arrows { 140. } else { 114. };
        let step = (width + 12.) / ((width + 12.) / 190.).floor().clamp(2., 7.);
        let clip = rect(left + 70., y - 46., width, 92.);
        let mut strip = child(u, clip, "mixes");
        let max = (step * 7. - width - 12.).max(0.);
        if strip.rect_contains_pointer(clip) {
            self.mix_scroll -= strip.input(|i| {
                if i.modifiers.shift && i.smooth_scroll_delta.x == 0. {
                    i.smooth_scroll_delta.y
                } else {
                    i.smooth_scroll_delta.x
                }
            });
        }
        self.mix_scroll = self.mix_scroll.clamp(0., max);
        let drag = strip.interact(clip, Id::new("mix-pan"), Sense::drag());
        if drag.dragged() {
            self.mix_scroll = (self.mix_scroll - drag.drag_delta().x).clamp(0., max);
        }
        let offset = glide(
            u.ctx(),
            Id::new("mixscroll"),
            self.mix_scroll,
            self.duration(if drag.dragged() { 0.12 } else { 0.56 }),
        )
        .clamp(0., max);
        for (i, (a, b, key)) in [
            ("В стиле", "MilkyWay", 0),
            ("В стиле", "тебе нравится", 7),
            ("В стиле", "Lovefool", 6),
            ("В стиле", "алёна швец.", 14),
            ("Для вечерней", "прогулки", 9),
            ("На", "повторе", 13),
            ("Что-то", "новое", 16),
        ]
        .into_iter()
        .enumerate()
        {
            let id = (key + self.s.mix.offset()) % 64;
            let x = clip.left() + i as f32 * step - offset;
            let card = rect(x, y - 29., step - 12., 58.);
            let resp = hit(&mut strip, card);
            if !card.intersects(clip) {
                continue;
            }
            let t = hover(&strip, &resp);

            let card = card.translate(vec2(0., -3. * t));
            let cy = card.center().y;
            fill(&strip, card, 6., black(48));
            fill(&strip, card, 6., glass((24. + 24. * t) as u8));
            line(&strip, card, 6., glass(24));
            self.images.draw(&strip, id, center(x + 29., cy, 42.), 4.);
            let name = if self.s.mix.offset() > 0 && i < 4 {
                &self.cat.tracks[id].title
            } else {
                b
            };
            for (j, text) in [a, name].iter().enumerate() {
                fit(
                    &strip,
                    rect(
                        x + 60.,
                        cy - 20. + j as f32 * 19.,
                        step - 85. - t * 30.,
                        22.,
                    ),
                    text,
                    14.,
                    j == 1,
                    WHITE,
                );
            }
            let p = pos2(card.right() - 25., cy);
            strip
                .painter()
                .circle_filled(p, 15., glass((120. * t) as u8));
            glyph(&strip, p, 13., false, WHITE.gamma_multiply(t));
            if resp.clicked() {
                self.mix(id, format!("{a} {name}"))
            }
        }
        if !arrows {
            return;
        }
        let ax = r.right() - 28.;
        if btn(
            u,
            ax,
            y - 18.,
            "chevron-left",
            "Назад",
            if offset > 1. { WHITE } else { glass(130) },
            20.,
        ) {
            self.mix_scroll -= step;
            u.ctx().request_repaint();
        }
        if btn(u, ax, y + 18., "chevron-right", "Далее", WHITE, 20.) {
            self.mix_scroll += step;
            u.ctx().request_repaint();
        }
    }
    pub(super) fn quick(&mut self, u: &mut Ui) {
        let n = if u.available_width() >= 860. {
            4
        } else if u.available_width() >= 555. {
            3
        } else {
            2
        };
        let r = block(u, 112.);
        let step = (r.width() + 8.) / n as f32;
        let playlists: Vec<_> = self
            .s
            .playlists
            .iter()
            .enumerate()
            .filter(|(_, l)| l.owned)
            .map(|(i, _)| List(i))
            .take(3)
            .collect();
        let list = |i: usize| playlists.get(i).copied().unwrap_or(Shelf(1 + i));
        for (i, p) in [
            Tracks,
            list(0),
            list(1),
            Shelf(2),
            list(2),
            History,
            Artists,
            Shelf(8),
        ]
        .into_iter()
        .take(2 * n)
        .enumerate()
        {
            let b = rect(
                r.left() + (i % n) as f32 * step,
                r.top() + (i / n) as f32 * 60.,
                step - 8.,
                52.,
            );
            let a = hit(u, b);
            let t = hover(u, &a);
            fill(u, b, 5., glass((15. + t * 22.) as u8));
            let art = rect(b.left(), b.top(), 52., 52.);
            if p == Tracks {
                special(u, art, false)
            } else {
                self.images.draw(
                    u,
                    match p {
                        List(k) => self.s.playlists[k].cover,
                        Artists => 64,
                        History => self.cat.cover(self.s.play.id()),
                        _ => [0, 1, 2, 13, 4, 5, 6, 16][i],
                    },
                    art,
                    4.,
                )
            }
            fit(
                u,
                rect(b.left() + 63., b.top(), b.width() - 71. - t * 32., 52.),
                &self.page_name(p),
                14.,
                true,
                WHITE,
            );
            let at = pos2(b.right() - 21., b.center().y);
            if t > 0. {
                u.painter().circle_filled(at, 14., WHITE.gamma_multiply(t));
                glyph(u, at, 14., false, BASE.gamma_multiply(t))
            }
            if a.clicked() {
                if a.interact_pointer_pos()
                    .is_some_and(|q| q.distance(at) < 18.)
                {
                    let ids = if p == Artists {
                        self.ids_for(Artist(self.s.follows.first().copied().unwrap_or(0)))
                    } else {
                        self.ids_for(p)
                    };
                    self.start(ids, 0, self.page_name(p))
                } else {
                    self.go(p)
                }
            }
        }
    }
    fn section(&mut self, u: &mut Ui, t: &str, p: Page) {
        let r = block(u, 66.);
        let y = r.center().y + 4.;
        label(u, r.left(), y, t, 23., true, WHITE);
        if chip(
            u,
            rect(r.right() - 130., y - 17., 130., 34.),
            "",
            "Показать все",
            CLEAR,
            MUTED,
        ) {
            self.go(p)
        }
    }
    pub(super) fn shelf_ids(&self, i: usize) -> Vec<usize> {
        if self.real && i == 1 {
            return self
                .browse
                .loaded
                .get("for-you")
                .and_then(|(blocks, _)| blocks.first())
                .map(|b| b.track_ids.clone())
                .unwrap_or_default();
        }
        if i == 0 {
            return self.s.history.clone();
        }
        (0..60)
            .map(|n| (i * 7 + n * 13 + self.s.mix.offset()) % COUNT)
            .filter(|x| !self.s.hidden.contains(x))
            .collect()
    }
    fn shelf(&mut self, u: &mut Ui, i: usize) {
        let dest = match i {
            0 => History,
            5 => Lists,
            6 => Albums,
            9 => Artists,
            _ => Shelf(i),
        };
        let r = block(u, 68.);
        let y = r.center().y + 4.;
        fit(
            u,
            rect(r.left(), y - 20., r.width() - 205., 40.),
            SHELVES[i],
            23.,
            true,
            WHITE,
        );
        let rows = matches!(i, 2 | 4 | 7);
        let x = r.right() - if rows { 63. } else { 141. };
        if chip(
            u,
            rect(x - 61., y - 17., 122., 34.),
            "",
            "Показать все",
            CLEAR,
            MUTED,
        ) {
            self.go(dest)
        }
        if !rows {
            for (j, n) in ["chevron-left", "chevron-right"].iter().enumerate() {
                let x = r.right() - 54. + j as f32 * 38.;
                fill(u, center(x, y, 30.), 15., CARD);
                if btn(u, x, y, n, "Прокрутить", WHITE, 17.) {
                    let k = self.slides.entry(i).or_default();
                    *k = if j == 0 { k.saturating_sub(1) } else { *k + 1 };
                }
            }
        }
        let ids = self.shelf_ids(i);
        if rows {
            self.preview(u, &ids, 3, SHELVES[i]);
            return;
        }
        let items = match i {
            5 => (0..self.s.playlists.len())
                .filter(|&k| !self.s.playlists[k].owned)
                .map(List)
                .collect(),
            9 => (0..16).map(Artist).collect(),
            _ => ids
                .iter()
                .map(|&id| Album(self.cat.tracks[id].album))
                .collect(),
        };
        self.cards(u, items, false, i);
    }
    pub(super) fn cards(&mut self, u: &mut Ui, items: Vec<Page>, book: bool, key: usize) {
        if items.is_empty() {
            empty(u, "Здесь пока пусто, как в открытом космосе");
            return;
        }
        let n = columns(u);
        let step = ((u.available_width() + 18.) / n as f32).min(228.);
        let size = step - 18.;
        let height = if book { size * 1.29 } else { size };
        let row = block(u, height + 58.);
        if !u.is_rect_visible(row) {
            return;
        }
        let start = self.slides.get(&key).copied().unwrap_or(0) % items.len();
        for j in 0..n.min(items.len()) {
            let p = items[(start + j) % items.len()];
            self.resolve_title(p);
            let (cover, t, sub) = match p {
                Album(k) => {
                    let a = &self.cat.albums[k];
                    (
                        a.cover,
                        a.name.clone(),
                        self.cat.artists[a.artist].name.to_string(),
                    )
                }
                Artist(k) => (
                    self.cat.artists[k].photo,
                    self.cat.artists[k].name.clone(),
                    "Артист".into(),
                ),
                List(k) => {
                    let l = &self.s.playlists[k];
                    (l.cover, l.name.clone(), l.count_label())
                }
                _ => continue,
            };
            let x = row.left() + j as f32 * step;
            let r = rect(x, row.top(), size, height);
            let a = hit(u, rect(x, r.top(), size, height + 54.));
            let v = hover(u, &a);
            if v > 0. {
                fill(u, a.rect.expand(7.), 7., glass((13. * v) as u8));
            }
            self.images.draw(
                u,
                cover,
                r,
                if matches!(p, Artist(_)) {
                    size / 2.
                } else {
                    6.
                },
            );
            let y = r.bottom();
            fit(u, rect(x, y + 8., size, 21.), &t, 16., true, WHITE);
            fit(u, rect(x, y + 30., size, 20.), &sub, 14., false, MUTED);
            if a.secondary_clicked() {
                self.popup(Menu::Collection(p), a.hover_pos().unwrap_or(r.center()))
            }
            if v > 0. {
                let at = pos2(r.right() - 29., r.bottom() - 31.);
                u.painter()
                    .circle_filled(at + vec2(0., 2.), 21., black((62. * v) as u8));
                u.painter().circle_filled(at, 19., WHITE.gamma_multiply(v));
                glyph(u, at, 17., false, BASE.gamma_multiply(v));
            }
            if a.clicked() {
                if a.interact_pointer_pos()
                    .is_some_and(|pt| pt.distance(pos2(r.right() - 29., r.bottom() - 31.)) < 20.)
                {
                    let ids = self.ids_for(p);
                    self.start(ids, 0, self.page_name(p));
                } else {
                    self.go(p)
                }
            }
        }
    }
    fn genres(&mut self, u: &mut Ui) {
        heading(u, "Жанры");
        let r = block(u, 126.);
        let w = (r.width() + 8.) / 4.;
        for (i, g) in GENRES.iter().skip(1).enumerate() {
            if chip(
                u,
                rect(
                    r.left() + (i % 4) as f32 * w,
                    r.top() + (i / 4) as f32 * 42.,
                    w - 8.,
                    36.,
                ),
                "",
                g,
                ACCENTS[i % 5].gamma_multiply(0.18),
                WHITE,
            ) {
                self.genre(i + 1)
            }
        }
    }
    fn genre(&mut self, k: usize) {
        self.filters = Filters {
            genre: k,
            dirty: true,
            ..Default::default()
        };
        self.go(Tracks)
    }
    fn search(&mut self, u: &mut Ui) {
        if self.real {
            self.search_real(u);
            return;
        }
        if self.last_query != self.s.query {
            self.last_query = self.s.query.clone();
            self.results = if self.s.query.trim().is_empty() {
                Vec::new()
            } else {
                self.cat.results(&self.s.query)
            };
            self.cursor = 0;
            self.search_tab = 0;
        }
        if self.s.query.trim().is_empty() {
            title(u, "Поиск");
            heading(u, "Недавние запросы");
            for q in self.s.queries.clone() {
                let r = block(u, 40.);
                icon(u, r.left() + 16., r.center().y, 18., "history", MUTED);
                fit(u, r.shrink2(vec2(40., 0.)), &q, 15., false, WHITE);
                if hit(u, r).clicked() {
                    self.s.query = q
                }
            }
            heading(u, "Популярное");
            for q in ["MilkyWay", "Би-2", "The Cardigans", "Внутри музыки"] {
                let r = block(u, 38.);
                if chip(
                    u,
                    rect(r.left(), r.top(), 216., 34.),
                    "search",
                    q,
                    CARD,
                    WHITE,
                ) {
                    self.s.query = q.into();
                }
            }
            self.genres(u);
            return;
        }
        let q = self.s.query.trim().to_lowercase();
        title(u, "Результаты поиска");
        let r = block(u, 52.);
        let w = (r.width() / 6.).min(156.);
        for (i, t) in [
            "Всё",
            "Треки",
            "Артисты",
            "Альбомы",
            "Плейлисты",
            "Книги и шоу",
        ]
        .iter()
        .enumerate()
        {
            if chip(
                u,
                rect(r.left() + i as f32 * w, r.top(), w - 6., 36.),
                "",
                t,
                if self.search_tab == i { CARD } else { CLEAR },
                WHITE,
            ) {
                self.search_tab = i;
                self.cursor = 0
            }
        }
        let mut pages = vec![];
        for (i, a) in self.cat.artists.iter().enumerate() {
            if a.name.to_lowercase().contains(&q) && matches!(self.search_tab, 0 | 2) {
                pages.push(Artist(i))
            }
        }
        for (i, a) in self.cat.albums.iter().enumerate() {
            if a.name.to_lowercase().contains(&q)
                && (self.search_tab == 0 || self.search_tab == if i >= 80 { 5 } else { 3 })
            {
                pages.push(Album(i))
            }
        }
        for (i, l) in self.s.playlists.iter().enumerate() {
            if l.name.to_lowercase().contains(&q) && matches!(self.search_tab, 0 | 4) {
                pages.push(List(i))
            }
        }
        let ids = if matches!(self.search_tab, 0 | 1 | 5) {
            self.results
                .iter()
                .copied()
                .filter(|&x| (x >= COUNT) == (self.search_tab == 5) || self.search_tab == 0)
                .take(100)
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        if ids.is_empty() && pages.is_empty() {
            empty(u, "Ничего не найдено — попробуйте другую орбиту поиска");
            return;
        }
        if u.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.cursor = (self.cursor + 1).min(ids.len().saturating_sub(1))
        }
        if u.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.cursor = self.cursor.saturating_sub(1)
        }
        if u.input(|i| i.key_pressed(Key::Enter)) {
            self.remember_query();
            if !ids.is_empty() {
                self.start(ids.clone(), self.cursor, "Поиск")
            } else {
                self.go(pages[0])
            }
        }
        if !ids.is_empty() {
            heading(
                u,
                if self.search_tab == 0 {
                    "Лучший результат"
                } else {
                    "Треки"
                },
            );
            self.search_row(u, &ids, 0);
        }
        if !pages.is_empty() {
            heading(u, "В каталоге");
            for row in pages
                .chunks(columns(u))
                .take(if self.search_tab == 0 { 1 } else { 20 })
            {
                self.cards(u, row.to_vec(), false, 60);
            }
        }
        if ids.len() > 1 {
            heading(u, "Треки");
            for i in 1..ids.len() {
                self.search_row(u, &ids, i)
            }
        }
    }
    fn remember_query(&mut self) {
        let q = self.s.query.clone();
        self.s.queries.retain(|t| *t != q);
        self.s.queries.insert(0, q);
        self.s.queries.truncate(6);
    }
    fn search_row(&mut self, u: &mut Ui, ids: &[usize], i: usize) {
        let r = block(u, 60.);
        if i == self.cursor {
            fill(u, r, 10., glass(14));
            if u.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp)) {
                u.scroll_to_rect(r, None);
            }
        }
        if u.is_rect_visible(r) && self.small_track(u, r, ids[i]) {
            self.remember_query();
            if self.s.play.queue.source == "Поиск"
                && self.s.play.queue.ids == ids
                && self.s.play.queue.index == i
            {
                self.toggle()
            } else {
                self.start(ids.to_vec(), i, "Поиск")
            }
        }
    }
}
fn columns(u: &Ui) -> usize {
    ((u.available_width() + 18.) / 166.).floor().clamp(3., 16.) as usize
}

impl App {
    fn search_real(&mut self, u: &mut Ui) {
        if self.s.query.trim().is_empty() {
            title(u, "Поиск");
            heading(u, "Недавние запросы");
            if self.s.queries.is_empty() {
                empty(u, "Введите название трека, исполнителя или плейлиста");
            }
            for q in self.s.queries.clone() {
                let r = block(u, 40.);
                icon(u, r.left() + 16., r.center().y, 18., "history", MUTED);
                fit(u, r.shrink2(vec2(40., 0.)), &q, 15., false, WHITE);
                if hit(u, r).clicked() {
                    self.s.query = q;
                    self.focus = Some("global");
                }
            }
            return;
        }
        let q = self.s.query.trim().to_string();
        title(u, "Результаты поиска");
        let r = block(u, 52.);
        let w = (r.width() / 6.).min(156.);
        for (i, t) in ["Всё", "Треки", "Артисты", "Альбомы", "Плейлисты", "Клипы"]
            .iter()
            .enumerate()
        {
            if chip(
                u,
                rect(r.left() + i as f32 * w, r.top(), w - 6., 36.),
                "",
                t,
                if self.search_tab == i { CARD } else { CLEAR },
                WHITE,
            ) {
                self.search_tab = i;
                self.cursor = 0;
            }
        }
        if self.search_tab == 5 {
            if self.search_pending_at.is_some() || self.last_query != self.s.query {
                loading(u, "Ищем клипы…", 120.);
                return;
            }
            self.section_rows(u, format!("clips:{q}"));
            return;
        }
        if self.search_loading || self.search_pending_at.is_some() {
            loading(u, "Ищем в VK Музыке…", 120.);
            return;
        }
        if let Some(err) = self.search_error.clone() {
            heading(u, "Не удалось выполнить поиск");
            let b = block(u, 46.);
            fit(
                u,
                rect(b.left(), b.top(), (b.width() - 170.).max(80.), 36.),
                &err,
                14.,
                false,
                MUTED,
            );
            if chip(
                u,
                rect(b.right() - 150., b.top(), 150., 36.),
                "refresh-cw",
                "Повторить",
                CARD,
                WHITE,
            ) {
                self.search_loading = true;
                self.search_error = None;
                let _ = self.backend.search(q.clone());
            }
            return;
        }
        let mut pages: Vec<Page> = Vec::new();
        for &a in &self.search_artists {
            if matches!(self.search_tab, 0 | 2) && a < self.cat.artists.len() {
                pages.push(Artist(a));
            }
        }
        for &a in &self.search_albums {
            if matches!(self.search_tab, 0 | 3) && a < self.cat.albums.len() {
                pages.push(Album(a));
            }
        }
        for &l in &self.search_playlists {
            if matches!(self.search_tab, 0 | 4) && l < self.s.playlists.len() {
                pages.push(List(l));
            }
        }
        let ids: Vec<usize> = if matches!(self.search_tab, 0 | 1) {
            self.results
                .iter()
                .copied()
                .filter(|&x| x != 0 && x < self.cat.tracks.len())
                .take(100)
                .collect()
        } else {
            vec![]
        };
        let clips = if self.search_tab == 0 {
            self.browse
                .videos
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if ids.is_empty() && pages.is_empty() {
            if clips.is_empty() {
                empty(u, "Ничего не найдено — попробуйте другую орбиту поиска");
            } else {
                self.video_grid(u, &clips);
            }
            return;
        }
        if u.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.cursor = (self.cursor + 1).min(ids.len().saturating_sub(1));
        }
        if u.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.cursor = self.cursor.saturating_sub(1);
        }
        if u.input(|i| i.key_pressed(Key::Enter)) {
            self.remember_query();
            if !ids.is_empty() {
                let at = self.cursor.min(ids.len() - 1);
                self.start(ids.clone(), at, "Поиск");
            } else {
                self.go(pages[0]);
            }
        }
        if !ids.is_empty() {
            heading(
                u,
                if self.search_tab == 0 {
                    "Лучший результат"
                } else {
                    "Треки"
                },
            );
            self.search_row(u, &ids, 0);
        }
        for (kind, title) in [(2, "Артисты"), (3, "Альбомы"), (4, "Плейлисты")]
        {
            let group: Vec<_> = pages
                .iter()
                .copied()
                .filter(|p| matches!((kind, p), (2, Artist(_)) | (3, Album(_)) | (4, List(_))))
                .collect();
            if group.is_empty() {
                continue;
            }
            heading(u, title);
            for row in
                group
                    .chunks(columns(u))
                    .take(if self.search_tab == 0 { 1 } else { usize::MAX })
            {
                self.cards(u, row.to_vec(), false, 60 + kind);
            }
        }
        if ids.len() > 1 {
            heading(u, "Треки");
            for i in 1..ids.len() {
                self.search_row(u, &ids, i);
            }
        }
        if !clips.is_empty() {
            u.add_space(16.);
            self.video_grid(u, &clips);
        }
    }
}
