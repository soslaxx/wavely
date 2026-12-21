use super::*;
use Menu::*;
#[derive(Default)]
pub(super) struct Popups {
    stack: Vec<Level>,
    query: String,
    prefix: String,
    typed: f64,
    hover: Option<(usize, usize, f64)>,
    focus: bool,
    closing: Option<f64>,
}
#[derive(Clone, Copy)]
struct Level {
    menu: Menu,
    pos: Pos2,
    index: usize,
    start: f64,
}
impl Popups {
    pub(super) fn depth(&self) -> usize {
        self.stack.len()
    }
    pub(super) fn fading(&self) -> bool {
        self.closing.is_some()
    }
    pub fn open(&mut self, now: f64) {
        *self = Self {
            typed: now,
            focus: true,
            ..Default::default()
        };
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Sub(Menu),
    Run(usize),
    Link(Page),
    Prefs(usize),
    Header,
    Rule,
    Search,
}
#[derive(Clone)]
struct Item {
    ic: &'static str,
    text: String,
    key: String,
    action: Action,
    checked: bool,
    art: Option<usize>,
}
fn row(ic: &'static str, t: impl Into<String>, action: Action) -> Item {
    Item {
        ic,
        text: t.into(),
        action,
        checked: false,
        key: String::new(),
        art: None,
    }
}
fn cmd(ic: &'static str, t: impl Into<String>, id: usize) -> Item {
    row(ic, t, Action::Run(id))
}
fn group(ic: &'static str, t: &str, m: Menu) -> Item {
    row(ic, t, Action::Sub(m))
}
fn sep() -> Item {
    row("", "", Action::Rule)
}
fn head(t: impl Into<String>) -> Item {
    row("", t, Action::Header)
}
impl Item {
    fn mark(mut self, b: bool) -> Self {
        self.checked = b;
        self
    }
    fn key(mut self, s: &str) -> Self {
        self.key = s.into();
        self
    }
    fn selectable(&self) -> bool {
        !matches!(self.action, Action::Header | Action::Rule | Action::Search)
    }
    fn height(&self, h: f32) -> f32 {
        match self.action {
            Action::Rule => 13.,
            Action::Header => 32.,
            Action::Search => 46.,
            _ => h,
        }
    }
}
fn place(anchor: Pos2, size: Vec2, screen: Rect, parent: Option<Rect>) -> Rect {
    let mut x = anchor.x;
    if x + size.x > screen.right() - 6. {
        x = parent.map_or(anchor.x, |r| r.left() + 2.) - size.x;
    }
    let min = pos2(
        x.clamp(6., (screen.right() - size.x - 6.).max(6.)),
        anchor.y.clamp(6., (screen.bottom() - size.y - 6.).max(6.)),
    );
    Rect::from_min_size(min, size)
}
impl App {
    fn entries(&self, m: Menu, q: &str) -> Vec<Item> {
        use Action::*;
        let s = &self.s;
        let keys = &s.settings.keys;
        let jump = |i: usize| {
            let (p, t, ic) = NAV[i];
            row(ic, t, Link(p)).mark(p == s.page)
        };
        let config = |i| row("settings", "Настройки", Prefs(i));
        match m {
            Nav => vec![
                group("compass", "Навигация", Group(0)),
                group("library-big", "Медиатека", Group(1)),
                group("list-music", "Ещё разделы", Group(2)),
                sep(),
                group("panel-left-open", "Вид", View),
                sep(),
                config(0),
                row("keyboard", "Горячие клавиши", Prefs(15)),
                row("info", "О приложении", Prefs(18)),
            ],
            Group(0) => vec![
                jump(0),
                jump(1),
                jump(4),
                jump(9),
                row("search", "Поиск", Link(Page::Search)).key(&keys[1]),
            ],
            Group(1) => vec![
                jump(5),
                jump(6),
                jump(7),
                jump(8),
                jump(10),
                sep(),
                cmd("plus", "Создать плейлист", 1).key(&keys[11]),
            ],
            Group(_) => vec![
                jump(2),
                jump(3),
                group("user-round", "Музыка друзей", Friends),
                row("radio", "Для вас", Link(Page::Shelf(1))),
            ],
            View => vec![
                cmd("library", "Раскрыть библиотеку", 0).mark(!s.settings.collapsed),
                cmd("panel-right-close", "Правая панель", 1).mark(self.panel != 0),
                cmd("maximize", "Полный экран", 2)
                    .mark(self.fs)
                    .key(&keys[14]),
                cmd("picture-in-picture-2", "Мини-плеер", 3),
                group("expand", "Масштаб интерфейса", Zoom),
                sep(),
                cmd("rows-3", "Изменить главную", 4),
            ],
            Zoom => ZOOMS
                .iter()
                .enumerate()
                .map(|(i, z)| {
                    cmd("", format!("{:.0}%", z * 100.), i)
                        .mark(i == s.settings.design.zoom)
                        .key(if i == 2 { "Ctrl+0" } else { "" })
                })
                .collect(),
            Profile => {
                if !self.real {
                    return vec![
                        head(&s.user.name),
                        jump(4),
                        config(0),
                        row("palette", "Темы и цвета", Prefs(3)),
                        sep(),
                        cmd("x", "Выйти из приложения", 0),
                    ];
                }
                let name = if s.user.name.trim().is_empty() {
                    "Профиль VK".to_string()
                } else {
                    s.user.name.clone()
                };
                let mut v = vec![head(name)];
                let mut profile = cmd("user-round", "Мой профиль", 3);
                if s.user.photo != crate::images::NO_ART {
                    profile.art = Some(s.user.photo);
                }
                v.push(profile);
                v.push(row("library-big", "Моя музыка", Link(Page::Music)));
                v.push(sep());
                v.push(head("Аккаунты"));
                let active_id = self.backend.store.active_id;
                for (i, acc) in self.backend.store.accounts.iter().enumerate() {
                    let active = active_id == Some(acc.id);
                    let label = if !acc.has_session {
                        format!("{} · требуется вход", acc.name())
                    } else if !acc.screen_name.is_empty() {
                        format!("{}  ·  @{}", acc.name(), acc.screen_name)
                    } else {
                        acc.name()
                    };
                    let mut item = cmd("user-round", label, 100 + i).mark(active);
                    item.art = if active && s.user.photo != crate::images::NO_ART {
                        Some(s.user.photo)
                    } else {
                        self.cat.remote_art.get(&acc.photo).copied()
                    };
                    v.push(item);
                }
                v.push(cmd("user-plus", "Добавить аккаунт", 1));
                v.push(cmd("settings-2", "Управление аккаунтами", 2));
                v.push(sep());
                v.push(config(0));
                v.push(row("info", "О приложении", Prefs(18)));
                v.push(sep());
                v.push(cmd("log-out", "Выйти", 4));
                v.push(cmd("x", "Закрыть Wavely", 0));
                v
            }
            Friends => vec![
                row("user-round", "Музыка друзей", Link(Page::Friends)),
                sep(),
                row("headphones", "Маша · Ночные поездки", Link(Page::Pair(0))),
                row("headphones", "Саша · На повторе", Link(Page::Pair(1))),
                row("radio", "Лера · Открытия", Link(Page::Pair(2))),
            ],
            Track(id) => {
                let saved = s.liked(id);
                let mut v = vec![
                    group("list-plus", "Добавить в плейлист", ToList(id)),
                    cmd(
                        if saved { "circle-check" } else { "circle-plus" },
                        if saved {
                            "Убрать из моей музыки"
                        } else {
                            "Добавить в мою музыку"
                        },
                        3,
                    )
                    .key(if id == s.play.id() { &keys[10] } else { "" }),
                    cmd("list-end", "Добавить в очередь", 2),
                    cmd("skip-forward", "Воспроизвести следующим", 1),
                    sep(),
                    cmd("play", "Воспроизвести", 0),
                    cmd("radio", "Микс по треку", 7),
                    row(
                        "user-round",
                        "К исполнителю",
                        Link(Page::Artist(self.cat.tracks[id].artist)),
                    ),
                    row(
                        "disc-3",
                        "К альбому",
                        Link(Page::Album(self.cat.tracks[id].album)),
                    ),
                    cmd("mic-vocal", "Показать текст песни", 5),
                    cmd("info", "Сведения о треке", 6),
                    sep(),
                    cmd(
                        "download",
                        if self.jobs.contains_key(&id) {
                            "Отменить загрузку"
                        } else if s.downloads.contains(&id) {
                            "Удалить загрузку"
                        } else {
                            "Скачать"
                        },
                        9,
                    ),
                    cmd(
                        "thumbs-down",
                        if s.hidden.contains(&id) {
                            "Вернуть в рекомендации"
                        } else {
                            "Не рекомендовать"
                        },
                        10,
                    ),
                    group("share", "Поделиться", ShareTrack(id)),
                ];
                if let Page::List(k) = s.page
                    && s.playlists[k].owned
                    && s.playlists[k].tracks.contains(&id)
                {
                    v.extend([sep(), cmd("minus", "Убрать из плейлиста", 12)]);
                }
                v
            }
            ToList(id) => {
                let mut v = vec![
                    row("", "", Search),
                    cmd("plus", "Создать плейлист", usize::MAX).key(&keys[11]),
                ];
                for pinned in [true, false] {
                    let mut header = false;
                    for (k, l) in s.playlists.iter().enumerate().filter(|(k, l)| {
                        l.owned
                            && (s.settings.design.playlist_first && s.settings.pins.contains(k))
                                == pinned
                            && l.name.to_lowercase().contains(&q.to_lowercase())
                    }) {
                        if !header {
                            v.push(head(if pinned {
                                "Закреплённые"
                            } else {
                                "Мои плейлисты"
                            }));
                            header = true;
                        }
                        let mut item = cmd("", &l.name, k).mark(l.tracks.contains(&id));
                        item.art = Some(l.cover);
                        v.push(item);
                    }
                }
                v
            }
            ShareTrack(_) => vec![
                cmd("copy", "Скопировать ссылку", 0),
                cmd("music", "Название трека", 1),
                cmd("user-round", "Исполнитель и название", 2),
            ],
            ShareList(_) => vec![
                cmd("copy", "Скопировать ссылку", 0),
                cmd("music", "Скопировать название", 1),
            ],
            Collection(p) => {
                let mut v = vec![
                    cmd("play", "Воспроизвести", 0),
                    cmd("shuffle", "Перемешать", 1),
                    cmd("list-end", "Добавить в очередь", 2),
                    sep(),
                ];
                if self.real && matches!(p, Page::Album(_) | Page::Artist(_) | Page::List(_)) {
                    v.push(cmd("copy", "Открыть во вкладке", 21));
                    if matches!(p,Page::List(i) if s.playlists[i].server_id.is_some())
                        || matches!(p,Page::Album(i) if self.cat.albums[i].vk_id.is_some())
                    {
                        v.push(cmd("radio", "Микс по подборке", 22));
                    }
                }
                let own = matches!(p,Page::List(k) if s.playlists[k].owned);
                if let Page::List(k) = p
                    && own
                {
                    let pin = s.settings.pins.contains(&k);
                    v.extend([
                        cmd(
                            if pin { "pin-off" } else { "pin" },
                            if pin {
                                "Открепить"
                            } else {
                                "Закрепить в библиотеке"
                            },
                            3,
                        ),
                        group("folder-down", "Добавить в папку", Folder(k)),
                    ]);
                }
                if let Page::Artist(k) = p {
                    v.push(cmd(
                        "user-round",
                        if s.follows.contains(&k) {
                            "Отписаться"
                        } else {
                            "Подписаться"
                        },
                        11,
                    ));
                }
                if let Page::Album(k) = p {
                    v.push(cmd(
                        "album",
                        if s.saved_albums.contains(&k) {
                            "Убрать из медиатеки"
                        } else {
                            "В медиатеку"
                        },
                        11,
                    ));
                }
                v.extend([cmd("download", "Скачать", 4)]);
                if let Page::List(k) = p
                    && !s.playlists[k].owned
                {
                    v.push(cmd("plus", "Сохранить в медиатеку VK", 13));
                }
                v.push(sep());
                if own {
                    v.extend([cmd("pencil", "Редактировать сведения", 5)]);
                    if !self.real {
                        v.push(cmd("album", "Изменить обложку", 6));
                    }
                }
                v.extend([
                    cmd("copy", "Создать копию", 7),
                    group("share", "Поделиться", ShareList(p)),
                ]);
                if own {
                    v.extend([sep(), cmd("trash-2", "Удалить плейлист", 8)]);
                }
                v
            }
            Folder(k) => {
                let mut items = vec![cmd("plus", "Новая папка", usize::MAX)];
                if s.folders.contains_key(&k) {
                    items.push(cmd("minus", "Убрать из папки", usize::MAX - 1));
                }
                items.extend(
                    s.folder_names
                        .iter()
                        .enumerate()
                        .map(|(j, n)| cmd("folder", n, j).mark(s.folders.get(&k) == Some(n))),
                );
                items
            }
            FolderActions(_) => vec![
                cmd("play", "Слушать папку", 0),
                cmd("pencil", "Переименовать", 1),
                sep(),
                cmd("minus", "Убрать папку", 2),
            ],
            Sort => [
                "По умолчанию",
                "По названию",
                "По исполнителю",
                "По альбому",
                "По дате добавления",
                "По длительности",
                "Обратить порядок",
            ]
            .iter()
            .enumerate()
            .map(|(i, t)| {
                cmd(if i == 6 { "arrow-down-up" } else { "" }, *t, i).mark(if i == 6 {
                    self.filters.reverse
                } else {
                    i == self.filters.sort
                })
            })
            .collect(),
            Tools => vec![
                cmd("circle-check", "Выбрать все", 0),
                cmd("x", "Снять выделение", 1),
                cmd("list-filter", "Сбросить фильтры", 2),
                sep(),
                cmd("pencil", "Редактировать", 3).mark(self.filters.edit),
                cmd("hard-drive", "Только скачанные", 4).mark(self.filters.downloaded),
            ],
            More => vec![
                cmd("monitor-speaker", "Устройства", 0),
                cmd("picture-in-picture-2", "Мини-плеер", 1),
                cmd("maximize-2", "Большой плеер", 2),
            ],
            Queue => vec![
                cmd("shuffle", "Перемешать очередь", 0),
                cmd("list-plus", "Сохранить очередь", 2),
                sep(),
                cmd("trash-2", "Очистить очередь", 1),
            ],
        }
    }
    pub(super) fn context(&mut self, c: &Context, r: Rect) {
        let mut state = std::mem::take(&mut self.popup_state);
        if let Some((root, p)) = self.menu
            && state.stack.is_empty()
        {
            c.memory_mut(|m| m.stop_text_input());
            state.stack.push(Level {
                menu: root,
                pos: p,
                index: 0,
                start: self.now,
            });
        }
        let key = |key| state.closing.is_none() && c.input(|i| i.key_pressed(key));
        if key(Key::Escape) || key(Key::ArrowLeft) && !c.wants_keyboard_input() {
            c.memory_mut(|m| m.stop_text_input());
            if state.stack.len() > 1 {
                state.stack.pop();
                state.hover = None;
                self.popup_state = state;
                return;
            }
            self.menu = None;
            state.closing = Some(self.now);
        }
        let closing = state.closing.is_some();
        let opacity = if let Some(t) = state.closing {
            1. - (self.now - t) as f32 / self.duration(0.10)
        } else {
            1.
        };
        if opacity <= 0. || closing && (!self.motion() || !self.s.settings.design.pop) {
            return;
        }
        let key = |key| !closing && c.input(|i| i.key_pressed(key));
        let cfg = self.s.settings.design.clone();
        let theme = self.colors();
        let mut bounds = vec![];
        let mut choice = None;
        let mut sub = None;
        let pointer = c.pointer_hover_pos();
        let moved = c.input(|i| i.pointer.delta() != Vec2::ZERO);
        for depth in 0..state.stack.len() {
            let active = !closing && depth + 1 == state.stack.len();
            let toward_child = state.stack.get(depth + 1).is_some_and(|child| {
                let forward = child.pos.x + 300. < r.right() - 6.;
                c.input(|i| {
                    if forward {
                        i.pointer.delta().x > 0.
                    } else {
                        i.pointer.delta().x < 0.
                    }
                })
            });
            let Level {
                menu: m,
                pos,
                index,
                start,
            } = state.stack[depth];
            let items = self.entries(m, &state.query);
            let valid: Vec<_> = items
                .iter()
                .enumerate()
                .filter(|(_, i)| i.selectable())
                .map(|(i, _)| i)
                .collect();
            if valid.is_empty() {
                self.menu = None;
                return;
            }
            let mut index = if valid.contains(&index) {
                index
            } else {
                valid[0]
            };
            let mut keyboard = false;
            if active {
                if key(Key::ArrowDown) || key(Key::ArrowUp) {
                    let at = valid.iter().position(|&i| i == index).unwrap_or_default();
                    index = valid[(at
                        + if key(Key::ArrowDown) {
                            1
                        } else {
                            valid.len() - 1
                        })
                        % valid.len()];
                    keyboard = true;
                }
                if !matches!(m, ToList(_)) {
                    for t in c.input(|i| {
                        i.events
                            .iter()
                            .filter_map(|e| {
                                if let Event::Text(s) = e {
                                    Some(s.to_lowercase())
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                    }) {
                        if self.now - state.typed > 0.85 {
                            state.prefix.clear();
                        }
                        state.typed = self.now;
                        state.prefix.push_str(&t);
                        if let Some(&j) = valid
                            .iter()
                            .find(|&&j| items[j].text.to_lowercase().starts_with(&state.prefix))
                        {
                            index = j;
                            keyboard = true;
                        }
                    }
                }
            }
            let h = cfg.item;
            let height = items.iter().map(|i| i.height(h)).sum::<f32>() + 12.;
            let icon_space = if cfg.icons || matches!(m, ToList(_)) {
                cfg.menu_icon + 14.
            } else {
                0.
            };
            let width = c
                .fonts_mut(|f| {
                    items
                        .iter()
                        .map(|i| {
                            f.layout_no_wrap(i.text.clone(), font(cfg.menu_font, false), WHITE)
                                .size()
                                .x
                                + icon_space
                                + 74.
                                + if i.key.is_empty() { 0. } else { 66. }
                        })
                        .fold(if matches!(m, Track(_)) { 354. } else { 298. }, f32::max)
                })
                .min(440.);
            let size = vec2(width.min(r.width() - 12.), height.min(r.height() - 14.));
            let frame = place(pos, size, r, bounds.last().copied());
            bounds.push(frame);
            let fade = if cfg.pop {
                ((self.now - start) as f32 / self.duration(0.19)).clamp(0., 1.)
            } else {
                1.
            };
            let fade = fade.min(opacity);
            if closing || fade < 1. {
                c.request_repaint();
            }
            let frame = frame.translate(vec2(0., -3. * (1. - fade)));
            let mut hit_index = None;
            let mut target = frame;
            Area::new(Id::new(("menu", depth, m)))
                .order(Order::Foreground)
                .movable(false)
                .interactable(!closing)
                .fixed_pos(frame.min)
                .constrain(false)
                .fade_in(false)
                .show(c, |u| {
                    if closing {
                        u.disable();
                    }
                    u.set_opacity(fade);
                    u.spacing_mut().item_spacing = Vec2::ZERO;
                    let b = u.allocate_space(size).1;
                    if cfg.menu_blur > 0. && self.s.settings.transparency > 0. {
                        self.shader.draw(
                            u,
                            b,
                            [cfg.menu_blur / 2., 3., 0., cfg.menu_radius],
                            DEFAULT,
                            [0.; 4],
                        );
                    }
                    u.style_mut().override_font_id = Some(font(14., false));
                    let shadow = Shadow {
                        offset: [0, 6],
                        blur: 24,
                        spread: 1,
                        color: black((180. * cfg.menu_shadow * theme.shadow) as u8),
                    };
                    u.painter()
                        .add(shadow.as_shape(b, CornerRadius::same(cfg.menu_radius as u8)));
                    fill(
                        u,
                        b,
                        cfg.menu_radius,
                        color(theme.rgb[5])
                            .gamma_multiply(1. - self.s.settings.transparency.min(0.12)),
                    );
                    line(u, b, cfg.menu_radius, glass(13));
                    let mut inner = child(u, b.shrink(6.), "items");
                    ScrollArea::vertical()
                        .id_salt(("menu-list", depth, m))
                        .auto_shrink([false, false])
                        .show(&mut inner, |v| {
                            for (j, it) in items.iter().enumerate() {
                                let b = block(v, it.height(h));
                                let x = b.left() + 12.;
                                let y = b.center().y;
                                if j == index {
                                    target = b;
                                    if keyboard {
                                        v.scroll_to_rect(b, None);
                                    }
                                }
                                if !v.is_rect_visible(b) {
                                    continue;
                                }
                                match it.action {
                                    Action::Search => {
                                        let a = field(
                                            v,
                                            b.shrink(3.),
                                            "menu-search",
                                            &mut state.query,
                                            "Поиск по плейлистам",
                                            true,
                                        );
                                        if state.focus {
                                            a.request_focus();
                                            state.focus = false;
                                        }
                                        continue;
                                    }
                                    Action::Header => {
                                        fit(
                                            v,
                                            b.shrink2(vec2(12., 0.)),
                                            &it.text,
                                            13.,
                                            true,
                                            MUTED,
                                        );
                                        continue;
                                    }
                                    Action::Rule => {
                                        fill(v, rect(x, y, b.width() - 24., 1.), 0., glass(24));
                                        continue;
                                    }
                                    _ => {}
                                }
                                let a = hit(v, b);
                                if a.hovered()
                                    && (moved
                                        || a.clicked()
                                        || state
                                            .hover
                                            .is_some_and(|(d, k, _)| d == depth && k == j))
                                {
                                    hit_index = Some((j, b));
                                }
                                let selected =
                                    j == index && (active || matches!(it.action, Action::Sub(_)));
                                let t = c.animate_bool_with_time(
                                    a.id.with("focus"),
                                    selected || a.hovered(),
                                    self.duration(0.09),
                                );
                                fill(
                                    v,
                                    b,
                                    4.,
                                    if a.is_pointer_button_down_on() {
                                        Color32::from_gray(65)
                                    } else {
                                        Color32::from_gray(53).gamma_multiply(t)
                                    },
                                );
                                let danger = it.ic == "trash-2";
                                if let Some(id) = it.art {
                                    self.images.draw(v, id, center(x + 12., y, 26.), 4.);
                                } else if cfg.icons {
                                    icon(
                                        v,
                                        x + cfg.menu_icon / 2.,
                                        y,
                                        cfg.menu_icon,
                                        it.ic,
                                        if danger { RED } else { Color32::from_gray(197) },
                                    );
                                }
                                let tx = x + icon_space;
                                let end = b.right() - 13.;
                                let extra = if !it.key.is_empty() && cfg.hints {
                                    let w = v
                                        .painter()
                                        .layout_no_wrap(it.key.clone(), font(12., false), WHITE)
                                        .size()
                                        .x;
                                    label(
                                        v,
                                        end - w - 2.,
                                        y,
                                        &it.key,
                                        12.,
                                        false,
                                        Color32::from_gray(155),
                                    );
                                    w + 14.
                                } else if matches!(it.action, Action::Sub(_)) || it.checked {
                                    25.
                                } else {
                                    0.
                                };
                                fit(
                                    v,
                                    rect(tx, y - h / 2., end - tx - extra, h),
                                    &it.text,
                                    cfg.menu_font,
                                    false,
                                    if danger { RED } else { Color32::from_gray(245) },
                                );
                                if matches!(it.action, Action::Sub(_)) {
                                    icon(v, end - 7., y, 17., "chevron-right", MUTED);
                                }
                                if it.checked {
                                    icon(
                                        v,
                                        end - 7. - if it.key.is_empty() { 0. } else { 56. },
                                        y,
                                        17.,
                                        "check",
                                        accent(v),
                                    );
                                }
                                if a.clicked() {
                                    choice = Some((depth, j, b, m, it.action));
                                }
                            }
                        });
                });
            if let Some((j, b)) = hit_index {
                let hovered = state.hover.get_or_insert((depth, j, self.now));
                if hovered.0 != depth || hovered.1 != j {
                    *hovered = (depth, j, self.now);
                }
                let remaining = cfg.sub_delay as f64 / 1000. - (self.now - hovered.2);
                if remaining <= 0. && !toward_child && pointer.is_some_and(|p| b.contains(p)) {
                    index = j;
                    if let Action::Sub(menu) = items[j].action {
                        sub = Some((depth, menu, b));
                    } else if !active {
                        state.stack.truncate(depth + 1);
                    }
                } else if toward_child {
                    hovered.2 = self.now;
                    c.request_repaint_after(Duration::from_millis(190));
                } else if remaining > 0. {
                    c.request_repaint_after(Duration::from_secs_f64(remaining));
                }
                if active && !keyboard {
                    index = j;
                }
            }
            state.stack[depth].index = index;
            if active
                && (key(Key::Enter)
                    || key(Key::ArrowRight) && matches!(items[index].action, Action::Sub(_)))
            {
                choice = Some((depth, index, target, m, items[index].action));
            }
            if depth + 1 >= state.stack.len() {
                break;
            }
        }
        if closing {
            self.popup_state = state;
            return;
        }
        if c.input(|i| i.pointer.any_pressed())
            && pointer.is_some_and(|p| !bounds.iter().any(|b| b.contains(p)))
        {
            self.menu = None;
            state.closing = Some(self.now);
            self.popup_state = state;
            c.memory_mut(|m| m.stop_text_input());
            c.request_repaint();
            return;
        }
        if let Some((depth, index, b, m, a)) = choice {
            state.stack[depth].index = index;
            if let Action::Sub(menu) = a {
                sub = Some((depth, menu, b));
            } else {
                self.menu = None;
                c.memory_mut(|m| m.stop_text_input());
                self.perform(c, m, a);
                return;
            }
        }
        if let Some((depth, m, b)) = sub
            && state.stack.get(depth + 1).is_none_or(|v| v.menu != m)
        {
            state.stack.truncate(depth + 1);
            state.stack.push(Level {
                menu: m,
                pos: pos2(bounds[depth].right() - 2., b.top() - 6.),
                index: 0,
                start: self.now,
            });
            state.query.clear();
            state.prefix.clear();
            state.focus = true;
            state.hover = None;
            c.request_repaint();
        }
        self.popup_state = state;
    }
    fn perform(&mut self, c: &Context, m: Menu, a: Action) {
        let i = match a {
            Action::Link(p) => {
                self.go(p);
                if p == Page::Search {
                    self.focus = Some("global");
                }
                return;
            }
            Action::Prefs(k) => {
                self.prefs.query.clear();
                self.setting = k;
                self.go(Page::Settings);
                return;
            }
            Action::Run(i) => i,
            _ => return,
        };
        match m {
            Track(id) => match i {
                0 => self.start(vec![id], 0, "Трек"),
                1 | 2 => {
                    self.s.play.enqueue(id, i == 1);
                    self.notify("Добавлено в очередь")
                }
                3 => self.save_track(id),
                5 => {
                    if self.s.play.id() != id {
                        self.start(vec![id], 0, "Трек");
                    }
                    self.panel = 2;
                    self.full_tab = 2;
                    self.stage = 0;
                    self.manual = false;
                    self.lyric = usize::MAX;
                }
                6 => self.dialog = Some(Dialog::Details(id)),
                7 => self.mix(id, "Микс по треку"),
                9 => self.download(id),
                10 => self.dislike(id),
                _ => {
                    if let Page::List(k) = self.s.page
                        && let Some(n) = self.s.playlists[k].tracks.iter().position(|&t| t == id)
                    {
                        self.s.playlists[k].tracks.remove(n);
                        if self.real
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
                        self.filters.dirty = true;
                        self.toast = Some((
                            "Удалено из плейлиста".into(),
                            self.now,
                            Undo::List(k, n, id),
                        ))
                    }
                }
            },
            ToList(id) => {
                if i == usize::MAX {
                    self.open_edit(None);
                    self.edit.tracks.push(id);
                } else {
                    self.add_to(i, id)
                }
            }
            ShareTrack(id) => {
                let title = &self.cat.tracks[id].title;
                let vk_link = self.cat.tracks[id]
                    .source
                    .as_ref()
                    .map(|s| format!("https://vk.com/audio{}_{}", s.owner_id, s.audio_id));
                let demo_link = format!("vkmusic-demo://track/{id}");
                let link = if self.real {
                    vk_link.as_deref().unwrap_or("")
                } else {
                    demo_link.as_str()
                };
                c.copy_text(match i {
                    0 => link.to_string(),
                    1 => title.clone(),
                    _ => format!("{} — {}", self.cat.artist(id), title),
                });
                self.notify(if link.is_empty() {
                    "Ссылка недоступна"
                } else {
                    "Скопировано"
                })
            }
            ShareList(p) => {
                let mut link = String::new();
                if self.real
                    && let Page::List(k) = p
                    && let Some(pl) = self.s.playlists.get(k)
                {
                    if let (Some(pid), Some(owner)) = (pl.server_id, pl.owner_id) {
                        if pl.access_key.is_empty() {
                            link = format!("https://vk.com/music/playlist/{owner}_{pid}");
                        } else {
                            link = format!(
                                "https://vk.com/music/playlist/{owner}_{pid}_{}",
                                pl.access_key
                            );
                        }
                    }
                }
                if link.is_empty() {
                    link = if i == 0 {
                        format!("vkmusic-demo://{p:?}")
                    } else {
                        self.page_name(p)
                    };
                }
                c.copy_text(link);
                self.notify("Скопировано")
            }
            Collection(p) => {
                let mut ids = self.ids_for(p);
                let name = self.page_name(p);
                match i {
                    22 => {
                        let pair = match p {
                            Page::List(i) => self.s.playlists[i]
                                .owner_id
                                .zip(self.s.playlists[i].server_id),
                            Page::Album(i) => {
                                self.cat.albums[i].vk_owner_id.zip(self.cat.albums[i].vk_id)
                            }
                            _ => None,
                        };
                        if let Some((owner, id)) = pair {
                            self.entity_mix(
                                format!("Микс · {name}"),
                                "playlist_mix",
                                format!("{owner}_{id}"),
                            )
                        }
                    }
                    21 => {
                        if !self.browse.tabs.contains(&p) {
                            self.browse.tabs.push(p);
                        }
                        self.go(p)
                    }
                    0 | 1 => {
                        if i == 1 {
                            use rand::seq::SliceRandom;
                            ids.shuffle(&mut rand::rng());
                        }
                        self.start(ids, 0, name)
                    }
                    2 => {
                        self.s.play.queue.ids.extend(ids);
                        self.s.play.queue.original = None;
                        self.notify("Добавлено в очередь")
                    }
                    3 => {
                        if let Page::List(k) = p {
                            super::tracks::toggle_set(&mut self.s.settings.pins, k)
                        }
                    }
                    4 => {
                        if self.real {
                            for id in ids {
                                if !self.s.downloads.contains(&id) && !self.jobs.contains_key(&id) {
                                    self.download(id);
                                }
                            }
                        } else {
                            for id in ids {
                                if !self.s.downloads.contains(&id) {
                                    self.jobs.insert(id, self.now);
                                }
                            }
                        }
                    }
                    13 => {
                        if let Page::List(k) = p
                            && let Some(pl) = self.s.playlists.get(k).cloned()
                            && let Some(pid) = pl.server_id
                        {
                            self.backend.follow_playlist(
                                pl.owner_id.unwrap_or(self.active_account_id()),
                                pid,
                                pl.access_key.clone(),
                            );
                            self.notify("Сохраняем плейлист в медиатеку VK…");
                        }
                    }
                    5 | 6 => {
                        if let Page::List(k) = p {
                            self.open_edit(Some(k));
                            if i == 6 {
                                self.focus = None;
                            }
                        }
                    }
                    7 => {
                        self.open_edit(None);
                        self.edit.name = format!("{} · копия", name);
                        self.edit.tracks = ids;
                        if let Page::List(k) = p {
                            self.edit.cover = self.s.playlists[k].cover;
                        }
                    }
                    8 => {
                        if let Page::List(k) = p {
                            self.dialog = Some(Dialog::Delete(k))
                        }
                    }
                    _ => match p {
                        Page::Album(k) => super::tracks::toggle_set(&mut self.s.saved_albums, k),
                        Page::Artist(k) => super::tracks::toggle_set(&mut self.s.follows, k),
                        _ => {}
                    },
                }
            }
            Folder(k) => {
                if i == usize::MAX {
                    self.edit.name.clear();
                    self.dialog = Some(Dialog::FolderName(Some(k), None));
                } else if i == usize::MAX - 1 {
                    self.s.folders.remove(&k);
                } else {
                    self.s.folders.insert(k, self.s.folder_names[i].clone());
                }
            }
            FolderActions(k) => {
                let n = self.s.folder_names[k].clone();
                match i {
                    0 => {
                        let ids = self
                            .s
                            .folders
                            .iter()
                            .filter(|(_, s)| **s == n)
                            .flat_map(|(j, _)| self.s.playlists[*j].tracks.clone())
                            .collect();
                        self.start(ids, 0, n)
                    }
                    1 => {
                        self.edit.name = n;
                        self.dialog = Some(Dialog::FolderName(None, Some(k)));
                    }
                    _ => {
                        self.s.folders.retain(|_, s| *s != n);
                        self.s.folder_names.remove(k);
                    }
                }
            }
            Group(_) => self.open_edit(None),
            View => match i {
                0 => self.s.settings.collapsed = !self.s.settings.collapsed,
                1 => {
                    if self.panel == 0 {
                        self.panel = 6
                    } else {
                        self.close_panel()
                    }
                }
                2 => self.toggle_fs(c),
                3 => self.set_mini(c, 1),
                _ => {
                    self.home_edit = !self.home_edit;
                    self.go(Page::Home);
                }
            },
            Zoom => self.s.settings.design.zoom = i,
            Profile => match i {
                0 => {
                    if !self.guard_settings(super::desktop::Intent::Exit) {
                        self.exit = true;
                        c.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
                1 => self.open_login(true),
                2 | 3 => {
                    self.account_dialog = true;
                }
                4 => {
                    let id = self.active_account_id();
                    if id != 0 {
                        self.logout_account(id, false);
                    } else {
                        self.open_login(false);
                    }
                }
                n if n >= 100 => {
                    let idx = n - 100;
                    if let Some(acc) = self.backend.store.accounts.get(idx).cloned() {
                        if acc.has_session && !acc.needs_reauth {
                            self.switch_account(acc.id);
                        } else {
                            let mut l = login::LoginUi::new(true, &self.backend.store.device_id);
                            l.set_initial_error(
                                "Войдите в этот аккаунт VK, чтобы восстановить сессию",
                            );
                            self.login = Some(l);
                        }
                    }
                }
                _ => {}
            },
            Sort => {
                if i == 6 {
                    self.filters.reverse = !self.filters.reverse
                } else {
                    self.filters.sort = i;
                    self.filters.reverse = false;
                }
                self.filters.dirty = true;
            }
            Tools => match i {
                0 => {
                    self.filters.edit = true;
                    self.filters.selected = self.filters.cache.iter().copied().collect()
                }
                1 => self.filters.selected.clear(),
                3 => {
                    self.filters.edit = !self.filters.edit;
                    self.filters.selected.clear();
                }
                4 => {
                    self.filters.downloaded = !self.filters.downloaded;
                    self.filters.dirty = true;
                }
                _ => {
                    self.filters = Filters {
                        dirty: true,
                        ..Default::default()
                    }
                }
            },
            More => match i {
                0 => self.dialog = Some(Dialog::Devices),
                1 => self.set_mini(c, 1),
                _ => self.expand(),
            },
            Queue => {
                if i == 2 {
                    self.open_edit(None);
                    self.edit.tracks = self.s.play.queue.ids.clone();
                    return;
                }
                self.queue_cache = None;
                let q = &mut self.s.play.queue;
                if i == 0 {
                    use rand::seq::SliceRandom;
                    q.ids[q.index + 1..].shuffle(&mut rand::rng())
                } else {
                    q.ids = vec![q.ids[q.index]];
                    q.index = 0;
                }
                q.original = None;
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_at_edges() {
        let screen = rect(0., 0., 900., 600.);
        for p in [
            screen.left_top(),
            screen.right_top(),
            screen.left_bottom(),
            screen.right_bottom(),
        ] {
            let main = place(p, vec2(356., 580.), screen, None);
            let sub = place(main.right_center(), vec2(315., 398.), screen, Some(main));
            assert!(screen.contains_rect(main) && screen.contains_rect(sub));
        }
    }
}
