use super::*;
use Page::*;
const NAVIGATION: [(Page, &str, &str); 14] = [
    NAV[0],
    NAV[4],
    NAV[5],
    NAV[6],
    NAV[7],
    NAV[8],
    (Friends, "Музыка друзей", "user-round"),
    (Shelf(1), "Для вас", "radio"),
    NAV[1],
    (Search, "Поиск", "search"),
    NAV[9],
    NAV[10],
    NAV[2],
    NAV[3],
];
const STYLES: [&str; 20] = [
    "Поп",
    "Хип-хоп",
    "Рок",
    "Электроника",
    "Инди",
    "Метал",
    "Фолк",
    "Фонк",
    "Джаз",
    "Фанк",
    "Эмбиент",
    "Панк",
    "Альтернатива",
    "Классика",
    "R&B",
    "House",
    "Techno",
    "Lo-fi",
    "Hyperpop",
    "K-pop",
];
const TONES: [u32; 10] = [
    0xa836eb, 0x04bbba, 0xf537ac, 0xfb702b, 0x06bc71, 0x08bfeb, 0x3268fa, 0xd94768, 0x754af3,
    0x147690,
];
const DAYS: [&str; 7] = [
    "Открытия",
    "Новинки",
    "Плейлист дня 1",
    "Плейлист дня 2",
    "Плейлист дня 3",
    "Плейлист дня 4",
    "Плейлист дня 5",
];
const PEOPLE: [(&str, &str, usize); 6] = [
    ("Маша", "Ночные поездки", 96),
    ("Саша", "На повторе", 96),
    ("Лера", "Открытия", 93),
    ("Никита", "Звуки города", 93),
    ("Марина", "Мой вайб", 89),
    ("Ваня", "Долгий путь", 89),
];
#[derive(Clone, Copy)]
struct Move(usize, bool);
fn grip(u: &mut Ui, b: Rect, k: usize, home: bool) -> Option<usize> {
    let a = u
        .interact(
            b.with_max_x(b.left() + 36.),
            u.id().with(("handle", k, home)),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::Grab);
    icon(u, b.left() + 16., b.center().y, 16., "grip-vertical", MUTED);
    if a.drag_started() {
        a.dnd_set_drag_payload(Move(k, home));
    }
    if let Some(from) = DragAndDrop::payload::<Move>(u.ctx())
        && from.1 == home
        && u.rect_contains_pointer(b)
    {
        fill(u, b, 6., accent(u).gamma_multiply(0.13));
        if u.input(|i| i.pointer.any_released()) {
            return Some(from.0);
        }
    }
    None
}
pub(super) fn sort_nav(u: &mut Ui, d: &mut Design) {
    let mut change = None;
    for (i, &k) in d.categories.iter().enumerate() {
        let b = block(u, 39.);
        if let Some(j) = grip(u, b, i, false) {
            change = Some((j, i))
        }
        fit(
            u,
            b.with_min_x(b.left() + 40.).with_max_x(b.right() - 50.),
            NAVIGATION[k].1,
            14.,
            false,
            WHITE,
        );
        let mut show = !d.hidden.contains(&k);
        super::settings::toggle(u, b, &mut show);
        if show {
            d.hidden.retain(|&x| x != k)
        } else if !d.hidden.contains(&k) {
            d.hidden.push(k)
        }
    }
    if let Some((j, i)) = change {
        let x = d.categories.remove(j);
        d.categories.insert(i, x);
    }
}
fn child_view(u: &mut Ui, b: Rect) -> Ui {
    let mut v = u.new_child(UiBuilder::new().max_rect(b));
    v.set_clip_rect(b.intersect(u.clip_rect()));
    v
}
impl App {
    pub(super) fn nav_categories(&mut self, u: &mut Ui, nav: usize) -> f32 {
        let d = &self.s.settings.design;
        let r = u.max_rect();
        let wide = r.width() > 150.;
        let y = r.top() + 24.;
        if nav != 3
            && btn(
                u,
                if wide { r.left() + 24. } else { r.center().x },
                y,
                "list",
                "Свернуть или раскрыть",
                MUTED,
                21.,
            )
        {
            self.s.settings.collapsed = !self.s.settings.collapsed;
        }
        let top = if nav == 3 { r.top() + 6. } else { y + 22. };
        let end = if nav == 2 {
            top + (r.height() * 0.36).min(186.)
        } else {
            r.bottom() - 52.
        };
        let mut v = child(u, r.with_min_y(top).with_max_y(end), "category-list");
        let mut target = None;
        ScrollArea::vertical()
            .id_salt("left-nav")
            .show(&mut v, |v| {
                for (i, &j) in d
                    .categories
                    .iter()
                    .filter(|i| !d.hidden.contains(i))
                    .enumerate()
                {
                    if i == 8 {
                        let b = block(v, 13.);
                        fill(
                            v,
                            rect(b.left() + 12., b.center().y, b.width() - 24., 1.),
                            0.,
                            glass(20),
                        );
                    }
                    let (p, t, ic) = NAVIGATION[j];
                    let b = block(v, 43.).shrink(2.);
                    let a = hit(v, b);
                    let on = self.s.page == p;
                    if on || a.hovered() {
                        fill(
                            v,
                            b,
                            5.,
                            if on {
                                accent(v).gamma_multiply(0.14)
                            } else {
                                glass(17)
                            },
                        )
                    }
                    if on {
                        fill(
                            v,
                            rect(b.left(), b.center().y - 10., 3., 20.),
                            2.,
                            accent(v),
                        );
                    }
                    let labels = wide && d.labels;
                    icon(
                        v,
                        if labels { b.left() + 23. } else { b.center().x },
                        b.center().y,
                        d.icon,
                        ic,
                        if on { accent(v) } else { WHITE },
                    );
                    if labels {
                        fit(v, b.with_min_x(b.left() + 46.), t, 14., on, WHITE)
                    } else {
                        tip(&a, t)
                    }
                    if a.clicked() {
                        target = Some(p)
                    }
                }
            });
        if nav != 2 {
            let b = r.with_min_y(end);
            let a = hit(u, b);
            icon(
                u,
                if wide { b.left() + 25. } else { b.center().x },
                b.center().y,
                d.icon,
                "settings",
                MUTED,
            );
            if wide && d.labels {
                label(
                    u,
                    b.left() + 48.,
                    b.center().y,
                    "Настройки",
                    14.,
                    false,
                    MUTED,
                )
            }
            if a.vk_tip("Настройки").clicked() {
                target = Some(Settings);
            }
        } else {
            fill(
                u,
                rect(r.left() + 6., end, r.width() - 12., 1.),
                0.,
                glass(22),
            );
        }
        if let Some(p) = target {
            self.go(p);
            if p == Search {
                self.focus = Some("global");
            }
        }
        end + 3.
    }
    pub(super) fn edit_sections(&mut self, u: &mut Ui) {
        let mut change = None;
        let list = &mut self.s.settings.design.home;
        for (i, sec) in list.iter_mut().enumerate() {
            let b = block(u, if sec.id < 2 { 52. } else { 84. });
            if !u.is_rect_visible(b) {
                continue;
            }
            let r = b.with_max_y(b.top() + 44.);
            if let Some(j) = grip(u, b, i, true) {
                change = Some((j, i))
            }
            fit(
                u,
                r.with_min_x(b.left() + 38.).with_max_x(b.right() - 56.),
                section_name(sec.id),
                15.,
                true,
                WHITE,
            );
            super::settings::toggle(u, r, &mut sec.enabled);
            if sec.id >= 2 {
                let w = (b.width() - 10.) / 3.;
                let mut chip_at = |j: f32, t: &str| {
                    chip(
                        u,
                        rect(b.left() + j * (w + 5.), r.bottom(), w, 31.),
                        "",
                        t,
                        CARD,
                        MUTED,
                    )
                };
                if chip_at(0., ["Авто", "Плитка", "Список"][sec.format]) {
                    sec.format = (sec.format + 1) % 3;
                }
                if chip_at(1., &format!("Ряды · {}", sec.rows)) {
                    sec.rows = sec.rows % 4 + 1;
                }
                if chip_at(2., &format!("{} px", sec.size)) {
                    sec.size = if sec.size >= 206. {
                        126.
                    } else {
                        sec.size + 20.
                    };
                }
            }
        }
        if let Some((j, i)) = change {
            let s = list.remove(j);
            list.insert(i, s);
        }
    }
    pub(super) fn discovery_name(&self, p: Page) -> String {
        match p {
            Genre(k) => STYLES[k].into(),
            Pair(k) => format!("Вы и {} · {}%", PEOPLE[k].0, PEOPLE[k].2),
            Friends => "Музыка друзей".into(),
            Station(k) if k < 7 => DAYS[k].into(),
            Station(k) if (10..29).contains(&k) => {
                format!("Микс · {}", self.cat.artists[k - 10].name)
            }
            Station(k) if k >= 40 => section_name(k - 40).into(),
            _ => "Персональный микс".into(),
        }
    }
    pub(super) fn discover_ids(&self, p: Page) -> Vec<usize> {
        let id = if self.s.settings.design.history {
            self.s.play.id()
        } else {
            0
        };
        let seed = match p {
            Station(k) => k * 31,
            Genre(k) => k * 7,
            Pair(k) => k * 71,
            Friends => 43,
            _ => 0,
        } + self.s.mix.offset();
        let mut ids = Vec::new();
        for j in 0..COUNT {
            let x = (seed + j * 37) % COUNT;
            let t = &self.cat.tracks[x];
            let ok = match p {
                Genre(k) => {
                    t.genre
                        == [
                            1, 6, 5, 2, 7, 5, 7, 6, 10, 8, 10, 3, 3, 9, 11, 2, 2, 10, 1, 1,
                        ][k]
                }
                Station(k) if (10..29).contains(&k) => {
                    t.artist == k - 10 || t.artist == (k - 9) % 19 || t.artist == (k - 5) % 19
                }
                Station(46) => t.genre == self.cat.tracks[id].genre && x != id,
                Station(58) => self.s.library.contains(&x) && !self.s.history.contains(&x),
                Station(k @ 62..=65) => t.genre == [2, 10, 8, 9][k - 62],
                _ => true,
            };
            if ok && !self.s.hidden.contains(&x) {
                ids.push(x);
                if ids.len() == 48 {
                    break;
                }
            }
        }
        ids
    }
    pub(super) fn home(&mut self, u: &mut Ui) {
        if self.home_edit {
            heading(u, "Разделы главной");
            let b = block(u, 48.);
            if chip(
                u,
                b.with_min_x(b.center().x + 4.),
                "undo-2",
                "Восстановить",
                CARD,
                MUTED,
            ) {
                self.s.settings.design.home = sections();
            }
            if chip(
                u,
                b.with_max_x(b.center().x - 4.),
                "check",
                "Готово",
                CARD,
                accent(u),
            ) {
                self.home_edit = false;
            }
            self.edit_sections(u);
            return;
        }
        for s in self
            .s
            .settings
            .design
            .home
            .clone()
            .iter()
            .filter(|s| s.enabled)
        {
            match s.id {
                0 => {
                    self.hero(u, false);
                    u.add_space(if u.ctx().content_rect().height() < 660. {
                        14.
                    } else {
                        20.
                    })
                }
                1 => self.quick(u),
                _ => self.rail(u, s),
            }
        }
        let b = block(u, 58.);
        if chip(
            u,
            b.shrink(5.),
            "sliders-horizontal",
            "Изменить главную",
            CARD,
            MUTED,
        ) {
            self.home_edit = true;
            u.scroll_to_rect(
                u.min_rect().with_max_y(u.min_rect().top()),
                Some(Align::TOP),
            );
        }
    }
    fn rail(&mut self, u: &mut Ui, s: &Section) {
        let i = s.id;
        let rows = s.rows;
        let auto = s.format == 0;
        let algo = auto && matches!(i, 3 | 8 | 12 | 20);
        let pair = auto && matches!(i, 7 | 15);
        let tiles = auto && i == 5;
        let list = s.format == 2 || auto && matches!(i, 6 | 9 | 14 | 18 | 19 | 22..=25);
        let w = u.available_width();
        let width = if pair || list {
            (s.size + 120.).min(w)
        } else if tiles {
            s.size + 12.
        } else {
            s.size
        };
        let h = if list || pair {
            59.
        } else if algo {
            width * 1.25 + 8.
        } else if tiles {
            61.
        } else {
            width + 56.
        };
        let n: usize = match i {
            2 => self.s.history.len().min(30),
            3 => 7,
            5 => 20,
            7 | 15 if pair => 6 * rows,
            7 | 15 => 6,
            8 | 17 | 20 => 19,
            12 => 5,
            21 => 6,
            27 | 28 => 4,
            _ => 24,
        };
        let rows = if tiles {
            rows.max(20usize.div_ceil((w / (width + 12.)).max(1.) as usize))
                .min(5)
        } else {
            rows
        };
        let body = h * rows as f32 + if pair { 104. } else { 0. };
        let wide = (width + 12.) * n.div_ceil(rows) as f32 - 12. > w;
        let b = block(u, if i == 6 { 86. } else { 68. });
        let box_r = block(u, body);
        let extra = if i == 3 { Some(block(u, 47.)) } else { None };
        if !u.is_rect_visible(b.union(box_r).expand(48.)) {
            return;
        }
        let dest = match i {
            2 => History,
            7 | 15 => Friends,
            27 | 28 => Books,
            17 => Artists,
            13 | 26 => Albums,
            _ => Station(40 + i),
        };
        let y = b.top() + 37.;
        let right = b.right() - if wide { 80. } else { 0. };
        let txt = rect(
            b.left(),
            y - 20.,
            right - b.left() - if w > 540. { 126. } else { 0. },
            40.,
        );
        fit(u, txt, section_name(i), 22., true, WHITE);
        if hit(u, txt).clicked()
            || w > 540.
                && chip(
                    u,
                    rect(right - 125., y - 17., 125., 34.),
                    "",
                    "Показать все",
                    CLEAR,
                    MUTED,
                )
        {
            self.go(dest)
        }
        if i == 6 {
            let id = if self.s.settings.design.history {
                self.s.play.id()
            } else {
                0
            };
            fit(
                u,
                b.with_min_y(b.top() + 51.),
                &format!("{} · {}", self.cat.tracks[id].title, self.cat.artist(id)),
                13.,
                false,
                MUTED,
            )
        }
        let mut scroll = 0.;
        if wide {
            for (j, ic) in ["chevron-left", "chevron-right"].iter().enumerate() {
                let x = b.right() - 57. + j as f32 * 39.;
                fill(u, center(x, y, 30.), 15., CARD);
                if btn(u, x, y, ic, "Прокрутить", WHITE, 16.) {
                    scroll = if j == 0 { width + 12. } else { -width - 12. }
                }
            }
        }
        let ids = if i == 2 {
            self.s.history.clone()
        } else if i == 19 {
            self.s
                .history
                .iter()
                .copied()
                .chain(self.discover_ids(dest))
                .take(n)
                .collect()
        } else {
            self.discover_ids(dest)
        };
        let mut area = child(u, box_r, ("section", i));
        ScrollArea::horizontal()
            .id_salt(("strip", i))
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .auto_shrink([false, false])
            .show(&mut area, |v| {
                if scroll != 0. {
                    v.scroll_with_delta(vec2(scroll, 0.));
                }
                let r = v
                    .allocate_space(vec2((width + 12.) * n.div_ceil(rows) as f32 - 12., body))
                    .1;
                for j in 0..n.div_ceil(rows) {
                    let x = r.left() + j as f32 * (width + 12.);
                    if x > v.clip_rect().right() || x + width < v.clip_rect().left() {
                        continue;
                    }
                    let mut top = r.top();
                    if pair {
                        let k = j % 6;
                        let b = rect(x, top, width, 96.);
                        let (name, title, score) = PEOPLE[k];
                        fill(v, b, 8., color(TONES[(k + 6) % 10]).gamma_multiply(0.75));
                        side_gradient(v, b, CLEAR, black(125));
                        label(
                            v,
                            x + 12.,
                            top + 17.,
                            format!("{score}% совпадения"),
                            13.,
                            true,
                            WHITE,
                        );
                        label(v, x + 12., top + 43., title, 16., true, WHITE);
                        self.images
                            .draw(v, 42 + k, center(x + 23., top + 72., 24.), 12.);
                        label(v, x + 43., top + 72., name, 13., false, WHITE);
                        if hit(v, b).clicked() {
                            self.go(Pair(k))
                        }
                        top += 104.;
                    }
                    let friends = if pair {
                        self.discover_ids(Pair(j % 6))
                    } else {
                        vec![]
                    };
                    for row in 0..rows {
                        let k = j * rows + row;
                        if k >= n && !pair {
                            break;
                        }
                        let b = rect(x, top + h * row as f32, width, h - 5.);
                        if !v.is_rect_visible(b) {
                            continue;
                        }
                        if pair || list {
                            let tracks = if pair { &friends } else { &ids };
                            let idx = if pair { row } else { k };
                            if let Some(&id) = tracks.get(idx) {
                                fill(v, b, 6., glass(9));
                                let b = if i == 14 {
                                    mid(
                                        v,
                                        b.left() + 15.,
                                        b.center().y,
                                        (k + 1).to_string(),
                                        13.,
                                        true,
                                        MUTED,
                                    );
                                    b.with_min_x(b.left() + 28.)
                                } else {
                                    b
                                };
                                if self.small_track(v, b, id) {
                                    self.start(tracks.clone(), idx, section_name(i));
                                }
                            }
                        } else if tiles {
                            self.genre_tile(v, b, k)
                        } else if algo {
                            let dest = Station(match i {
                                3 => k,
                                12 => 2 + k,
                                _ => 10 + (k + if i == 20 { 5 } else { 0 }) % 19,
                            });
                            self.station_card(v, b, dest);
                        } else if let Some(&id) = ids.get(k) {
                            let p = match i {
                                17 => Artist(k),
                                27 => Album(84 + k),
                                28 => Album(80 + k),
                                13 | 26 | 11 => Album(self.cat.tracks[id].album),
                                21 => Station(k),
                                _ => dest,
                            };
                            let (art, t, sub) = match p {
                                Artist(a) => (
                                    self.cat.artists[a].photo,
                                    self.page_name(p),
                                    "Артист".into(),
                                ),
                                Album(a) => (
                                    self.cat.albums[a].cover,
                                    self.page_name(p),
                                    self.cat.artists[self.cat.albums[a].artist].name.to_owned(),
                                ),
                                _ => (
                                    self.cat.cover(id),
                                    if i == 21 {
                                        MOOD[k].into()
                                    } else {
                                        self.cat.tracks[id].title.clone()
                                    },
                                    self.cat.artist(id).to_owned(),
                                ),
                            };
                            let a = hit(v, b);
                            let cover = b.with_max_y(b.top() + width);
                            self.images
                                .draw(v, art, cover, if i == 17 { width / 2. } else { 9. });
                            fit(
                                v,
                                rect(x, cover.bottom() + 5., width, 22.),
                                &t,
                                15.,
                                true,
                                WHITE,
                            );
                            fit(
                                v,
                                rect(x, cover.bottom() + 26., width, 20.),
                                &sub,
                                13.,
                                false,
                                MUTED,
                            );
                            let link = matches!(p, Album(_) | Artist(_));
                            let play_now = a.hovered()
                                && play(v, cover.right() - 27., cover.bottom() - 27., 38., false);
                            if play_now || a.clicked() {
                                if i == 21 {
                                    self.s.mix.mood = k + 1;
                                    self.start(self.cat.recommend(&self.s), 0, t)
                                } else if link {
                                    if play_now {
                                        self.start(self.ids_for(p), 0, t)
                                    } else {
                                        self.go(p)
                                    }
                                } else {
                                    self.start(ids.clone(), k, section_name(i))
                                }
                            }
                            if a.secondary_clicked() {
                                self.popup(
                                    if link {
                                        Menu::Collection(p)
                                    } else {
                                        Menu::Track(id)
                                    },
                                    a.hover_pos().unwrap_or(b.center()),
                                );
                            }
                        }
                    }
                }
            });
        if let Some(b) = extra
            && chip(
                u,
                rect(b.left(), b.top() + 6., 239., 36.),
                "sliders-horizontal",
                "Настроить рекомендации",
                CARD,
                WHITE,
            )
        {
            self.dialog = Some(Dialog::Mix);
            self.draft = self.s.mix;
        }
    }
    fn genre_tile(&mut self, u: &mut Ui, b: Rect, k: usize) {
        fill(
            u,
            b,
            7.,
            color(TONES[k % 10]).gamma_multiply(if k < 10 { 0.77 } else { 0.55 }),
        );
        side_gradient(u, b, black(79), CLEAR);
        for i in 0..9 {
            let x = b.right() - 7. - i as f32 * 5.;
            let h = 12. + 20. * (i as f32 * 0.56 + k as f32).sin().abs();
            fill(u, rect(x, b.center().y - h / 2., 3., h), 2., glass(47));
        }
        label(u, b.left() + 13., b.center().y, STYLES[k], 15., true, WHITE);
        let a = hit(u, b);
        if a.hovered() {
            line(u, b, 7., glass(98))
        }
        if a.clicked() {
            self.go(Genre(k))
        }
    }
    pub(super) fn station_art(&self, u: &Ui, b: Rect, k: usize) {
        let artist = k >= 10;
        let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|x| x as f32 / 255.);
        let colors = if artist {
            [rgb(color(0x0622bc)), rgb(color(0x11acff))]
        } else {
            [
                rgb(color(TONES[k])),
                rgb(color(
                    [
                        0xea16f4, 0x24e6fa, 0xd584fb, 0xff38aa, 0x20ee80, 0x079bc4, 0x68bbff,
                    ][k],
                )),
            ]
        };
        self.shader
            .draw(u, b, [k as f32 * 1.72, -1., 0., 9.], colors, [0.; 4]);
        icon(
            u,
            b.center().x,
            b.center().y,
            b.width() * 0.32,
            "audio-lines",
            glass(if b.width() > 220. { 200 } else { 0 }),
        );
    }
    fn station_card(&mut self, u: &mut Ui, b: Rect, p: Page) {
        let Station(k) = p else { return };
        let artist = k >= 10;
        self.station_art(u, b, k);
        let x = b.left() + 12.;
        let y = b.top() + 12.;
        let txt = rect(x, y, b.width() - 21., 25.);
        if artist {
            let a = k - 10;
            fit(u, txt, &self.cat.artists[a].name, 16., true, WHITE);
            for (i, j) in [1, 5].iter().enumerate() {
                fit(
                    u,
                    txt.translate(vec2(0., 23. + 18. * i as f32)),
                    &self.cat.artists[(a + j) % 19].name,
                    12.,
                    false,
                    glass(205),
                )
            }
            let w = b.width() * 0.79;
            let v = child_view(u, b);
            self.images.draw(
                &v,
                self.cat.artists[a].photo,
                center(b.center().x, b.bottom() - w * 0.32, w),
                w / 2.,
            );
        } else {
            fit(u, txt, DAYS[k], 16., true, WHITE);
        }
        icon(u, x + 8., b.bottom() - 20., 19., "audio-lines", WHITE);
        let a = hit(u, b);
        if u.rect_contains_pointer(b) && play(u, b.right() - 29., b.bottom() - 29., 41., false) {
            self.start(self.ids_for(p), 0, self.page_name(p));
        } else if a.clicked() {
            self.go(p)
        } else if a.secondary_clicked() {
            self.popup(Menu::Collection(p), a.hover_pos().unwrap_or(b.center()))
        }
    }
    pub(super) fn discover_page(&mut self, u: &mut Ui, p: Page) {
        let name = self.discovery_name(p);
        let ids = self.discover_ids(p);
        let k = match p {
            Genre(k) | Station(k) | Pair(k) => k,
            _ => 6,
        };
        let b = block(u, 154.);
        fill(u, b, 10., color(TONES[k % 10]).gamma_multiply(0.55));
        gradient(u, b, CLEAR, black(153));
        let mut x = b.left() + 20.;
        if let Pair(i) = p {
            for (j, id) in [self.s.user.photo, 42 + i].into_iter().enumerate() {
                self.images.draw(
                    u,
                    id,
                    center(x + 29. + j as f32 * 43., b.top() + 45., 58.),
                    29.,
                )
            }
            x += 118.;
        }
        fit(
            u,
            rect(x, b.top() + 16., b.right() - x - 8., 45.),
            &name,
            28.,
            true,
            WHITE,
        );
        label(
            u,
            x,
            b.top() + 73.,
            if matches!(p, Pair(_) | Friends) {
                "Демонстрационные профили"
            } else {
                "Персональная подборка"
            },
            13.,
            false,
            glass(192),
        );
        if chip(
            u,
            rect(b.left() + 18., b.bottom() - 53., 145., 38.),
            "play",
            "Слушать",
            WHITE,
            BASE,
        ) {
            self.start(ids.clone(), 0, &name)
        }
        if chip(
            u,
            rect(b.left() + 175., b.bottom() - 53., 167., 38.),
            "list-plus",
            "Сохранить",
            CARD,
            WHITE,
        ) {
            self.open_edit(None);
            self.edit.name = name.clone();
            self.edit.tracks = ids.clone();
        }
        let pair = matches!(p, Pair(_));
        if p == Friends {
            self.rail(u, &sections()[7]);
        }
        if p == Station(45) {
            heading(u, "Все жанры");
            self.rail(u, &sections()[5]);
            return;
        }
        if matches!(p, Genre(_) | Pair(_)) {
            heading(
                u,
                if pair {
                    "Совместный плейлист"
                } else {
                    "Популярные треки"
                },
            );
            self.preview(u, &ids, 3, &name);
            heading(
                u,
                if pair {
                    "Общие артисты"
                } else {
                    "Исполнители"
                },
            );
            self.cards(
                u,
                ids.iter()
                    .take(8)
                    .map(|&id| Artist(self.cat.tracks[id].artist))
                    .collect(),
                false,
                110,
            );
            heading(
                u,
                if pair {
                    "Общие жанры"
                } else {
                    "Похожие жанры"
                },
            );
            let b = block(u, 62.);
            let n = (b.width() / 154.).clamp(2., 6.) as usize;
            for i in 0..n {
                let w = b.width() / n as f32;
                self.genre_tile(
                    u,
                    rect(b.left() + i as f32 * w, b.top(), w - 8., 56.),
                    (k + 1 + i * 3) % 20,
                );
            }
            if !pair {
                for (i, t) in ["Новые релизы", "Альбомы"].iter().enumerate() {
                    heading(u, t);
                    self.cards(
                        u,
                        ids.iter()
                            .skip(8 * i)
                            .take(8)
                            .map(|&id| Album(self.cat.tracks[id].album))
                            .collect(),
                        false,
                        111 + i,
                    );
                }
                heading(u, "Подборки");
                let b = block(u, 48.);
                for (i, day) in DAYS.iter().take(2).enumerate() {
                    let w = b.width() * 0.5;
                    if chip(
                        u,
                        rect(b.left() + i as f32 * w, b.top(), w - 6., 40.),
                        "radio",
                        day,
                        CARD,
                        WHITE,
                    ) {
                        self.go(Station(i))
                    }
                }
            }
        }
        heading(u, "Рекомендации");
        for (j, &id) in ids.iter().enumerate() {
            let b = block(u, 58.);
            if u.is_rect_visible(b) && self.small_track(u, b, id) {
                self.start(ids.clone(), j, &name)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Real VK data UI (used when cat.real == true)
// ---------------------------------------------------------------------------
enum RealHomeItem {
    Track(usize),
    Playlist(usize),
    Artist(usize),
    Mix(String),
    Album(usize),
    Link(usize),
}

// Quick-access URLs vary by account and may include a private album key.
// Match the catalog action before the generic VK album / web handlers.
fn library_shortcut(title: &str, destination: &str) -> Option<Page> {
    if !destination.is_empty() && !crate::vk::vk_url(destination) {
        return None;
    }
    match title.trim().to_lowercase().as_str() {
        "мои треки" | "my tracks" | "my songs" => Some(Page::Tracks),
        "недавнее" | "недавно слушали" | "recent" | "recently played" => {
            Some(Page::History)
        }
        _ => None,
    }
}

#[test]
fn catalog_shortcuts_stay_in_wavely() {
    assert_eq!(
        library_shortcut("Мои треки", "https://vk.ru/music?section=mine"),
        Some(Page::Tracks)
    );
    assert_eq!(
        library_shortcut(" Недавнее ", "https://vk.com/music/album/-1_2"),
        Some(Page::History)
    );
    assert_eq!(library_shortcut("Recently played", ""), Some(Page::History));
    assert_eq!(library_shortcut("Мои треки", "friend:1"), None);
    assert_eq!(
        library_shortcut("Другой альбом", "https://vk.ru/music/album/-1_2"),
        None
    );
}

fn real_block_title(
    rb: &super::RealHomeBlock,
    has_tracks: bool,
    has_playlists: bool,
    has_artists: bool,
) -> String {
    let t = rb.title.trim();
    if !t.is_empty() {
        return t.to_string();
    }
    let mapped = match rb.data_type.as_str() {
        "music_recommended_playlists" | "music_recommended_playlists_compact" => {
            "Рекомендуемые плейлисты"
        }
        "music_mixes" | "mix" => "Миксы",
        "music_artists" => "Артисты для вас",
        "music_new_releases" | "new_releases" => "Новинки",
        "music_chart" => "Чарт VK Музыки",
        "music_recent" | "recent" => "Недавно слушали",
        "links" => "Быстрый доступ",
        "catalog_banners" => "В центре внимания",
        "audio_books" => "Аудиокниги",
        "radiostations" => "Радио",
        "music_friends" => "Музыка друзей",
        "music_popular" | "popular" => "Популярное сейчас",
        "music_selections" => "Подборки",
        "music_podcasts" | "podcasts" => "Подкасты",
        _ => "",
    };
    if !mapped.is_empty() {
        return mapped.to_string();
    }
    if !rb.mix_ids.is_empty() {
        "Миксы".into()
    } else if has_tracks {
        "Для вас".into()
    } else if has_playlists {
        "Плейлисты".into()
    } else if has_artists {
        "Артисты".into()
    } else {
        String::new()
    }
}

impl App {
    pub(super) fn real_placeholder(&mut self, u: &mut Ui, text: &str) {
        let b = block(u, 96.);
        let _ = b;
        empty(u, text);
    }

    pub(super) fn hero_real(&mut self, u: &mut Ui, personal: bool) {
        let d = self.s.settings.design.clone();
        let h = if personal {
            180.
        } else if d.tiny {
            204.
        } else if d.mix_height > 0. {
            d.mix_height.max(220.)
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
        if !personal {
            let shade = black(68);
            side_gradient(u, r.with_max_x(r.left() + r.width() * 0.32), shade, CLEAR);
            side_gradient(u, r.with_min_x(r.right() - r.width() * 0.32), CLEAR, shade);
            gradient(u, r.with_max_y(r.center().y), black(34), black(8));
            gradient(u, r.with_min_y(r.center().y), black(8), self.bg());
        }
        let active = self.s.play.queue.source == "VK Микс";
        let on = active && self.s.play.playing;
        let x = r.center().x;
        let y = if personal {
            r.center().y - 22.
        } else {
            r.center().y - if d.subtitle { 57. } else { 42. }
        };
        let small = h < 245.;
        if personal {
            mid(u, x + 38., y - 13., "Микс по моей музыке", 22., true, WHITE);
            mid(
                u,
                x + 38.,
                y + 15.,
                "Рекомендации VK Музыки",
                14.,
                false,
                glass(212),
            );
        } else {
            mid(
                u,
                x,
                y + if small { 46. } else { 60. },
                "VK Микс",
                if small { 27. } else { 36. },
                true,
                WHITE,
            );
            if d.subtitle {
                mid(
                    u,
                    x,
                    y + if small { 74. } else { 93. },
                    "Музыкальные рекомендации для вас",
                    15.,
                    false,
                    glass(231),
                );
            }
        }
        if play(
            u,
            if personal { x - 132. } else { x },
            y,
            if small { 48. } else { 62. },
            on,
        ) {
            if active && !self.browse.mix.restart {
                self.toggle()
            } else {
                self.start_vk_mix()
            }
        }
        let cy = if personal {
            y + 62.
        } else {
            y + match (small, d.subtitle) {
                (true, true) => 114.,
                (true, false) => 89.,
                (false, true) => 144.,
                _ => 113.,
            }
        };
        let b = rect(x - 76., cy - 19., 152., 38.);
        let a = hit(u, b);
        let t = hover(u, &a);
        fill(u, b, 12., glass((30. + t * 22.) as u8));
        icon(u, x - 51., cy, 18., "sliders-horizontal", WHITE);
        mid(u, x + 13., cy, "Настроить", 15., true, WHITE);
        if a.clicked() {
            self.configure_mix()
        }
    }

    pub(super) fn home_real(&mut self, u: &mut Ui) {
        self.hero_real(u, false);
        u.add_space(18.);

        if let Some(err) = self.home_error.clone() {
            let b = block(u, 70.);
            fit(
                u,
                rect(b.left(), b.top(), b.width() - 170., 40.),
                &err,
                14.,
                false,
                MUTED,
            );
            if chip(
                u,
                rect(b.right() - 150., b.top(), 150., 38.),
                "refresh-cw",
                "Повторить",
                CARD,
                WHITE,
            ) {
                self.home_error = None;
                self.backend.load_home();
            }
            u.add_space(8.);
        } else if !self.home_loaded {
            let _ = block(u, 26.);
            fit(
                u,
                rect(u.cursor().min.x, u.cursor().min.y, u.available_width(), 24.),
                &"Загружаем вашу музыку…".to_string(),
                14.,
                false,
                MUTED,
            );
            let _ = block(u, 30.);
        }

        // Recently played (real local history).
        let history: Vec<usize> = self
            .s
            .history
            .iter()
            .copied()
            .filter(|&id| id != 0 && id < self.cat.tracks.len())
            .take(18)
            .collect();
        if !history.is_empty() {
            self.real_track_rail(u, "Недавно слушали", &history, "Недавно слушали");
        }

        // My tracks quick rail while the library is present.
        let lib: Vec<usize> = self.s.ordered_library().into_iter().take(24).collect();
        if !lib.is_empty() {
            self.real_track_rail(u, "Мои треки", &lib, "Мои треки");
        }

        let mut albums = Vec::new();
        for &id in &history {
            let a = self.cat.tracks[id].album;
            if a != 0
                && self.cat.albums.get(a).is_some_and(|x| x.vk_id.is_some())
                && !albums.contains(&a)
            {
                albums.push(a);
            }
        }
        if albums.len() >= 2 {
            u.push_id("recent-albums", |v| {
                self.catalog_rails(
                    v,
                    vec![RealHomeBlock {
                        title: "Альбомы из истории".into(),
                        album_indices: albums,
                        ..Default::default()
                    }],
                )
            });
        }
        self.catalog_rails(u, self.home_blocks.clone());
    }
    fn catalog_heading(u: &mut Ui, title: &str, count: usize) -> f32 {
        let head = block(u, 62.);
        let mut shift = 0.;
        if count as f32 * 176. - 12. > head.width() {
            let step = (head.width() / 176.).floor().max(1.) * 176.;
            if btn(
                u,
                head.right() - 52.,
                head.top() + 29.,
                "chevron-left",
                "Назад",
                MUTED,
                18.,
            ) {
                shift = step;
            }
            if btn(
                u,
                head.right() - 16.,
                head.top() + 29.,
                "chevron-right",
                "Далее",
                MUTED,
                18.,
            ) {
                shift = -step;
            }
        }
        fit(
            u,
            rect(head.left(), head.top() + 14., head.width() - 80., 30.),
            title,
            22.,
            true,
            WHITE,
        );
        shift
    }
    pub(super) fn catalog_rails(&mut self, u: &mut Ui, blocks: Vec<RealHomeBlock>) {
        let mut shown = 0usize;
        for (bi, rb) in blocks.iter().enumerate() {
            let friends: Vec<_> = rb
                .links
                .iter()
                .filter(|(_, l)| l.destination.starts_with("friend:"))
                .collect();
            if !friends.is_empty() {
                heading(u, "Музыка друзей");
                for (art, link) in friends {
                    let row = block(u, 62.);
                    if !u.is_rect_visible(row) {
                        continue;
                    }
                    let a = hit(u, row);
                    if a.hovered() {
                        fill(u, row, 10., CARD);
                    }
                    if *art != crate::images::NO_ART {
                        self.images.draw(
                            u,
                            *art,
                            rect(row.left() + 8., row.top() + 6., 50., 50.),
                            25.,
                        );
                    }
                    fit(
                        u,
                        row.with_min_x(row.left() + 72.),
                        &link.title,
                        16.,
                        true,
                        WHITE,
                    );
                    if a.clicked() {
                        self.browse.detail = Some((link.destination.clone(), link.title.clone()));
                    }
                }
                shown += 1;
            }
            let clips: Vec<_> = rb
                .links
                .iter()
                .filter(|(_, l)| l.destination.starts_with("video:"))
                .cloned()
                .collect();
            if !clips.is_empty() {
                self.video_grid(u, &clips);
                shown += 1;
            }
            let mut items: Vec<RealHomeItem> = (0..rb.links.len())
                .filter(|&i| {
                    !rb.links[i].1.destination.starts_with("video:")
                        && !rb.links[i].1.destination.starts_with("friend:")
                })
                .map(RealHomeItem::Link)
                .collect();
            items.extend(rb.album_indices.iter().copied().map(RealHomeItem::Album));
            if rb.track_ids.is_empty() && !rb.mix_ids.is_empty() {
                for m in rb.mix_ids.iter().take(8) {
                    items.push(RealHomeItem::Mix(m.clone()));
                }
            }
            {
                for id in rb.track_ids.iter().take(80) {
                    items.push(RealHomeItem::Track(*id));
                }
            }
            {
                for idx in rb.playlist_indices.iter() {
                    if *idx < self.s.playlists.len() {
                        items.push(RealHomeItem::Playlist(*idx));
                    }
                }
            }
            {
                for idx in rb.artist_indices.iter().take(60) {
                    items.push(RealHomeItem::Artist(*idx));
                }
            }
            if items.is_empty() {
                continue;
            }
            let title = real_block_title(
                rb,
                !rb.track_ids.is_empty(),
                !rb.playlist_indices.is_empty() || !rb.album_indices.is_empty(),
                !rb.artist_indices.is_empty(),
            );
            if title.is_empty() {
                continue;
            }
            shown += 1;
            let shift = Self::catalog_heading(u, &title, items.len());
            let card_w = 164.0_f32;
            let gap = 12.0_f32;
            let h = card_w + 62.;
            let box_r = block(u, h);
            let mut area = child(u, box_r, ("real-rail", bi));
            ScrollArea::horizontal()
                .id_salt(("real-strip", bi))
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .auto_shrink([false, false])
                .show(&mut area, |v| {
                    if shift != 0. {
                        v.scroll_with_delta(vec2(shift, 0.));
                    }
                    let total_w = items.len() as f32 * (card_w + gap) - gap;
                    let r = v.allocate_space(vec2(total_w.max(card_w), h)).1;
                    for (k, item) in items.iter().enumerate() {
                        let card = rect(
                            r.left() + k as f32 * (card_w + gap),
                            r.top(),
                            card_w,
                            card_w + 48.,
                        );
                        if !v.is_rect_visible(card) {
                            continue;
                        }
                        let cover = rect(card.left(), card.top(), card_w, card_w);
                        let a = hit(v, card);
                        match item {
                            RealHomeItem::Track(id) => {
                                let id = *id;
                                if id >= self.cat.tracks.len() {
                                    continue;
                                }
                                let art = self.cat.cover(id);
                                let t = self.cat.tracks[id].title.clone();
                                let sub = self.cat.artist(id).to_string();
                                self.images.draw(v, art, cover, 9.);
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 7., card_w, 22.),
                                    &t,
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 29., card_w, 20.),
                                    &sub,
                                    12.5,
                                    false,
                                    MUTED,
                                );
                                let playing = self.s.play.id() == id && self.s.play.playing;
                                let hover_play = track_button(v, &a, cover, playing);
                                let idx = rb.track_ids.iter().position(|x| *x == id).unwrap_or(0);
                                if hover_play || a.clicked() {
                                    if hover_play && self.s.play.id() == id {
                                        self.toggle();
                                    } else {
                                        self.start(rb.track_ids.clone(), idx, title.clone());
                                    }
                                }
                                if a.secondary_clicked() {
                                    self.popup(
                                        Menu::Track(id),
                                        a.hover_pos().unwrap_or(card.center()),
                                    );
                                }
                            }
                            RealHomeItem::Link(idx) => {
                                let (art, l) = &rb.links[*idx];
                                if *art == crate::images::NO_ART {
                                    fill(v, cover, 10., CARD);
                                    icon(
                                        v,
                                        cover.center().x,
                                        cover.center().y,
                                        39.,
                                        "music",
                                        accent(v),
                                    );
                                } else {
                                    self.images.draw(v, *art, cover, 9.);
                                }
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 7., card_w, 22.),
                                    &l.title,
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                let internal = l.destination.starts_with("peer:")
                                    || l.destination.starts_with("friend:");
                                let artist = crate::vk::artist_link(&l.destination);
                                let album = crate::vk::album_link(&l.destination);
                                let route = crate::vk::catalog_route(&l.destination);
                                let web = route.is_none() && crate::vk::vk_url(&l.destination);
                                let local = library_shortcut(&l.title, &l.destination);
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 29., card_w, 20.),
                                    if local == Some(Page::Tracks) {
                                        "Моя музыка"
                                    } else if local == Some(Page::History) {
                                        "История прослушивания"
                                    } else if l.subtitle.is_empty() {
                                        if artist.is_some() {
                                            "Артист"
                                        } else if album.is_some() {
                                            "Альбом"
                                        } else if web {
                                            "Открыть в VK ↗"
                                        } else {
                                            "Поиск"
                                        }
                                    } else {
                                        &l.subtitle
                                    },
                                    12.5,
                                    false,
                                    MUTED,
                                );
                                if a.vk_tip(if local.is_some() {
                                    "Открыть в Wavely"
                                } else if artist.is_some() {
                                    "Открыть артиста"
                                } else if album.is_some() {
                                    "Открыть альбом"
                                } else if internal || route.is_some() {
                                    "Открыть музыку"
                                } else if web {
                                    "Открыть раздел VK в браузере"
                                } else {
                                    "Найти в VK Музыке"
                                })
                                .clicked()
                                {
                                    if let Some(page) = local {
                                        self.go(page);
                                    } else if let Some(slug) = artist {
                                        self.open_artist_link(
                                            slug,
                                            l.title.clone(),
                                            l.image.clone(),
                                        );
                                    } else if let Some(mut pl) = album {
                                        pl.title = l.title.clone();
                                        pl.cover_url = l.image.clone();
                                        let index = self.upsert_playlist(&pl);
                                        self.go(Page::List(index));
                                    } else if let Some(route) = route {
                                        if !matches!(self.s.page, Page::Explore | Page::Books | Page::Kids | Page::Friends) {
                                            self.go(Page::Explore);
                                        }
                                        self.browse.detail = Some((route, l.title.clone()));
                                    } else if internal {
                                        self.browse.detail =
                                            Some((l.destination.clone(), l.title.clone()))
                                    } else if web {
                                        v.ctx().open_url(OpenUrl::new_tab(&l.destination))
                                    } else {
                                        self.s.query = l.title.clone();
                                        self.search_tab = 0;
                                        self.go(Page::Search)
                                    }
                                }
                            }
                            RealHomeItem::Album(idx) => {
                                self.resolve_title(Page::Album(*idx));
                                let p = Page::Album(*idx);
                                let al = &self.cat.albums[*idx];
                                self.images.draw(v, al.cover, cover, 9.);
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 6., card_w, 22.),
                                    &al.name,
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 28., card_w, 20.),
                                    &self.cat.artists[al.artist].name,
                                    13.,
                                    false,
                                    MUTED,
                                );
                                if a.clicked() {
                                    self.go(p)
                                }
                                if a.secondary_clicked() {
                                    self.popup(
                                        Menu::Collection(p),
                                        a.hover_pos().unwrap_or(card.center()),
                                    )
                                }
                            }
                            RealHomeItem::Playlist(idx) => {
                                let idx = *idx;
                                if idx >= self.s.playlists.len() {
                                    continue;
                                }
                                self.resolve_title(Page::List(idx));
                                let art = self.s.playlists[idx].cover;
                                let t = self.s.playlists[idx].name.clone();
                                let sub = self.s.playlists[idx].count_label();
                                self.images.draw(v, art, cover, 9.);
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 7., card_w, 22.),
                                    &t,
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 29., card_w, 20.),
                                    &sub,
                                    12.5,
                                    false,
                                    MUTED,
                                );
                                if a.clicked() {
                                    self.go(Page::List(idx));
                                }
                                if a.secondary_clicked() {
                                    self.popup(
                                        Menu::Collection(Page::List(idx)),
                                        a.hover_pos().unwrap_or(card.center()),
                                    );
                                }
                            }
                            RealHomeItem::Artist(idx) => {
                                let idx = *idx;
                                if idx >= self.cat.artists.len() {
                                    continue;
                                }
                                let art = self.cat.artists[idx].photo;
                                let t = self.cat.artists[idx].name.clone();
                                self.images.draw(v, art, cover, card_w / 2.);
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 7., card_w, 22.),
                                    &t,
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 29., card_w, 20.),
                                    "Артист",
                                    12.5,
                                    false,
                                    MUTED,
                                );
                                if a.clicked() {
                                    self.go(Page::Artist(idx));
                                }
                                if a.secondary_clicked() {
                                    self.popup(
                                        Menu::Collection(Page::Artist(idx)),
                                        a.hover_pos().unwrap_or(card.center()),
                                    );
                                }
                            }
                            RealHomeItem::Mix(mix_id) => {
                                fill(v, cover, 9., crate::ui::kit::glass(18));
                                self.station_art(v, cover, 0);
                                icon(
                                    v,
                                    cover.center().x,
                                    cover.center().y,
                                    cover.width() * 0.34,
                                    "audio-lines",
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 7., card_w, 22.),
                                    "VK Микс",
                                    14.5,
                                    true,
                                    WHITE,
                                );
                                fit(
                                    v,
                                    rect(card.left(), cover.bottom() + 29., card_w, 20.),
                                    &format!(
                                        "Персональный микс {}",
                                        if mix_id.is_empty() { "" } else { "VK" }
                                    ),
                                    12.5,
                                    false,
                                    MUTED,
                                );
                                if a.clicked() {
                                    self.start_mix_id(mix_id.clone());
                                }
                            }
                        }
                    }
                });
            u.add_space(10.);
        }
        if self.home_loaded && shown == 0 && self.home_error.is_none() {
            let _ = block(u, 18.);
            empty(u, "В VK пока нет персональных подборок для этого аккаунта");
        }
    }

    fn real_track_rail(&mut self, u: &mut Ui, title: &str, ids: &[usize], source: &str) {
        if ids.is_empty() {
            return;
        }
        let shift = Self::catalog_heading(u, title, ids.len());
        let card_w = 164.0_f32;
        let gap = 12.0_f32;
        let h = card_w + 62.;
        let box_r = block(u, h);
        let mut area = child(u, box_r, ("real-track-rail", title));
        ScrollArea::horizontal()
            .id_salt(("real-track-strip", title))
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .auto_shrink([false, false])
            .show(&mut area, |v| {
                if shift != 0. {
                    v.scroll_with_delta(vec2(shift, 0.));
                }
                let total_w = ids.len() as f32 * (card_w + gap) - gap;
                let r = v.allocate_space(vec2(total_w.max(card_w), h)).1;
                for (k, &id) in ids.iter().enumerate() {
                    if id >= self.cat.tracks.len() {
                        continue;
                    }
                    let progress = if title == "Недавно слушали" && self.motion() {
                        self.browse
                            .changed
                            .map_or(1., |at| ease((self.now - at) as f32 / self.duration(0.78)))
                    } else {
                        1.
                    };
                    let old = self.browse.previous.iter().position(|&x| x == id);
                    let from = old.unwrap_or(k);
                    let entering = old.is_none() && k == 0;
                    if progress < 1. {
                        v.ctx().request_repaint();
                    }
                    let card = rect(
                        r.left() + lerp(from as f32..=k as f32, progress) * (card_w + gap),
                        r.top() + if entering { (1. - progress) * 14. } else { 0. },
                        card_w,
                        card_w + 48.,
                    );
                    if !v.is_rect_visible(card) {
                        continue;
                    }
                    let cover = rect(card.left(), card.top(), card_w, card_w);
                    let mut tile = child(v, card, ("recent", id));
                    if entering {
                        tile.multiply_opacity(progress)
                    }
                    let v = &mut tile;
                    let art = self.cat.cover(id);
                    let t = self.cat.tracks[id].title.clone();
                    let sub = self.cat.artist(id).to_string();
                    self.images.draw(v, art, cover, 9.);
                    fit(
                        v,
                        rect(card.left(), cover.bottom() + 7., card_w, 22.),
                        &t,
                        14.5,
                        true,
                        WHITE,
                    );
                    fit(
                        v,
                        rect(card.left(), cover.bottom() + 29., card_w, 20.),
                        &sub,
                        12.5,
                        false,
                        MUTED,
                    );
                    let a = hit(v, card);
                    let playing = self.s.play.id() == id && self.s.play.playing;
                    let hover_play = track_button(v, &a, cover, playing);
                    if hover_play || a.clicked() {
                        if hover_play
                            && self.s.play.id() == id
                            && self.s.play.queue.source == source
                        {
                            self.toggle();
                        } else if source == "Мои треки" {
                            self.start(self.s.ordered_library(), k, source);
                        } else {
                            self.start(ids.to_vec(), k, source);
                        }
                    }
                    if a.secondary_clicked() {
                        self.popup(Menu::Track(id), a.hover_pos().unwrap_or(card.center()));
                    }
                }
            });
        u.add_space(10.);
    }
}

fn track_button(u: &Ui, a: &Response, cover: Rect, playing: bool) -> bool {
    let pos = cover.right_bottom() - vec2(26., 26.);
    let t = hover(u, a);
    if t > 0. {
        let press = if a.is_pointer_button_down_on() {
            0.94
        } else {
            1.
        };
        let radius = 18. * (0.9 + 0.1 * t) * press;
        u.painter()
            .circle_filled(pos, radius, WHITE.gamma_multiply(t));
        glyph(u, pos, radius, playing, BASE.gamma_multiply(t));
    }
    a.clicked()
        && a.interact_pointer_pos()
            .is_some_and(|p| p.distance(pos) <= 22.)
}
