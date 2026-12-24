use super::options::ROWS;
use super::*;
use std::sync::mpsc::{self, Receiver};
const GROUPS: [(&str, &str, &str); 19] = [
    ("Общие", "settings", "Язык, запуск и профили приложения"),
    (
        "Интерфейс",
        "monitor-speaker",
        "Масштаб и размер текста на этом экране",
    ),
    (
        "Воспроизведение",
        "headphones",
        "Параметры плеера и системного вывода звука",
    ),
    (
        "Темы и цвета",
        "palette",
        "Оформление поверхностей и акцентный цвет",
    ),
    (
        "Боковая панель",
        "panel-left-open",
        "Навигация, обложки и порядок разделов",
    ),
    (
        "Главная страница",
        "house",
        "Волны VK Микса и порядок подборок",
    ),
    ("Нижний плеер", "play", "Кнопки, подписи и шкала времени"),
    (
        "Полноэкранный плеер",
        "expand",
        "Обложка, фон и расположение колонок",
    ),
    (
        "Текст песен",
        "mic-vocal",
        "Синхронизация, шрифт и подсветка",
    ),
    (
        "Меню и диалоги",
        "rows-3",
        "Плотность, контраст и подсказки",
    ),
    ("Анимации", "sparkles", "Скорость переходов в приложении"),
    ("Медиатека", "library-big", "Списки и боковая панель трека"),
    (
        "Плейлисты",
        "list-music",
        "Порядок списков, папки и закрепления",
    ),
    (
        "Рекомендации",
        "radio",
        "Подбор музыки по вашим предпочтениям",
    ),
    ("Хранилище", "hard-drive", "Кэш обложек и локальные данные"),
    (
        "Горячие клавиши",
        "keyboard",
        "Выберите команду и нажмите новое сочетание",
    ),
    (
        "Производительность",
        "laptop",
        "Использование ресурсов в фоновом режиме",
    ),
    (
        "Специальные возможности",
        "sun",
        "Уменьшение движения и доступность",
    ),
    ("О приложении", "info", "Версия, обновления и диагностика"),
];
#[derive(Default)]
pub(super) struct Center {
    pub query: String,
    drawer: bool,
    spot: Option<(usize, f64)>,
    name: String,
    theme: String,
    file: Option<Receiver<Result<Load, String>>>,
    pub wallpaper: Option<TextureHandle>,
    loaded: String,
    pub hovered: Option<f64>,
    pub nav_override: bool,
}
pub(super) struct OptionRow {
    pub group: usize,
    pub wide: bool,
    pub name: &'static str,
    pub help: &'static str,
    pub edit: fn(&mut Ui, Rect, &mut AppSettings),
    pub reset: fn(&mut AppSettings),
}
pub(super) fn toggle(u: &mut Ui, r: Rect, v: &mut bool) {
    let b = rect(r.right() - 44., r.center().y - 12., 44., 24.);
    let a = hit(u, b.expand(4.));
    if a.clicked() {
        *v = !*v
    }
    let t = u
        .ctx()
        .animate_bool_with_time(a.id.with("sw"), *v, u.style().animation_time);
    fill(
        u,
        b,
        12.,
        Color32::from_gray(66).lerp_to_gamma(accent(u), t),
    );
    u.painter()
        .circle_filled(pos2(b.left() + 12. + 20. * t, b.center().y), 9., WHITE);
}
pub(super) fn choose(u: &mut Ui, r: Rect, v: &mut usize, opts: &[&str]) {
    let y = r.center().y;
    let n = opts.len();
    let b = rect(r.left(), y - 17., r.width(), 34.);
    fill(u, b, 7., CARD);
    if btn(u, r.left() + 18., y, "chevron-left", "Назад", MUTED, 16.) {
        *v = (*v + n - 1) % n
    }
    if btn(u, r.right() - 18., y, "chevron-right", "Далее", MUTED, 16.)
        || hit(u, b.shrink2(vec2(36., 0.))).clicked()
    {
        *v = (*v + 1) % n
    }
    mid(u, r.center().x, y, opts[*v], 13., true, WHITE);
}
#[allow(clippy::too_many_arguments)]
pub(super) fn number(
    u: &mut Ui,
    r: Rect,
    v: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    unit: &str,
    default: f32,
) {
    let (mult, suffix) = match unit {
        "%" => (100., " %"),
        "blur" => (48., " px"),
        _ => (1., unit),
    };
    let mut value = *v * mult;
    let mut w = child(u, r, ("slider", u.next_auto_id()));
    w.spacing_mut().slider_width = (r.width() - 82.).max(60.);
    w.spacing_mut().interact_size = vec2(36., 28.);
    w.spacing_mut().item_spacing = vec2(8., 0.);
    w.visuals_mut().selection.bg_fill = accent(u);
    w.visuals_mut().widgets.inactive.bg_fill = Color32::from_gray(56);
    w.with_layout(Layout::left_to_right(Align::Center), |w| {
        let a = w.add(
            Slider::new(&mut value, min * mult..=max * mult)
                .step_by((step * mult) as f64)
                .suffix(suffix)
                .trailing_fill(true)
                .max_decimals(2),
        );
        if a.changed() {
            *v = (value / mult).clamp(min, max)
        }
        if a.double_clicked() {
            *v = default
        }
    });
}
pub(super) fn capacity(u: &mut Ui, r: Rect, v: &mut usize) {
    let mut x = *v as f32;
    number(u, r, &mut x, 64., 160., 16., " шт", 96.);
    *v = x as usize
}
fn split(u: &mut Ui, t: &str, help: &str, wide: bool) -> (Rect, Rect) {
    let width = u.available_width();
    let stack = width < 490. && wide;
    let n = if wide { 230f32.min(width - 38.) } else { 50. };
    let tw = if stack { width - 14. } else { width - n - 54. };
    let desc = u
        .painter()
        .layout(help.to_owned(), font(13., false), MUTED, tw);
    let title = u.painter().layout(t.to_owned(), font(15., true), WHITE, tw);
    let h = (title.size().y + desc.size().y + 26.).max(68.);
    let b = block(u, h + if stack { 42. } else { 0. });
    fill(
        u,
        rect(b.left(), b.bottom() - 1., b.width(), 1.),
        0.,
        glass(15),
    );
    u.painter().galley(b.min + vec2(5., 12.), title, WHITE);
    let dy = h - desc.size().y - 10.;
    u.painter().galley(b.min + vec2(5., dy), desc, MUTED);
    let y = if stack {
        b.bottom() - 24.
    } else {
        b.center().y
    };
    (b, rect(b.right() - n - 34., y - 17., n, 34.))
}
fn choices(u: &mut Ui, items: &[&str], cols: usize, selected: usize) -> Option<usize> {
    let mut pick = None;
    let n = cols.min((u.available_width() / 111.).max(1.) as usize);
    for (i, chunk) in items.chunks(n).enumerate() {
        let b = block(u, 44.);
        let w = b.width() / n as f32;
        for (j, label) in chunk.iter().enumerate() {
            let k = i * n + j;
            let on = k == selected;
            if chip(
                u,
                rect(b.left() + w * j as f32, b.top() + 2., w - 6., 36.),
                "",
                label,
                if on {
                    accent(u).gamma_multiply(0.17)
                } else {
                    CARD
                },
                if on { accent(u) } else { WHITE },
            ) {
                pick = Some(k)
            }
        }
    }
    pick
}
fn matches(row: &OptionRow, q: &str) -> bool {
    let extra = match row.group {
        3 => "фон цвет тема акцент",
        4 => "меню навигация",
        5 => "микс разделы",
        7 => "фон обложка",
        8 => "караоке слова",
        9 => "tooltip подсказка",
        _ => "",
    };
    let hay = format!(
        "{} {} {} {}",
        row.name, row.help, GROUPS[row.group].0, extra
    )
    .to_lowercase();
    q.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}
impl App {
    pub(super) fn settings(&mut self, u: &mut Ui) {
        self.desktop
            .original
            .get_or_insert_with(|| self.s.settings.clone());
        let r = u.max_rect().shrink2(vec2(24., 12.));
        let narrow = r.width() < 780.;
        let w = r.width().min(1172.);
        let left = r.center().x - w * 0.5;
        let top = r.top() + 62.;
        let nav = if narrow { 0. } else { 248. };
        let y = r.top() + 27.;
        if narrow && btn(u, left + 15., y, "list", "Разделы", WHITE, 21.) {
            self.prefs.drawer = !self.prefs.drawer;
        }
        if w > 470. {
            label(
                u,
                left + if narrow { 40. } else { 0. },
                y,
                "Настройки",
                26.,
                true,
                WHITE,
            );
        }
        let sw = if w > 470. {
            (w - 246.).min(344.)
        } else {
            w - 50.
        };
        field(
            u,
            rect(left + w - sw, y - 19., sw, 38.),
            "prefs",
            &mut self.prefs.query,
            "Найти настройку",
            true,
        );
        if !narrow || self.prefs.drawer {
            let mut v = child(
                u,
                rect(left, top, if narrow { w } else { nav }, r.bottom() - top),
                "categories",
            );
            ScrollArea::vertical().id_salt("groups").show(&mut v, |v| {
                for (i, &(name, ic, _)) in GROUPS.iter().enumerate() {
                    if let Some(t) = match i {
                        0 => Some("ОСНОВНЫЕ"),
                        3 => Some("ПЕРСОНАЛИЗАЦИЯ"),
                        11 => Some("БИБЛИОТЕКА"),
                        15 => Some("СИСТЕМА"),
                        _ => None,
                    } {
                        let b = block(v, 39.);
                        label(v, b.left() + 11., b.center().y + 4., t, 11., true, MUTED);
                    }
                    let b = block(v, 38.).shrink2(vec2(1., 1.));
                    let a = hit(v, b);
                    let on = self.setting == i;
                    if on || a.hovered() {
                        fill(
                            v,
                            b,
                            7.,
                            if on {
                                accent(v).gamma_multiply(0.15)
                            } else {
                                glass(15)
                            },
                        );
                    }
                    let col = if on { accent(v) } else { WHITE };
                    icon(
                        v,
                        b.left() + 20.,
                        b.center().y,
                        17.,
                        ic,
                        if on { col } else { MUTED },
                    );
                    fit(v, b.with_min_x(b.left() + 39.), name, 13.5, on, col);
                    if a.clicked() {
                        self.setting = i;
                        self.prefs.query.clear();
                        self.prefs.drawer = false;
                        self.prefs.spot = None;
                        self.binding = None;
                    }
                }
            });
            if narrow {
                return;
            }
        }
        let x = left + if narrow { 0. } else { nav + 32. };
        let mut v = child(
            u,
            rect(x, top, left + w - x, r.bottom() - top),
            "settings-content",
        );
        let k = self.setting;
        let since = v.data_mut(|m| {
            let data =
                m.get_temp_mut_or_insert_with(Id::new("settings-transition"), || (k, self.now));
            if data.0 != k {
                *data = (k, self.now)
            }
            data.1
        });
        let progress = ((self.now - since) as f32 / self.duration(0.36)).clamp(0., 1.);
        if progress < 1. {
            v.multiply_opacity(0.25 + ease(progress) * 0.75);
            v.ctx().request_repaint();
        }
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt((k, self.prefs.query.is_empty()))
            .show(&mut v, |v| {
                if !self.prefs.query.trim().is_empty() {
                    heading(v, "Результаты поиска");
                    let mut found = false;
                    let query = self.prefs.query.to_lowercase();
                    for (j, (name, ic, summary)) in GROUPS.iter().enumerate() {
                        let aliases=if j==18 {"журнал логи логов отчет отчёт диагностика экспорт обновить версия сайт log export diagnostic update website"} else {""};
                        if format!("{name} {summary} {aliases}")
                            .to_lowercase()
                            .contains(query.trim())
                        {
                            found = true;
                            let b = block(v, 45.);
                            if chip(v, b.shrink(2.), ic, name, CARD, WHITE) {
                                self.setting = j;
                                self.prefs.query.clear();
                                self.prefs.drawer = false;
                                return;
                            }
                        }
                    }
                    for (i, row) in ROWS
                        .iter()
                        .enumerate()
                        .filter(|(_, r)| matches(r, &self.prefs.query))
                        .collect::<Vec<_>>()
                    {
                        found = true;
                        let b = block(v, 62.);
                        let a = hit(v, b);
                        if a.hovered() {
                            fill(v, b, 6., CARD);
                        }
                        fit(
                            v,
                            b.with_max_y(b.center().y + 4.),
                            row.name,
                            15.,
                            true,
                            WHITE,
                        );
                        label(
                            v,
                            b.left(),
                            b.center().y + 12.,
                            GROUPS[row.group].0,
                            13.,
                            false,
                            accent(v),
                        );
                        if a.clicked() {
                            self.setting = row.group;
                            self.prefs.query.clear();
                            self.prefs.spot = Some((i, self.now));
                        }
                    }
                    if !found {
                        empty(v, "Настройка не найдена")
                    }
                    return;
                }
                let b = block(v, 68.);
                fit(
                    v,
                    b.with_max_y(b.top() + 36.).with_max_x(b.right() - 46.),
                    GROUPS[k].0,
                    22.,
                    true,
                    WHITE,
                );
                fit(
                    v,
                    b.with_min_y(b.top() + 34.),
                    GROUPS[k].2,
                    13.,
                    false,
                    MUTED,
                );
                if k != 18
                    && btn(
                        v,
                        b.right() - 18.,
                        b.top() + 18.,
                        "undo-2",
                        "Сбросить раздел",
                        MUTED,
                        17.,
                    )
                {
                    self.reset_group(k);
                }
                if k==0 {let b=block(v,40.); if chip(v,b,"undo-2","Сбросить все настройки",CARD,WHITE){self.desktop.reset=true;}}
                self.special_settings(v, k);
                for (i, row) in ROWS.iter().enumerate().filter(|(_, r)| r.group == k) {
                    let (b, r) = split(v, row.name, row.help, row.wide);
                    if let Some((j, t)) = self.prefs.spot
                        && i == j
                        && self.now - t < 2.
                    {
                        if self.now - t < 0.12 {
                            v.scroll_to_rect(b, Some(Align::Center))
                        }
                        fill(
                            v,
                            b,
                            6.,
                            accent(v).gamma_multiply((2. - (self.now - t) as f32) * 0.11),
                        );
                        v.ctx().request_repaint();
                    }
                    if v.is_rect_visible(b) {
                        let mut controls = child(v, b, ("option", i));
                        (row.edit)(&mut controls, r, &mut self.s.settings);
                        if btn(
                            v,
                            b.right() - 15.,
                            r.center().y,
                            "undo-2",
                            "Сбросить параметр",
                            MUTED,
                            14.,
                        ) {
                            (row.reset)(&mut self.s.settings)
                        }
                    }
                }
                if k == 5 {
                    heading(v, "Разделы главной");
                    self.edit_sections(v);
                }
                if k == 3 {
                    self.edit_theme(v);
                }
                v.add_space(28.);
            });
    }
    fn reset_group(&mut self, k: usize) {
        let s = &mut self.s.settings;
        for row in ROWS.iter().filter(|r| r.group == k) {
            (row.reset)(s)
        }
        let d = &mut s.design;
        let def = Design::default();
        match k {
            2 => s.eq = AppSettings::default().eq,
            3 => {
                s.theme = 0;
                d.chosen = None;
                d.custom = def.custom;
            }
            4 => {
                d.nav = 0;
                s.collapsed = true;
                d.categories = def.categories;
                d.hidden.clear();
            }
            5 => d.home = def.home,
            7 => {
                d.static_bg = def.static_bg;
                d.image.clear()
            }
            8 => d.lyric_colors = def.lyric_colors,
            15 => s.keys = AppSettings::default().keys,
            _ => {}
        }
    }
    fn special_settings(&mut self, u: &mut Ui, k: usize) {
        match k {
            0 => {
                if self.real {
                    heading(u, "Discord Rich Presence");
                    let (_, r) = split(
                        u,
                        "Показывать музыку в Discord",
                        "Название трека, артист, обложка и время прослушивания. На паузе статус скрывается.",
                        false,
                    );
                    toggle(u, r, &mut self.s.discord_enabled);
                    if self.s.discord_enabled {
                        let b = block(u, 38.);
                        fit(u, b, self.discord.status(), 14., false, accent(u));
                    }
                    u.add_space(12.);
                }
                self.profiles(u)
            }
            2 => {
                let b = block(u, 40.);
                if chip(u, b, "sliders-horizontal", "Эквалайзер", CARD, WHITE) {
                    self.dialog = Some(Dialog::Equalizer)
                }
                u.add_space(16.);
                self.diagnostic_controls(u);
            }
            3 => self.themes(u),
            4 => {
                let s = &mut self.s.settings;
                if let Some(i) = nav_picker(u, s.design.nav, self.review.as_mut()) {
                    s.design.nav = i;
                    s.collapsed = i == 0 || i == 3;
                }
                if s.design.nav != 0 {
                    super::discovery::sort_nav(u, &mut s.design);
                }
            }
            5 => {
                let d = &self.s.settings.design;
                let b = block(
                    u,
                    if d.tiny {
                        76.
                    } else if d.mix_height > 0. {
                        (d.mix_height * 0.52).clamp(115., 218.)
                    } else {
                        148.
                    },
                );
                if u.is_rect_visible(b) {
                    self.visual(u, b, 0., 10., self.palette);
                    let y = b.center().y - if d.personal && !d.tiny { 21. } else { 0. };
                    mid(u, b.center().x, y, "VK Микс", 25., true, WHITE);
                    if d.subtitle && !d.tiny {
                        mid(
                            u,
                            b.center().x,
                            y + 23.,
                            "Музыка специально для вас",
                            12.,
                            false,
                            WHITE,
                        );
                    }
                    if d.personal && !d.tiny {
                        for i in 0..4 {
                            let width = (b.width() - 24.) / 4.;
                            fill(
                                u,
                                rect(
                                    b.left() + 12. + width * i as f32,
                                    b.bottom() - 35.,
                                    width - 6.,
                                    25.,
                                ),
                                5.,
                                glass(50),
                            );
                        }
                    }
                }
                u.add_space(10.);
                let b = block(u, 40.);
                if chip(u, b, "rows-3", "Изменить разделы на главной", CARD, WHITE)
                {
                    self.home_edit = true;
                    self.go(Page::Home);
                }
            }
            6 => {
                let d = &self.s.settings.design;
                let b = block(u, d.bar);
                fill(u, b, 6., color(self.colors().rgb[4]));
                let y = b.center().y;
                let size = d.art.min(b.height() - 6.);
                self.images.draw(
                    u,
                    self.cat.cover(self.s.play.id()),
                    center(b.left() + size / 2. + 6., y, size),
                    4.,
                );
                if b.width() > 440. {
                    let t = &self.cat.tracks[self.s.play.id()];
                    label(u, b.left() + size + 16., y - 9., &t.title, 14., true, WHITE);
                    if d.artist {
                        label(
                            u,
                            b.left() + size + 16.,
                            y + 11.,
                            self.cat.artist(self.s.play.id()),
                            13.,
                            false,
                            MUTED,
                        );
                    }
                }
                let x = b.center().x;
                u.painter()
                    .circle_filled(pos2(x, y), d.play_size / 2., WHITE);
                glyph(u, pos2(x, y), d.play_size * 0.45, false, Color32::BLACK);
                for (i, n) in [(-1., "skip-back"), (1., "skip-forward")] {
                    icon(u, x + i * 54., y, d.ctl, n, WHITE);
                }
                fill(
                    u,
                    rect(
                        b.left(),
                        if d.across {
                            b.top()
                        } else {
                            b.bottom() - d.thick
                        },
                        b.width() * 0.43,
                        d.thick,
                    ),
                    2.,
                    match d.progress {
                        0 => WHITE,
                        1 => accent(u),
                        _ => tint(self.palette[0], 1.),
                    },
                );
                u.add_space(10.);
                if let Some(i) = choices(
                    u,
                    &["Компактный", "Стандартный", "Расширенный"],
                    3,
                    match d.bar as usize {
                        66 => 0,
                        80 => 1,
                        100 => 2,
                        _ => 3,
                    },
                ) {
                    let d = &mut self.s.settings.design;
                    [d.bar, d.art, d.play_size, d.ctl] = [
                        [66., 44., 32., 18.],
                        [80., 56., 37., 21.],
                        [100., 74., 46., 24.],
                    ][i];
                    d.album = i == 2;
                    d.devices = i != 0;
                }
            }
            7 => {
                let b = block(u, 190.);
                if u.is_rect_visible(b) {
                    let mut v = child(u, b, "full-preview");
                    self.backdrop(&mut v, b);
                    let d = &self.s.settings.design;
                    let x = b.left()
                        + b.width()
                            * (if d.flip {
                                1. - d.ratio / 2.
                            } else {
                                d.ratio / 2.
                            });
                    let art = (d.large * 0.24).min(b.width() * 0.36).min(160.);
                    self.images.draw(
                        u,
                        self.cat.cover(self.s.play.id()),
                        center(x, b.center().y, art),
                        d.corner * 0.3,
                    );
                    mid(
                        u,
                        b.center().x * 2. - x,
                        b.center().y,
                        "Город погасил огни",
                        15.,
                        true,
                        WHITE,
                    );
                }
                let b = block(u, 48.);
                if chip(u, b.shrink(4.), "album", "Выбрать свой фон", CARD, WHITE) {
                    self.file_task(Task::Wallpaper(None));
                }
                if self.s.settings.backdrop == 3 {
                    paint_color(u, "Сплошной фон", &mut self.s.settings.design.static_bg);
                }
            }
            8 => {
                let id = self.s.play.id();
                let b = block(u, 44.);
                if chip(
                    u,
                    b.with_max_x(b.right() - 43.).shrink(2.),
                    "folder-down",
                    "Загрузить текст текущего трека",
                    CARD,
                    WHITE,
                ) {
                    self.file_task(Task::Lyrics(id))
                }
                if self.s.lyrics.contains_key(&id)
                    && btn(
                        u,
                        b.right() - 18.,
                        b.center().y,
                        "undo-2",
                        "Загрузить текст заново",
                        MUTED,
                        18.,
                    )
                {
                    self.s.lyrics.remove(&id);
                    self.s.marks.remove(&id);
                    self.sing.source = None;
                    if self.real
                        && let Some(src) = self.cat.tracks.get(id).and_then(|t| t.source.clone())
                    {
                        self.backend.load_lyrics(id, src.lyrics_key());
                    }
                }
                u.add_space(8.);
                let b = block(u, 235.);
                fill(u, b, 10., Color32::from_gray(34));
                if u.is_rect_visible(b) {
                    let v = child(u, b, "lyrics-preview");
                    self.karaoke_preview(&v, b);
                }
                u.add_space(12.);
                if let Some(i) = choices(
                    u,
                    &[
                        "Classic",
                        "Karaoke",
                        "Soft Glow",
                        "Cinematic",
                        "Minimal",
                        "Custom",
                    ],
                    3,
                    usize::MAX,
                ) {
                    if i < 5 {
                        self.reset_group(8);
                        let d = &mut self.s.settings.design;
                        match i {
                            0 => {
                                d.glow = false;
                                d.defocus = false;
                                d.sync = 3;
                                d.align = 0
                            }
                            1 => {
                                d.sync = 1;
                                d.power = 0.36
                            }
                            2 => {
                                d.power = 0.85;
                                d.halo = 13.
                            }
                            3 => {
                                d.size = 48.;
                                d.weight = 2;
                                d.leading = 2.2;
                                d.shade = 0.74;
                                d.tint = true
                            }
                            _ => {
                                d.size = 31.;
                                d.glow = false;
                                d.defocus = false;
                                d.fade = false;
                            }
                        }
                    } else {
                        let p = u.next_widget_position();
                        u.scroll_to_rect(Rect::from_min_size(p, Vec2::ZERO), Some(Align::TOP))
                    }
                }
                for (i, t) in ["Активный текст", "Будущие слова", "Соседние строки"]
                    .iter()
                    .enumerate()
                {
                    paint_color(u, t, &mut self.s.settings.design.lyric_colors[i]);
                }
            }
            9 => {
                let d = &mut self.s.settings.design;
                let b = block(u, d.item * 3. + 24.);
                let b = Rect::from_center_size(
                    b.center(),
                    vec2(b.width().min(348.), d.item * 3. + 12.),
                );
                let theme = self.s.settings.colors(self.palette);
                let d = &self.s.settings.design;
                u.painter().add(
                    Shadow {
                        offset: [0, 5],
                        blur: 18,
                        spread: 0,
                        color: black((180. * d.menu_shadow) as u8),
                    }
                    .as_shape(b, CornerRadius::same(d.menu_radius as u8)),
                );
                fill(
                    u,
                    b,
                    d.menu_radius,
                    color(theme.rgb[5]).gamma_multiply(1. - self.s.settings.transparency),
                );
                for (i, (t, n)) in [
                    ("Добавить в плейлист", "list-plus"),
                    ("К исполнителю", "user-round"),
                    ("К альбому", "disc-3"),
                ]
                .iter()
                .enumerate()
                {
                    let b = rect(
                        b.left() + 6.,
                        b.top() + 6. + i as f32 * d.item,
                        b.width() - 12.,
                        d.item,
                    );
                    if i == 0 {
                        fill(u, b, 4., glass(21))
                    }
                    if d.icons {
                        icon(u, b.left() + 21., b.center().y, d.menu_icon, n, MUTED)
                    }
                    label(
                        u,
                        b.left() + if d.icons { 46. } else { 12. },
                        b.center().y,
                        t,
                        d.menu_font,
                        false,
                        WHITE,
                    );
                    if i == 0 {
                        icon(
                            u,
                            b.right() - 18.,
                            b.center().y,
                            16.,
                            "chevron-right",
                            MUTED,
                        )
                    }
                }
                u.add_space(14.);
                if let Some(i) = choices(u, &["Компактный", "Комфортный", "Крупный"], 3, usize::MAX)
                {
                    let d = &mut self.s.settings.design;
                    [d.item, d.menu_font, d.menu_icon] =
                        [[34., 14., 17.], [40., 15., 19.], [48., 17., 22.]][i];
                }
            }
            12 => {
                let b = block(u, 40.);
                if chip(u, b, "list-music", "Мои плейлисты", CARD, WHITE) {
                    self.go(Page::Lists)
                }
            }
            13 => {
                let b = block(u, 40.);
                if chip(u, b, "sliders-horizontal", "Настроить VK Микс", CARD, WHITE) {
                    if self.real {
                        self.configure_mix()
                    } else {
                        self.draft = self.s.mix;
                        self.dialog = Some(Dialog::Mix)
                    }
                }
            }
            14 => {
                let b = block(u, 42.);
                if chip(
                    u,
                    b,
                    "trash-2",
                    &format!(
                        "Очистить кэш · {:.1} МБ",
                        self.images.size() as f32 / 1048576.
                    ),
                    CARD,
                    WHITE,
                ) {
                    self.images.clear();
                }
                if self.real {
                    self.library_settings(u)
                }
            }
            15 => {
                for (i, t) in ACTIONS.iter().enumerate() {
                    let b = block(u, 48.);
                    let w = b.width().min(350.) * 0.49;
                    fit(u, b.with_max_x(b.right() - w - 4.), t, 14., false, WHITE);
                    if chip(
                        u,
                        b.with_min_x(b.right() - w).shrink(4.),
                        "",
                        if self.binding == Some(i) {
                            "Нажмите клавиши"
                        } else {
                            &self.s.settings.keys[i]
                        },
                        CARD,
                        accent(u),
                    ) {
                        self.binding = Some(i)
                    }
                }
            }
            18 => self.about_wavely(u),
            _ => {}
        }
        u.add_space(12.);
    }
    pub(super) fn export_log(&mut self) {
        if !self.s.settings.playback_log {
            self.notify("Включите запись лога в настройках воспроизведения");
            return;
        }
        if self.prefs.file.is_some() {
            return;
        }
        let play = &self.s.play;
        let report =
            crate::diagnostics::report(self.backend.engine.status.state(), play.volume, play.muted);
        self.file_task(Task::Diagnostics(report));
    }

    fn diagnostic_controls(&mut self, u: &mut Ui) {
        let c = accent(u);
        let width = u.available_width();
        let narrow = width < 405.;
        let enabled = self.s.settings.playback_log;
        let card = block(
            u,
            if !enabled {
                94.
            } else if narrow {
                180.
            } else {
                146.
            },
        );
        fill(u, card, 14., CARD);
        let x = card.left() + 18.;
        let y = card.top();
        let end = card.right() - 18.;
        icon(u, x + 10., y + 26., 18., "audio-lines", c);
        let tr = super::locale::tr;
        fit(
            u,
            rect(x + 29., y + 12., (end - x - 90.).max(0.), 28.),
            tr(u, "Запись лога воспроизведения"),
            16.,
            true,
            WHITE,
        );
        toggle(
            u,
            rect(end - 44., y + 10., 44., 32.),
            &mut self.s.settings.playback_log,
        );
        if enabled != self.s.settings.playback_log {
            crate::diagnostics::set_enabled(self.s.settings.playback_log);
            u.ctx().request_repaint();
            return;
        }
        let (first, second) = if enabled {
            (
                "Повторите сбой и сохраните лог до закрытия Wavely.",
                "При выключении записи журнал очистится.",
            )
        } else {
            (
                "Включите перед повторением ошибки.",
                "Журнал хранится в памяти и не отправляется автоматически.",
            )
        };
        fit(
            u,
            rect(x, y + 43., end - x, 21.),
            tr(u, first),
            13.,
            false,
            MUTED,
        );
        fit(
            u,
            rect(x, y + 64., end - x, 21.),
            tr(u, second),
            13.,
            false,
            MUTED,
        );
        if !enabled {
            return;
        }
        if width > 530. {
            let b = rect(end - 174., y + 14., 112., 24.);
            fill(u, b, 6., glass(15));
            mid(
                u,
                b.center().x,
                b.center().y,
                "Ctrl + Shift + D",
                12.,
                true,
                MUTED,
            );
        }
        let w = if narrow { end - x } else { 183. };
        let primary = rect(x, y + 95., w, 36.);
        if chip(
            u,
            primary,
            "download",
            "Экспорт лога",
            c,
            Color32::from_rgb(10, 12, 16),
        ) {
            self.export_log();
        }
        let clear = if narrow {
            rect(x, y + 135., w, 34.)
        } else {
            rect(primary.right() + 10., primary.top(), 132., 36.)
        };
        if chip(u, clear, "trash-2", "Очистить", glass(14), WHITE) {
            crate::diagnostics::clear();
            self.notify("Журнал очищен");
        }
    }

    fn about_wavely(&mut self, u: &mut Ui) {
        let c = accent(u);
        let banner = block(u, 112.);
        fill(u, banner, 16., CARD);
        fill(u, banner, 16., c.gamma_multiply(0.06));
        line(u, banner, 16., glass(15));
        let texture_id = Id::new("about-icon");
        let texture = u
            .ctx()
            .data(|d| d.get_temp::<TextureHandle>(texture_id))
            .unwrap_or_else(|| {
                let rgba = ::image::load_from_memory(include_bytes!("../../assets/logo.png"))
                    .unwrap()
                    .into_rgba8();
                let logo = ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                );
                let tex = u.ctx().load_texture("Wavely", logo, TextureOptions::LINEAR);
                u.ctx().data_mut(|d| d.insert_temp(texture_id, tex.clone()));
                tex
            });
        let y = banner.center().y;
        u.painter().image(
            texture.id(),
            center(banner.left() + 54., y, 68.),
            rect(0., 0., 1., 1.),
            WHITE,
        );
        let x = banner.left() + 105.;
        label(u, x, y - 14., "Wavely", 26., true, WHITE);
        let ver = rect(x + 108., y - 25., 61., 24.);
        fill(u, ver, 12., c.gamma_multiply(0.15));
        mid(
            u,
            ver.center().x,
            ver.center().y,
            env!("CARGO_PKG_VERSION"),
            12.,
            true,
            c,
        );
        fit(
            u,
            rect(x, y + 5., banner.right() - x - 10., 26.),
            "Независимый клиент VK Музыки",
            14.,
            false,
            MUTED,
        );
        u.add_space(19.);
        self.update_controls(u);
        u.add_space(15.);
        self.diagnostic_controls(u);
        u.add_space(19.);
        heading(u, "Разработчик и проект");
        let links = [
            (
                "Сайт Wavely",
                "wavely.soslaxx.xyz",
                "https://wavely.soslaxx.xyz",
                "compass",
            ),
            (
                "Поддержать проект",
                "soslaxx.xyz/donate",
                "https://soslaxx.xyz/donate",
                "heart",
            ),
            ("Telegram", "@soslaxx", "https://t.me/soslaxx", "send"),
            (
                "GitHub",
                "soslaxx/wavely",
                "https://github.com/soslaxx/wavely",
                "code",
            ),
            (
                "Личный сайт",
                "soslaxx.xyz",
                "https://soslaxx.xyz",
                "compass",
            ),
            ("ВКонтакте", "vk.ru/soslaxx", "https://vk.ru/soslaxx", "vk"),
        ];
        let cols = if u.available_width() >= 555. { 2 } else { 1 };
        for pair in links.chunks(cols) {
            let row = block(u, 84.);
            let width = (row.width() + 12.) / cols as f32;
            for (i, &(name, handle, url, symbol)) in pair.iter().enumerate() {
                let b = rect(row.left() + i as f32 * width, row.top(), width - 12., 72.);
                let a = hit(u, b);
                let h = hover(u, &a);
                fill(u, b, 12., CARD);
                fill(u, b, 12., glass((h * 15.) as u8));
                let x = b.left() + 32.;
                let y = b.center().y;
                fill(u, center(x, y, 36.), 18., c.gamma_multiply(0.11));
                let stroke = Stroke::new(1.6_f32, c);
                match symbol {
                    "send" => {
                        let path = vec![
                            pos2(x - 9., y - 1.),
                            pos2(x + 8., y - 8.),
                            pos2(x + 2., y + 9.),
                            pos2(x - 1., y + 2.),
                        ];
                        u.painter().add(Shape::closed_line(path, stroke));
                        u.painter()
                            .line_segment([pos2(x - 1., y + 2.), pos2(x + 8., y - 8.)], stroke);
                    }
                    "code" => {
                        for side in [-1., 1.] {
                            u.painter().add(Shape::line(
                                vec![
                                    pos2(x + 5. * side, y - 5.),
                                    pos2(x + 10. * side, y),
                                    pos2(x + 5. * side, y + 5.),
                                ],
                                stroke,
                            ));
                        }
                        u.painter()
                            .line_segment([pos2(x + 2., y - 8.), pos2(x - 2., y + 8.)], stroke);
                    }
                    _ => icon(u, x, y, 18., symbol, c),
                }
                label(u, x + 32., y - 10., name, 15., true, WHITE);
                fit(
                    u,
                    rect(x + 32., y, b.width() - 96., 24.),
                    handle,
                    13.,
                    false,
                    MUTED,
                );
                icon(
                    u,
                    b.right() - 22. + h * 2.,
                    y,
                    17.,
                    "arrow-right",
                    if a.hovered() { c } else { DIM },
                );
                if a.clicked() {
                    u.ctx().open_url(OpenUrl::new_tab(url));
                }
            }
        }
        u.add_space(8.);
        for t in [
            if cfg!(target_os = "linux") {
                "Rust  ·  egui  ·  mpv"
            } else {
                "Rust  ·  egui  ·  Windows Media Foundation"
            },
            "Onest  ·  SIL OFL     /     Lucide  ·  ISC, MIT",
        ] {
            let b = block(u, 22.);
            fit(u, b, t, 12., false, DIM);
        }
    }
    fn themes(&mut self, u: &mut Ui) {
        let n = (u.available_width() / 146.).clamp(2., 4.) as usize;
        let s = &mut self.s.settings;
        for row in (0..8).step_by(n) {
            let b = block(u, 118.);
            let w = b.width() / n as f32;
            for i in row..(row + n).min(8) {
                let t = if i == 7 {
                    {
                        let mut adaptive = s.clone();
                        adaptive.theme = i;
                        adaptive.colors(self.palette)
                    }
                } else {
                    Theme::built(i)
                };
                let b = rect(b.left() + w * (i - row) as f32, b.top(), w - 10., 81.);
                let a = hit(u, b.with_max_y(b.bottom() + 28.));
                let x = b.left();
                let y = b.top();
                fill(u, b, 9., t.base());
                fill(u, rect(x + 4., y + 4., 26., 57.), 4., color(t.rgb[2]));
                for j in 0..3 {
                    fill(
                        u,
                        rect(x + 10., y + 10. + j as f32 * 16., 13., 12.),
                        3.,
                        if j == 0 { t.accent() } else { glass(30) },
                    )
                }
                fill(
                    u,
                    rect(x + 35., y + 8., b.width() - 43., 27.),
                    5.,
                    color(t.rgb[1]),
                );
                fill(u, rect(x + 41., y + 15., b.width() * 0.34, 4.), 2., WHITE);
                fill(
                    u,
                    rect(x + 41., y + 24., b.width() * 0.22, 3.),
                    2.,
                    glass(124),
                );
                for j in 0..3 {
                    fill(
                        u,
                        rect(
                            x + 35. + j as f32 * (b.width() - 40.) / 3.,
                            y + 39.,
                            (b.width() - 51.) / 3.,
                            19.,
                        ),
                        3.,
                        t.accent().gamma_multiply(0.35 + j as f32 * 0.16),
                    );
                }
                fill(
                    u,
                    rect(x + 4., y + 63., b.width() - 8., 14.),
                    3.,
                    color(t.rgb[4]),
                );
                u.painter()
                    .circle_filled(pos2(b.center().x, y + 70.), 5., t.accent());
                line(
                    u,
                    b,
                    9.,
                    if s.theme == i {
                        accent(u)
                    } else if a.hovered() {
                        WHITE
                    } else {
                        glass(39)
                    },
                );
                fit(
                    u,
                    rect(x, y + 81., b.width(), 26.),
                    &t.name,
                    13.,
                    s.theme == i,
                    if s.theme == i { accent(u) } else { WHITE },
                );
                if a.clicked() {
                    s.theme = i;
                    s.design.chosen = None;
                    s.design.auto_color = false;
                }
            }
        }
        let mut value = hex(s.colors(self.palette).accent());
        let b = block(u, 42.);
        let mut changed = false;
        for (i, c) in ACCENTS
            .into_iter()
            .chain(s.design.recent.iter().copied().map(color))
            .take((b.width() / 40.) as usize)
            .enumerate()
        {
            let b = center(b.left() + 18. + i as f32 * 40., b.center().y, 31.);
            u.painter().circle_filled(b.center(), 15., c);
            if value == hex(c) {
                icon(u, b.center().x, b.center().y, 17., "check", Color32::BLACK)
            }
            if hit(u, b).clicked() {
                value = hex(c);
                changed = true;
            }
        }
        if paint_color(u, "Акцентный цвет", &mut value) || changed {
            s.design.chosen = Some(value);
            s.design.auto_color = false;
            s.design.recent.retain(|&x| x != value);
            s.design.recent.insert(0, value);
            s.design.recent.truncate(6);
            if s.theme == 8 {
                s.design.custom.rgb[6] = value;
                s.design.chosen = None;
            }
        }
    }
    fn edit_theme(&mut self, u: &mut Ui) {
        heading(u, "Своя тема");
        let s = &mut self.s.settings;
        if s.theme != 8 {
            let b = block(u, 42.);
            if chip(u, b, "copy", "Создать на основе текущей", CARD, WHITE) {
                s.design.custom = s.colors(self.palette);
                s.design.custom.name = "Моя тема".into();
                s.theme = 8;
                s.design.chosen = None;
                s.design.auto_color = false;
                self.prefs.theme = "Моя тема".into();
            }
        } else {
            let t = &mut s.design.custom;
            for (i, name) in [
                "Фон",
                "Поверхности",
                "Боковая панель",
                "Верхняя панель",
                "Плеер",
                "Меню",
                "Акцент",
                "Основной текст",
                "Вторичный текст",
            ]
            .iter()
            .enumerate()
            {
                if paint_color(u, name, &mut t.rgb[i]) && i == 6 {
                    s.design.chosen = None;
                    s.design.auto_color = false;
                }
            }
            for (name, v, min, max, def) in [
                ("Непрозрачность", &mut t.opacity, 0.5, 1., 1.),
                ("Скругление", &mut t.radius, 0., 18., 7.),
                ("Тени", &mut t.shadow, 0., 1., 1.),
                ("Разделители", &mut t.lines, 0., 2., 1.),
            ] {
                let (_, r) = split(u, name, "", true);
                number(u, r, v, min, max, if max > 2. { 1. } else { 0.05 }, "", def);
            }
            let b = block(u, 44.);
            field(
                u,
                b,
                "my-theme",
                &mut self.prefs.theme,
                "Название темы",
                false,
            );
            if let Some(i) = choices(u, &["Сохранить", "Копия", "Экспорт"], 3, 99)
            {
                let mut t = t.clone();
                if !self.prefs.theme.trim().is_empty() {
                    t.name = self.prefs.theme.trim().chars().take(55).collect();
                }
                if i == 1 {
                    t.name.push_str(" · копия");
                }
                if i == 2 {
                    self.file_task(Task::Export(Bundle::Theme(t)))
                } else {
                    if i == 0 {
                        let original = self.s.settings.design.custom.name.clone();
                        self.s.themes.retain(|v| v.name != original);
                    }
                    self.save_theme(t);
                }
            }
        }
        for t in &self.s.themes {
            let b = block(u, 44.);
            if chip(u, b.shrink(3.), "palette", &t.name, CARD, WHITE) {
                self.s.settings.design.custom = t.clone();
                self.prefs.theme = t.name.clone();
                self.s.settings.design.chosen = None;
                self.s.settings.design.auto_color = false;
                self.s.settings.theme = 8;
            }
        }
        self.import_button(u);
    }
    fn save_theme(&mut self, t: Theme) {
        self.prefs.theme = t.name.clone();
        self.s.themes.retain(|v| v.name != t.name);
        self.s.themes.push(t.clone());
        self.s.settings.theme = 8;
        self.s.settings.design.custom = t;
        self.s.settings.design.chosen = None;
        self.s.settings.design.auto_color = false;
    }
    fn apply_profile(&mut self, mut s: AppSettings) {
        let old = &self.s.settings;
        s.order = old.order.clone();
        s.pins = old.pins.clone();
        s.size = old.size;
        s.migrate();
        self.panel = s.mode;
        self.s.settings = s;
    }
    fn profiles(&mut self, u: &mut Ui) {
        heading(u, "Профили");
        if let Some(i) = choices(
            u,
            &["Minimal", "Midnight", "Classic", "Immersive", "Performance"],
            5,
            99,
        ) {
            let mut s = self.s.settings.clone();
            s.design = Design::default();
            s.theme = 0;
            s.dynamic = true;
            s.motion = true;
            s.reduce = false;
            s.blur = true;
            s.collapsed = true;
            s.darkness = 0.61;
            match i {
                0 => {
                    s.theme = 4;
                    s.dynamic = false;
                    s.design.bar = 66.;
                    s.design.devices = false;
                    s.design.glow = false;
                }
                2 => {
                    s.theme = 3;
                    s.design.nav = 1;
                    s.collapsed = false
                }
                3 => {
                    s.theme = 7;
                    s.design.large = 710.;
                    s.design.drift = 0.45;
                    s.darkness = 0.51;
                    s.design.size = 46.;
                    s.design.power = 0.78
                }
                4 => {
                    s.blur = false;
                    s.motion = false;
                    s.dynamic = false;
                    s.design.glow = false;
                    s.design.defocus = false;
                    s.backdrop = 2
                }
                _ => {}
            }
            self.apply_profile(s);
        }
        for p in &self.s.profiles {
            let b = block(u, 44.);
            if chip(u, b.shrink(2.), "user-round", &p.name, CARD, WHITE) {
                self.prefs.name = p.name.clone();
                self.apply_profile(p.settings.clone());
                break;
            }
        }
        u.add_space(10.);
        let b = block(u, 40.);
        field(
            u,
            b,
            "profile-name",
            &mut self.prefs.name,
            "Название профиля",
            false,
        );
        u.add_space(6.);
        if let Some(i) = choices(u, &["Сохранить", "Копия", "Экспорт"], 3, 99)
        {
            let mut name = self.prefs.name.trim().to_owned();
            if name.is_empty() {
                name = format!("Профиль {}", self.s.profiles.len() + 1)
            }
            if i == 1 {
                name.push_str(" · копия")
            }
            let p = crate::config::Profile {
                name,
                settings: self.s.settings.clone(),
            };
            if i == 2 {
                self.file_task(Task::Export(Bundle::Profile(Box::new(p))))
            } else {
                self.save_profile(p)
            }
        }
        self.import_button(u);
    }
    fn import_button(&mut self, u: &mut Ui) {
        let b = block(u, 43.);
        if chip(
            u,
            b.shrink(2.),
            "folder-down",
            "Импорт темы или профиля",
            CARD,
            WHITE,
        ) {
            self.file_task(Task::Import)
        }
    }
    fn save_profile(&mut self, p: crate::config::Profile) {
        self.s.profiles.retain(|v| v.name != p.name);
        self.prefs.name = p.name.clone();
        self.s.profiles.push(p);
    }
    fn file_task(&mut self, t: Task) {
        if self.prefs.file.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.prefs.file = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(t.run());
        });
    }
    pub(super) fn poll_files(&mut self, c: &Context) {
        if let Some(rx) = &self.prefs.file {
            let Ok(result) = rx.try_recv() else {
                c.request_repaint_after(Duration::from_millis(90));
                return;
            };
            self.prefs.file = None;
            match result {
                Err(e) => {
                    if !e.is_empty() {
                        self.notify(e)
                    }
                }
                Ok(Load::Data(Bundle::Profile(p))) => {
                    self.apply_profile(p.settings.clone());
                    self.save_profile(*p);
                }
                Ok(Load::Data(Bundle::Theme(t))) => self.save_theme(t),
                Ok(Load::Image(path, img)) => {
                    self.prefs.wallpaper =
                        Some(c.load_texture("wallpaper", img, TextureOptions::LINEAR));
                    self.s.settings.backdrop = 5;
                    self.prefs.loaded = path.clone();
                    self.s.settings.design.image = path;
                }
                Ok(Load::Lyrics(id, raw)) => {
                    self.s.lyrics.insert(id, raw);
                    self.s.marks.remove(&id);
                    self.sing.source = None;
                    self.notify("Текст сохранён для трека")
                }
                Ok(Load::Done) => self.notify("Файл сохранён"),
            }
        }
        let s = &self.s.settings;
        if self.prefs.file.is_none()
            && s.backdrop == 5
            && !s.design.image.is_empty()
            && self.prefs.loaded != s.design.image
        {
            self.prefs.loaded = s.design.image.clone();
            self.file_task(Task::Wallpaper(Some(self.prefs.loaded.clone())))
        }
    }
}
fn nav_picker(
    u: &mut Ui,
    selected: usize,
    mut test: Option<&mut super::review::Review>,
) -> Option<usize> {
    let mut picked = None;
    let columns = if u.available_width() > 560. { 4 } else { 2 };
    let mut row = Rect::NOTHING;
    for (i, name) in ["Библиотека", "Категории", "Вместе", "Иконки"]
        .iter()
        .enumerate()
    {
        if i % columns == 0 {
            row = block(u, 131.);
        }
        let w = row.width() / columns as f32;
        let b = rect(
            row.left() + w * (i % columns) as f32,
            row.top() + 3.,
            w - 9.,
            89.,
        );
        if let Some(test) = test.as_mut() {
            test.nav_centers[i] = b.center();
        }
        let a = hit(u, b.with_max_y(b.bottom() + 30.));
        let on = selected == i;
        fill(u, b, 8., CARD);
        let side = [0.19, 0.43, 0.36, 0.15][i] * b.width();
        let x = b.left() + 6.;
        let y = b.top() + 6.;
        fill(u, rect(x, y, side, 77.), 5., black(142));
        for j in 0..5 {
            let tile = i == 0 || i == 2 && j >= 2;
            let color = if j == 0 {
                accent(u)
            } else if tile {
                color([0x89b3fd, 0xc45c76, 0x896cf4, 0x3e97aa, 0xe29f6a][j])
            } else {
                MUTED
            };
            let at = y + 9. + j as f32 * 14.;
            fill(
                u,
                center(
                    if i == 0 || i == 3 {
                        x + side / 2.
                    } else {
                        x + 10.
                    },
                    at,
                    if tile { 11. } else { 6. },
                ),
                2.,
                color,
            );
            if i == 1 || i == 2 {
                fill(u, rect(x + 19., at - 1.5, side - 26., 3.), 1., glass(170))
            }
        }
        let l = x + side + 6.;
        let w = b.right() - l - 6.;
        fill(u, rect(l, y, w, 34.), 4., accent(u).gamma_multiply(0.35));
        u.painter()
            .circle_filled(pos2(l + w / 2., y + 17.), 6., WHITE);
        for j in 0..3 {
            fill(
                u,
                rect(l + j as f32 * w / 3., y + 41., w / 3. - 3., 31.),
                4.,
                glass(26),
            );
        }
        line(
            u,
            b,
            8.,
            if on {
                accent(u)
            } else if a.hovered() {
                WHITE
            } else {
                glass(30)
            },
        );
        mid(
            u,
            b.center().x,
            b.bottom() + 16.,
            name,
            13.,
            true,
            if on { accent(u) } else { WHITE },
        );
        if a.clicked() {
            picked = Some(i)
        }
    }
    picked
}
fn paint_color(u: &mut Ui, name: &str, v: &mut u32) -> bool {
    let b = block(u, 46.);
    let y = b.center().y;
    let x = b.right() - 147.;
    fit(u, b.with_max_x(x - 5.), name, 14., false, WHITE);
    let mut rgb = color(*v).to_array()[..3].try_into().unwrap();
    let mut w = child(u, rect(x, y - 14., 36., 28.), name);
    w.spacing_mut().interact_size = vec2(34., 28.);
    let changed = w.color_edit_button_srgb(&mut rgb).changed();
    let id = u.id().with(("hex", name));
    let mut text = u
        .data(|m| m.get_temp::<String>(id))
        .unwrap_or_else(|| format!("#{:06X}", *v));
    let a = field(
        u,
        rect(x + 42., y - 17., 103., 34.),
        &format!("hex-{name}"),
        &mut text,
        "#RRGGBB",
        false,
    );
    if a.has_focus() {
        u.data_mut(|m| m.insert_temp(id, text.clone()));
    } else {
        u.data_mut(|m| m.remove::<String>(id));
    }
    if changed {
        *v = hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        return true;
    }
    let code = text.trim_start_matches('#');
    if a.changed()
        && code.len() == 6
        && let Ok(n) = u32::from_str_radix(code, 16)
    {
        *v = n;
        return true;
    }
    false
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", content = "data")]
enum Bundle {
    Theme(Theme),
    Profile(Box<crate::config::Profile>),
}
fn decode(bytes: &[u8]) -> Result<Bundle, String> {
    let (version, data): (u8, Bundle) =
        serde_json::from_slice(bytes).map_err(|_| "Неверный формат JSON")?;
    if version != 3
        || !match &data {
            Bundle::Theme(t) => t.valid(),
            Bundle::Profile(p) => !p.name.trim().is_empty() && p.settings.design.custom.valid(),
        }
    {
        return Err("Проверьте версию и данные файла".into());
    }
    Ok(data)
}
enum Load {
    Lyrics(usize, String),
    Done,
    Data(Bundle),
    Image(String, ColorImage),
}
enum Task {
    Diagnostics(String),
    Lyrics(usize),
    Import,
    Export(Bundle),
    Wallpaper(Option<String>),
}
impl Task {
    fn run(self) -> Result<Load, String> {
        let json = || rfd::FileDialog::new().add_filter("Wavely", &["json"]);
        match self {
            Task::Diagnostics(report) => {
                let name = format!(
                    "Wavely-{}-{}.txt",
                    env!("CARGO_PKG_VERSION"),
                    crate::accounts::now_ts()
                );
                let path = rfd::FileDialog::new()
                    .set_title("Сохранить журнал Wavely")
                    .add_filter("Текстовый файл", &["txt"])
                    .set_file_name(name)
                    .save_file()
                    .ok_or_else(String::new)?;
                std::fs::write(path, report).map_err(|_| "Не удалось сохранить журнал")?;
                Ok(Load::Done)
            }
            Task::Lyrics(id) => {
                let p = rfd::FileDialog::new()
                    .add_filter("Текст песни", &["txt", "lrc", "ttml", "xml", "json"])
                    .pick_file()
                    .ok_or_else(String::new)?;
                if p.metadata().map_or(true, |m| m.len() > 262144) {
                    return Err("Размер файла превышает 256 КБ".into());
                }
                let text = std::fs::read_to_string(p).map_err(|_| "Нужен файл в UTF-8")?;
                let raw = text.trim_start_matches('\u{feff}').to_owned();
                let rows = crate::lyrics::parse(&raw);
                if rows.len() > 600
                    || !rows.iter().any(|r| !r.text.trim().is_empty())
                    || rows.iter().any(|r| r.text.chars().count() > 320)
                {
                    return Err("Проверьте текст или длину строк".into());
                }
                Ok(Load::Lyrics(id, raw))
            }
            Task::Export(v) => {
                let path = json()
                    .set_file_name("vk-music.json")
                    .save_file()
                    .ok_or_else(String::new)?;
                let data = serde_json::to_vec_pretty(&(3, v)).map_err(|_| "Ошибка экспорта")?;
                std::fs::write(path, data).map_err(|_| "Не удалось сохранить файл")?;
                Ok(Load::Done)
            }
            Task::Import => {
                let path = json().pick_file().ok_or_else(String::new)?;
                if path.metadata().map_or(true, |m| m.len() > 4_194_304) {
                    return Err("Проверьте размер файла".into());
                }
                let b = std::fs::read(path).map_err(|_| "Ошибка чтения")?;
                decode(&b).map(Load::Data)
            }
            Task::Wallpaper(path) => {
                let path = if let Some(p) = path {
                    p.into()
                } else {
                    rfd::FileDialog::new()
                        .add_filter("Фон", &["jpg", "jpeg", "png"])
                        .pick_file()
                        .ok_or_else(String::new)?
                };
                let img = image::open(&path)
                    .map_err(|_| "Не удалось открыть фон")?
                    .thumbnail(2560, 2560)
                    .to_rgba8();
                Ok(Load::Image(
                    path.to_string_lossy().to_string(),
                    ColorImage::from_rgba_unmultiplied(
                        [img.width() as usize, img.height() as usize],
                        &img,
                    ),
                ))
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn theme_roundtrip() {
        let mut t = Theme::built(5);
        t.rgb[1] = 0x123456;
        let buf = serde_json::to_vec(&(3, Bundle::Theme(t.clone()))).unwrap();
        assert!(matches!(decode(&buf),Ok(Bundle::Theme(other))if t==other));
        assert!(decode(b"{}").is_err());
    }
    #[test]
    fn search_by_synonym() {
        assert!(
            ROWS.iter()
                .any(|r| r.name == "Размытие" && matches(r, "фон"))
        );
        assert!(ROWS.iter().any(|r| r.group == 4 && matches(r, "меню")));
    }
}
