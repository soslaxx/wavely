use super::*;
use std::time::Instant;
#[derive(Default)]
pub(super) struct Review {
    stage: usize,
    max_row: usize,
    expected_album: usize,
    dragged_id: usize,
    pub(super) playlist_center: Pos2,
    pub(super) like_x: f32,
    pub nav_centers: [Pos2; 4],
    checks: Vec<String>,
    frames: usize,
    waiting: bool,
    start: Option<Instant>,
    samples: Vec<f64>,
    writer: Vec<std::thread::JoinHandle<()>>,
}
impl App {
    pub(super) fn review_frame(&mut self, c: &Context) {
        let mut test = self.review.take().unwrap();
        c.request_repaint();
        let k = test.stage;
        if k == NAMES.len() {
            self.account_dialog = false;
            let f = test.frames;
            if f == 1515 {
                self.panel = 0;
                self.go(Page::Artist(0));
            }
            if f == 1548 {
                self.navigate(true);
            }
            if f == 5 {
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1440., 900.)));
            }
            // Wait before clicking controls that move during panel transitions.
            if (f == 790 && self.panel == 0
                && c.animate_bool_with_time(Id::new("panel-slide"), false, self.duration(0.39))
                    > 0.001)
                || (f == 1280
                    && self.s.settings.design.nav == 1
                    && !self.s.settings.collapsed
                    && c.animate_bool_with_time(Id::new("sidebar"), true, self.duration(0.36))
                        < 0.999)
            {
                self.review = Some(test);
                return;
            }
            // The drag starts on a handle that moves with the queue panel.
            if f == 710
                && self.panel == 1
                && c.animate_bool_with_time(Id::new("panel-slide"), true, self.duration(0.39))
                    < 0.999
            {
                self.review = Some(test);
                return;
            }
            // The filter is only available after the library expands.
            if f == 1000
                && !self.s.settings.collapsed
                && c.animate_bool_with_time(Id::new("sidebar"), true, self.duration(0.36)) < 0.999
            {
                self.review = Some(test);
                return;
            }
            if f == 770 {
                self.s.settings.auto_panel = true;
            }
            if f == 580 {
                test.expected_album =
                    self.cat.tracks[self.filters.cache.first().copied().unwrap_or(0)].album;
            }
            if f == 620 {
                test.dragged_id = self.filters.cache.first().copied().unwrap_or(0);
            }
            if f == 1161 {
                self.popup(Menu::Nav, pos2(10., 45.));
            }
            if f == 1161 {
                self.panel = 0;
            }
            if f == 1250 {
                self.panel = 0;
                self.go(Page::Settings);
                self.setting = 4;
            }
            if (1300..1320).contains(&f) {
                self.go(Page::Genre(f - 1300))
            }
            if (1320..1326).contains(&f) {
                self.go(Page::Pair(f - 1320))
            }
            if (1326..1333).contains(&f) {
                self.go(Page::Station(f - 1326))
            }
            if (1333..1352).contains(&f) {
                self.go(Page::Station(f - 1333 + 10))
            }
            if (1352..1379).contains(&f) {
                self.go(Page::Station(f - 1352 + 42))
            }
            if (1379..1398).contains(&f) {
                self.go(Page::Settings);
                self.setting = f - 1379;
            }
            if (1398..1427).contains(&f) {
                self.go(Page::Home);
                self.s.settings.design.home.rotate_left(1);
            }
            if f == 1427 {
                self.s.settings.design.home = sections();
                self.full = true;
                self.stage = 2;
                self.s.play.playing = false;
                self.s.play.pos = 2.;
                self.s.lyrics.insert(self.s.play.id(),"[00:00.00]A<00:04.00>Б<00:08.00>\n[00:09.00]Кириллица и слова на английском с переносами в узкой колонке".into());
                self.sing.source = None;
            }
            if f == 1442 {
                self.s.play.pos = 10.;
            }
            if f == 1452 {
                self.s.play.pos = 2.;
            }
            if f == 1462 {
                self.step(true);
            }
            if f == 1470 {
                self.s.play.playing = false;
                self.full = false;
                self.go(Page::Settings);
                self.setting = 8;
            }
            if f == 1484 {
                self.prefs.query = "сила размытия".into();
            }
            let check = match f {
                1515 => Some((
                    "settings search result",
                    self.prefs.query.is_empty() && self.setting == 8,
                )),

                1177 => Some(("nested navigation", self.popup_state.depth() == 2)),
                1196 => Some((
                    "escape one level",
                    self.popup_state.depth() == 1 && self.menu.is_some(),
                )),
                1212 => Some(("close navigation", self.menu.is_none())),
                1236 => Some(("zoom key", self.s.settings.design.zoom == 3)),
                1248 => Some(("zoom reset", self.s.settings.design.zoom == 2)),
                1276 => Some(("select category sidebar", self.s.settings.design.nav == 1)),
                1296 => Some((
                    "compact library again",
                    self.s.settings.design.nav == 0 && self.s.settings.collapsed,
                )),
                1300..=1378 => Some((
                    "discovery route",
                    !self.ids_for(self.s.page).is_empty()
                        && !self.page_name(self.s.page).is_empty(),
                )),
                1439 | 1460 => Some((
                    "pause at half letter",
                    (self.sing.engine.lines[0].cursor(self.s.play.pos, 1, true) - 0.5).abs()
                        < 0.001
                        && self.lyric == 0,
                )),
                1450 => Some(("seek to next line", self.lyric == 1)),
                1468 => Some(("lyrics switch", self.sing.engine.lines.len() == 36)),

                0 => {
                    self.s = Saved::default();
                    self.s.settings.auto_panel = false;
                    self.home_edit = false;
                    self.prefs.query.clear();
                    self.menu = None;
                    self.filters = Filters {
                        dirty: true,
                        ..Default::default()
                    };
                    self.full = false;
                    self.stage = 0;
                    self.dialog = None;
                    self.s.settings.collapsed = true;
                    self.panel = 0;
                    c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1440., 900.)));
                    None
                }
                1545 => Some(("artist all tracks", self.s.page == Page::ArtistTracks(0))),
                1555 => Some(("back to artist", self.s.page == Page::Artist(0))),
                75 => Some(("play", self.s.play.playing)),
                86 => Some(("pause key", !self.s.play.playing)),
                98 => Some(("next", self.s.play.id() == 1)),
                113 => Some(("library navigation", self.s.page == Page::Tracks)),
                127 => Some(("track click", self.s.play.id() == 2)),
                146 => Some((
                    "context menu",
                    matches!(self.menu, Some((Menu::Track(2), _))),
                )),
                169 => Some(("escape", self.menu.is_none())),
                190 => Some((
                    "search",
                    self.s.page == Page::Search && self.s.query == "Огни",
                )),
                205 => Some(("return", self.s.page == Page::Tracks)),
                225 => Some(("create dialog", self.dialog == Some(Dialog::Edit(None)))),
                245 => Some((
                    "create playlist",
                    self.s.playlists.last().is_some_and(|l| l.name == "Тест"),
                )),
                266 => Some(("home", self.s.page == Page::Home)),
                285 => Some(("mix settings", self.dialog == Some(Dialog::Mix))),
                307 => Some(("mood", self.draft.mood == 2)),
                324 => Some(("apply mix", self.dialog.is_none() && self.s.mix.mood == 2)),
                341 => Some(("artist link", self.s.page == Page::Artist(2))),
                365 => Some(("multi select", self.filters.selected.len() == 2)),
                386 => Some(("queue", self.panel == 1)),
                404 => Some(("large player", self.full)),
                416 => Some(("close player", !self.full)),
                439 => Some(("mute", self.s.play.muted)),
                466 => Some(("seek", self.s.play.pos > 105. && self.s.play.pos < 111.)),
                484 => Some(("save toggle", !self.s.library.contains(&2))),
                504 => Some(("undo", self.s.library.contains(&2))),
                537 => Some((
                    "local search",
                    self.filters.text == "Rabbit"
                        && self.filters.cache.contains(&3)
                        && !self.filters.cache.contains(&2),
                )),
                573 => Some(("sort", self.filters.sort == 1)),
                595 => Some((
                    "album link",
                    self.s.page == Page::Album(test.expected_album),
                )),
                651 => Some((
                    "drag to playlist",
                    self.s.playlists[0].tracks.contains(&test.dragged_id),
                )),
                745 => Some((
                    "queue reorder",
                    self.s.play.queue.ids.get(3..5) == Some(&[4, 3]),
                )),
                768 => Some(("queue filter", self.queue_filter == 1)),
                787 => {
                    let closed = self.panel == 0 && !self.s.settings.auto_panel;
                    let q = self.s.play.queue.clone();
                    self.start(q.ids, q.index, q.source);
                    Some(("panel stays closed on replay", closed && self.panel == 0))
                }
                802 => Some(("open now playing", self.panel == 6)),
                885 => Some(("lyrics preview", self.panel == 2)),
                935 => Some(("switch to devices", self.panel == 7)),
                958 => Some(("expand library", !self.s.settings.collapsed)),
                1030 => Some((
                    "library filter",
                    self.lib_filter == 1 && self.s.page == Page::Lists,
                )),
                1047 => Some(("collapse library", self.s.settings.collapsed)),
                1070 => Some(("lyrics stage", self.full && self.stage == 2)),
                1090 => Some(("immersive stage", self.full && self.stage == 1)),
                1120 => Some((
                    "library context",
                    matches!(self.menu, Some((Menu::Collection(Page::List(0)), _))),
                )),
                1150 => Some(("pin playlist", self.s.settings.pins.contains(&0))),
                615 => Some(("back button", self.s.page == Page::Tracks)),
                _ => None,
            };
            if let Some((name, ok)) = check {
                if !ok {
                    test.checks.push(format!("Size {:?}, page {:?}, track {}, menu {:?}, dialog {:?}, pointer {:?}, focused {:?}",c.content_rect().size(),self.s.page,self.s.play.id(),self.menu,self.dialog,c.pointer_hover_pos(),c.memory(|m|m.focused())))
                }
                let suffix = if name == "discovery route" {
                    format!(" · {:?} · {}", self.s.page, self.page_name(self.s.page))
                } else {
                    String::new()
                };
                test.checks.push(format!(
                    "{}  {name}{suffix}",
                    if ok { "PASS" } else { "FAIL" }
                ));
            }
            test.frames += 1;
            if f == 1560 {
                let _ = std::fs::create_dir_all("review");
                let _ = std::fs::write("review/interactions.txt", test.checks.join("\n"));
                test.frames = 0;
                test.stage += 1;
                self.s = Saved::default();
                self.s.settings.collapsed = true;
                self.queue_filter = 0;
                self.lib_filter = 0;
                self.stage = 0;
                self.full = false;
                self.filters = Filters {
                    dirty: true,
                    ..Default::default()
                };
                self.toast = None;
                self.menu = None;
                self.panel = 0;
                self.dialog = None;
            }
        } else if k > NAMES.len() {
            if test.frames == 0 {
                self.s.page = Page::Tracks;
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1440., 900.)));
                self.dialog = None;
            }
            if test.frames > 40 {
                let now = Instant::now();
                if let Some(last) = test.start {
                    test.samples
                        .push(now.duration_since(last).as_secs_f64() * 1000.);
                }
                test.start = Some(now);
            }
            if test.frames == 342 {
                let mut s = test.samples.clone();
                s.sort_by(f64::total_cmp);
                let ms = s.iter().sum::<f64>() / s.len() as f64;
                let text = format!(
                    "{} frames, mean {:.2} ms, {:.1} FPS, p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms. Size {:?}, scale {}, texture cache {} bytes",
                    s.len(),
                    ms,
                    1000. / ms,
                    s[s.len() / 2],
                    s[s.len() * 95 / 100],
                    s[s.len() * 99 / 100],
                    c.content_rect().size(),
                    c.pixels_per_point(),
                    self.images.size()
                );
                let _ = std::fs::write(
                    "review/metrics.txt",
                    format!("{text}. Last rendered row {}", test.max_row + 1),
                );
                for h in test.writer.drain(..) {
                    let _ = h.join();
                }
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            test.frames += 1;
        } else {
            if test.frames == 0 {
                let _ = std::fs::create_dir_all("review");
                self.s.page = Page::Home;
                self.stage = 0;
                self.full_tab = 2;
                self.last_activity = self.now;
                self.manual = false;
                self.lyric = usize::MAX;
                self.s.query.clear();
                self.dialog = None;
                self.menu = None;
                self.panel = 5;
                self.s.settings.collapsed = k != 1;
                self.full = false;
                match k {
                    85 => {
                        self.panel = 0;
                        self.s.page = Page::Settings;
                        self.setting = 18;
                    }
                    86 => {
                        self.panel = 2;
                    }
                    87 => {
                        self.panel = 0;
                        self.account_dialog = true;
                    }
                    83 | 84 => {
                        self.panel = 0;
                        self.s.settings = AppSettings::default();
                        self.s.page = Page::Artist(0);
                        let mut blocks = vec![];
                        if k == 83 {
                            self.browse
                                .artist_bio
                                .insert(0, "Синглы, совместные записи и релизы артиста.".into());
                            self.browse.artist_local.insert(0, vec![1, 2, 3]);
                            blocks.push(RealHomeBlock {
                                track_ids: (1..=12).collect(),
                                ..Default::default()
                            });
                            blocks.push(RealHomeBlock {
                                title: "Релизы".into(),
                                album_indices: (1..7).collect(),
                                ..Default::default()
                            });
                        } else {
                            self.browse.artist_local.insert(0, vec![]);
                            self.browse.artist_bio.remove(&0);
                            let links = (1..7)
                                .map(|i| {
                                    (
                                        self.cat.cover(i),
                                        crate::vk::CatalogLink {
                                            title: self.cat.tracks[i].title.clone(),
                                            subtitle: "Клип · 3:28".into(),
                                            destination: "video:preview".into(),
                                            ..Default::default()
                                        },
                                    )
                                })
                                .collect();
                            blocks.push(RealHomeBlock {
                                title: "Музыкальные видео".into(),
                                links,
                                ..Default::default()
                            });
                        }
                        self.browse.artists.insert(0, blocks);
                    }
                    81 | 82 => {
                        self.panel = 0;
                        self.s.settings = AppSettings::default();
                        self.home_loaded = true;
                        self.s.history = (1..13).collect();
                        if k == 82 {
                            self.dialog = Some(Dialog::Mix);
                            let groups=[("Настроение","Радостно Грустно Активно Спокойно Любовь Ночь"),("Узнаваемость","Знакомое Незнакомое Новинки"),("Язык","Русский Иностранный Инструментал"),("Жанры и занятия","Рок Поп Электроника Джаз Фанк Панк")].into_iter().map(|(title,labels)|{
let options=labels.split_whitespace().map(|label|serde_json::json!({"id":label,"title":label,"selected":label=="Спокойно"})).collect::<Vec<_>>();
serde_json::json!({"id":title,"title":title,"options":options})
}).collect::<Vec<_>>();
                            self.browse.mix.receive(
                                Ok(serde_json::json!({"settings":{"mix_categories":groups}})),
                                None,
                            );
                        }
                    }
                    75..=79 => {
                        self.panel = 0;
                        self.s.settings = AppSettings::default();
                        self.s.page = if k == 78 {
                            Page::ArtistTracks(0)
                        } else {
                            Page::Artist(0)
                        };
                    }
                    68..=74 => {
                        self.panel = 0;
                        self.s.settings = AppSettings::default();
                        self.s.page = Page::Settings;
                        match k {
                            68 => self.setting = 4,
                            69 => {
                                self.s.page = Page::List(0);
                                self.s.settings.transparency = 0.11;
                                self.s.settings.design.menu_blur = 7.;
                                self.popup(Menu::Collection(Page::List(0)), pos2(360., 350.));
                            }
                            70..=72 => {
                                self.s.page = Page::Home;
                                self.full = true;
                                self.stage = 2;
                                self.s.play.playing = false;
                                self.s.play.pos = 2.;
                                self.s.lyrics.insert(self.s.play.id(),match k{70=>"[00:00.00]Мы <00:01.00>под <00:03.00>звёздами<00:05.00>\n[00:06.00]Смотрим на небо",71=>"[00:00.00]Город погасил огни\n[00:05.00]В окнах плещется вода",_=>"Свет далёких городов отражается в окнах последнего ночного трамвая\nЗа рекой гаснут огни"}.into());
                                self.sing.source = None;
                            }
                            73 => {
                                self.setting = 8;
                                self.s.settings.design.zoom = 7;
                            }
                            _ => {
                                self.setting = 3;
                                self.s.settings.theme = 8;
                            }
                        }
                    }
                    39..=67 => {
                        self.panel = 0;
                        self.s.settings = AppSettings::default();
                        self.prefs.query.clear();
                        self.home_edit = false;
                        match k {
                            39 | 40 | 41 | 55 | 56 | 57 | 63 | 66 | 67 => {
                                self.s.page = Page::Settings;
                                self.setting = match k {
                                    39 => 3,
                                    40 | 55 => 8,
                                    41 => 9,
                                    57 => 0,
                                    63 => 6,
                                    66 => 7,
                                    _ => 1,
                                };
                                if k == 56 {
                                    self.prefs.query = "фон".into();
                                }
                                if k == 67 {
                                    self.s.settings.design.zoom = 7;
                                }
                            }
                            42..=44 => {
                                self.s.settings.design.nav = k - 41;
                                self.s.settings.collapsed = false;
                                self.s.settings.theme = 3;
                            }
                            45 | 46 | 64 | 65 => {
                                let start = match k {
                                    45 => 3,
                                    46 => 7,
                                    64 => 5,
                                    _ => 9,
                                };
                                self.s.settings.design.home.rotate_left(start);
                            }
                            47 => self.s.page = Page::Genre(4),
                            48 => self.s.page = Page::Pair(0),
                            49 => self.s.page = Page::Station(2),
                            50 => self.popup(Menu::Nav, pos2(10., 48.)),
                            51 => self.popup(Menu::Track(0), pos2(238., 80.)),
                            52..=54 => {
                                self.full = true;
                                self.stage = 2;
                                self.s.play.playing = false;
                                self.lyric_time();
                                let line = &self.sing.engine.lines[5];
                                self.s.play.pos = line.start
                                    + (line.end - line.start) * (0.33 + 0.02 * (k - 52) as f32);
                            }
                            58 => self.home_edit = true,
                            59..=62 => self.popup(
                                Menu::Track(0),
                                [
                                    pos2(1., 500.),
                                    pos2(1279., 368.),
                                    pos2(635., 1.),
                                    pos2(635., 719.),
                                ][k - 59],
                            ),
                            _ => {}
                        }
                    }
                    1 => self.s.page = Page::Music,
                    2 => self.s.page = Page::Tracks,
                    3 => self.full = true,
                    4 => self.dialog = Some(Dialog::Mix),
                    5 => self.panel = 1,
                    6 => {
                        self.s.page = Page::Search;
                        self.s.query = "MilkyWay".into()
                    }
                    7 => self.s.page = Page::Artist(0),
                    8 => self.s.page = Page::Album(0),
                    9 => self.s.page = Page::Lists,
                    10 => self.s.page = Page::Explore,
                    11 => self.s.page = Page::Books,
                    12 => self.s.page = Page::Kids,
                    13 => self.s.page = Page::History,
                    14 => self.s.page = Page::Downloads,
                    15 => {
                        self.s.page = Page::Settings;
                        self.setting = 1
                    }
                    16 => self.s.page = Page::List(0),
                    17 => self.set_mini(c, 1),
                    18 => self.set_mini(c, 2),
                    19..=23 => {
                        if k == 19 {
                            self.set_mini(c, 0);
                        }
                        let (w, h) = [
                            (900., 600.),
                            (1280., 720.),
                            (1366., 768.),
                            (1920., 1080.),
                            (2560., 1440.),
                        ][k - 19];
                        c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
                    }
                    28 => {
                        self.s.page = Page::Tracks;
                        self.popup(Menu::Track(0), pos2(460., 130.))
                    }
                    33 => {
                        self.s.page = Page::Tracks;
                    }
                    34 => {
                        self.full = true;
                        self.stage = 1;
                    }
                    35 => {
                        self.s.page = Page::Tracks;
                    }
                    36 => {
                        self.s.page = Page::Tracks;
                    }
                    37 => {
                        self.full = true;
                        self.full_tab = 1;
                    }
                    38 => {
                        self.dialog = Some(Dialog::Mix);
                        self.draft.mood = 1;
                        self.draft.familiarity = 3;
                        self.draft.language = 2;
                    }
                    29 | 30 => {
                        self.full = true;
                        self.s.play.queue.index = if k == 29 { 5 } else { 6 };
                        self.full_tab = if k == 29 { 1 } else { 2 }
                    }
                    31 => {
                        self.full = true;
                        self.stage = 2;
                    }
                    32 => {
                        self.stage = 0;
                    }
                    24..=27 => {
                        self.s.page = [Page::Tracks, Page::Music, Page::Home, Page::Tracks][k - 24];
                        c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1280., 720.)));
                    }
                    _ => {}
                }
            }
            if (test.frames == 6 || test.frames == 1) && k >= 24 {
                let size = match k {
                    28..=32 => vec2(1280., 720.),
                    33 => vec2(1920., 1080.),
                    36 | 37 | 55 | 73 | 79 => vec2(900., 600.),
                    34..=38 | 39..=54 | 56..=58 | 63..=67 => vec2(1440., 900.),
                    _ => vec2(1280., 720.),
                };
                c.send_viewport_cmd(ViewportCommand::InnerSize(size));
            }
            test.frames += 1;
            if test.frames
                >= if k >= 39 {
                    124
                } else if matches!(k, 29 | 30) {
                    280
                } else if k == 0 || k == 3 || k >= 19 {
                    145
                } else {
                    82
                }
                && !test.waiting
            {
                test.waiting = true;
                c.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if test.waiting
                && let Some(im) = c.input(|i| {
                    i.events.iter().find_map(|e| {
                        if let Event::Screenshot { image, .. } = e {
                            Some(image.clone())
                        } else {
                            None
                        }
                    })
                })
            {
                test.writer.push(std::thread::spawn(move || {
                    let rgb: Vec<_> = im
                        .pixels
                        .iter()
                        .flat_map(|p| [p.r(), p.g(), p.b()])
                        .collect();
                    let _ = image::save_buffer(
                        format!("review/{}.png", NAMES[k]),
                        &rgb,
                        im.width() as _,
                        im.height() as _,
                        image::ColorType::Rgb8,
                    );
                }));
                test.stage += 1;
                test.frames = 0;
                test.waiting = false;
            }
        }
        self.review = Some(test);
    }
}
impl Review {
    pub(super) fn from_args() -> Self {
        Self {
            stage: if std::env::args().any(|a| a == "--quick") {
                NAMES.len()
            } else {
                0
            },
            ..Default::default()
        }
    }
    pub(super) fn artist_preview(&self) -> bool {
        matches!(self.stage, 83 | 84)
    }
    pub(super) fn catalog_preview(&self) -> bool {
        matches!(self.stage, 81 | 82)
    }
    pub(super) fn source_preview(&self) -> bool {
        self.stage == 86
    }
    pub(super) fn login_preview(&self) -> bool {
        self.stage == 80
    }
    pub(super) fn zoom(&self, c: &Context) -> Option<f32> {
        if self.stage == 32 {
            Some(1.25 / c.native_pixels_per_point().unwrap_or(1.))
        } else if (24..=27).contains(&self.stage) {
            Some([1., 1.5, 1.75, 2.][self.stage - 24] / c.native_pixels_per_point().unwrap_or(1.))
        } else {
            None
        }
    }
    pub(super) fn scroll(&self) -> Option<f32> {
        if self.stage == 79 {
            return Some(0.);
        }
        if (75..=77).contains(&self.stage) {
            return Some([650., 1240., 1760.][self.stage - 75]);
        }
        if self.stage == 36
            || self.stage == NAMES.len() && (self.frames < 125 || self.frames >= 1515)
        {
            return Some(0.);
        }
        if self.stage == 35 {
            return Some(890.);
        }
        if self.stage == NAMES.len() + 1 && self.frames >= 41 {
            Some(((self.frames - 41) as f32 * 959.).min(287350.))
        } else {
            None
        }
    }
    pub(super) fn observe_row(&mut self, i: usize) {
        if self.stage == NAMES.len() + 1 {
            self.max_row = self.max_row.max(i)
        }
    }
    pub(super) fn events(&self, r: &mut RawInput) {
        // Keep the scripted input independent of incidental OS pointer movement.
        r.events.retain(|e| {
            !matches!(
                e,
                Event::PointerMoved(_)
                    | Event::PointerButton { .. }
                    | Event::PointerGone
                    | Event::MouseWheel { .. }
            )
        });
        if matches!(self.stage, 50 | 51) && self.frames == 34 {
            r.events.push(Event::Key {
                key: Key::ArrowRight,
                physical_key: Some(Key::ArrowRight),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        if self.stage != NAMES.len() {
            return;
        }
        let f = self.frames;
        for (at, x, y) in [
            (70, 720., 842.),
            (93, 775., 842.),
            (107, 44., 180.),
            (120, 300., 640.),
            (136, 300., 640.),
            (256, 454., 28.),
            (277, 139., 343.),
            (298, 720., 340.),
            (316, 892., 638.),
            (328, 44., 180.),
            (335, 300., 661.),
            (345, 44., 180.),
            (351, 300., 661.),
            (358, 300., 717.),
            (376, 1166., 860.),
            (394, 52., 854.),
            (447, 1166., 860.),
            (458, 720., 879.),
            (475, self.like_x, 860.),
            (494, 861., 758.),
            (548, 1352., 387.),
            (563, 1100., 466.),
            (586, 750., 540.),
            (606, 64., 28.),
            (660, 1166., 860.),
            (752, 1197., 167.),
            (775, 1402., 86.),
            (793, 1098., 860.),
            (874, 1220., 567.),
            (921, 1200., 860.),
            (943, 44., 84.),
            (1017, 76., 126.),
            (1035, 44., 84.),
            (1052, 44., 860.),
            (1060, 1238., 36.),
            (1080, 1286., 36.),
            (1110, self.playlist_center.x, self.playlist_center.y),
            (1265, self.nav_centers[1].x, self.nav_centers[1].y),
            (1287, self.nav_centers[0].x, self.nav_centers[0].y),
            (1500, 682., 209.),
            (1538, 1371., 387.),
        ] {
            if (at..=at + 2).contains(&f) {
                if at == 351 || at == 358 {
                    r.modifiers = Modifiers::CTRL;
                }
                let pos = pos2(x, y);
                r.events.push(Event::PointerMoved(pos));
                if f > at {
                    r.events.push(Event::PointerButton {
                        pos,
                        button: if at == 136 || at == 1110 {
                            PointerButton::Secondary
                        } else {
                            PointerButton::Primary
                        },
                        pressed: f == at + 1,
                        modifiers: r.modifiers,
                    });
                }
            }
        }
        for (at, from, to) in [
            (625, pos2(300., 536.), self.playlist_center),
            (720, pos2(1113., 290.), pos2(1113., 350.)),
        ] {
            if (at..=at + 10).contains(&f) {
                let pos = from.lerp(to, ((f - at).saturating_sub(1) as f32 / 8.).min(1.));
                r.events.push(Event::PointerMoved(pos));
                if f == at + 1 || f == at + 10 {
                    r.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: f == at + 1,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
        }
        for (at, key, ctrl) in [
            (81, Key::Space, false),
            (154, Key::Escape, false),
            (175, Key::K, true),
            (197, Key::Escape, false),
            (213, Key::N, true),
            (238, Key::Enter, false),
            (411, Key::Escape, false),
            (431, Key::M, true),
            (518, Key::F, true),
            (1098, Key::Escape, false),
            (1125, Key::ArrowDown, false),
            (1128, Key::ArrowDown, false),
            (1131, Key::ArrowDown, false),
            (1140, Key::Enter, false),
            (1170, Key::ArrowRight, false),
            (1185, Key::Escape, false),
            (1201, Key::Escape, false),
            (1221, Key::Equals, true),
            (1241, Key::Num0, true),
        ] {
            if at == f || at + 1 == f {
                let modifiers = if ctrl {
                    Modifiers::CTRL
                } else {
                    Modifiers::NONE
                };
                r.modifiers = modifiers;
                r.events.push(Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: f == at,
                    repeat: false,
                    modifiers,
                })
            }
        }
        if f == 184 {
            r.events.push(Event::Text("Огни".into()))
        }
        if f == 527 {
            r.events.push(Event::Text("Rabbit".into()))
        }
        if f == 232 {
            r.events.push(Event::Text("Тест".into()))
        }
    }
}

const NAMES: &[&str] = &[
    "home",
    "music",
    "tracks",
    "player",
    "mix",
    "queue",
    "search",
    "artist",
    "album",
    "playlists",
    "explore",
    "books",
    "kids",
    "history",
    "downloads",
    "settings",
    "playlist",
    "mini",
    "square",
    "900",
    "1280",
    "1366",
    "1920",
    "2560",
    "dpi100",
    "dpi150",
    "dpi175",
    "dpi200",
    "menu",
    "red",
    "lovefool",
    "lyrics",
    "dpi125",
    "wide",
    "immersive",
    "stick",
    "small",
    "compact",
    "night",
    "themes",
    "lyrics-settings",
    "menu-settings",
    "categories",
    "combined",
    "icons",
    "algorithms",
    "social",
    "genre",
    "pair",
    "station",
    "navigation",
    "add-to",
    "letter-1",
    "letter-2",
    "letter-3",
    "small-settings",
    "find-setting",
    "profile",
    "home-editor",
    "menu-left",
    "menu-right",
    "menu-top",
    "menu-bottom",
    "player-settings",
    "genres",
    "all-sections",
    "full-settings",
    "zoom150",
    "nav-picker",
    "playlist-menu",
    "enhanced",
    "line-timing",
    "wrap",
    "zoom-small",
    "custom",
    "artist-releases",
    "artist-about",
    "artist-video",
    "artist-tracks",
    "artist-small",
    "login",
    "catalog-home",
    "catalog-options",
    "artist-online",
    "clips-online",
    "about-wavely",
    "lyric-sources",
    "accounts",
];
