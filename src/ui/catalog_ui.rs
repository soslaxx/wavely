use super::*;
use crate::vk::{VkSectionRef, val_bool, val_str};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Browse {
    title_requests: BTreeSet<(i64, i64)>,
    title_queue: std::collections::VecDeque<(i64, i64, String)>,
    title_reply: Option<std::sync::mpsc::Receiver<(i64, i64, String)>>,
    title_after: f64,
    pub all_playlists: bool,
    pub personal: Option<Vec<i64>>,
    pub videos: Vec<(usize, crate::vk::CatalogLink)>,
    pub tabs: Vec<Page>,
    pub artist_local: HashMap<usize, Vec<usize>>,
    pub artist_bio: HashMap<usize, String>,
    pub artist_errors: HashMap<usize, String>,
    pub artists: HashMap<usize, Vec<RealHomeBlock>>,
    pub sections: Vec<VkSectionRef>,
    pub default_id: String,
    pub loaded: HashMap<String, (Vec<RealHomeBlock>, Option<String>)>,
    pub pending: BTreeSet<String>,
    pub errors: HashMap<String, String>,
    pub selected: String,
    pub detail: Option<(String, String)>,
    pub mix: Mix,
    pub previous: Vec<usize>,
    pub changed: Option<f64>,
}
type Choices = BTreeMap<String, BTreeSet<String>>;
#[derive(Default)]
pub(super) struct Mix {
    groups: Vec<(String, String, Vec<(String, String)>)>,
    pub restart: bool,
    pub draft: Choices,
    pub saved: Choices,
    error: Option<String>,
    waiting: bool,
}
impl Mix {
    pub fn receive(&mut self, result: Result<serde_json::Value, String>, stored: Option<&Choices>) {
        self.waiting = false;
        let data = match result {
            Err(e) => {
                self.error = Some(e);
                return;
            }
            Ok(v) => v,
        };
        self.groups.clear();
        let mut defaults = Choices::new();
        let settings = data.get("settings").unwrap_or(&data);
        for g in settings
            .get("mix_categories")
            .unwrap_or(&settings["categories"])
            .as_array()
            .into_iter()
            .flatten()
        {
            let key = val_str(g, "id");
            let mut options = vec![];
            for item in g["options"].as_array().into_iter().flatten() {
                let id = val_str(item, "id");
                let title = val_str(item, "title");
                if id.is_empty() || title.is_empty() {
                    continue;
                }
                if val_bool(item, "selected") {
                    defaults.entry(key.clone()).or_default().insert(id.clone());
                }
                options.push((id, title));
            }
            if !key.is_empty() && !options.is_empty() {
                let title = val_str(g, "title");
                self.groups.push((
                    key,
                    if title.is_empty() {
                        "Жанры и занятия".into()
                    } else {
                        title
                    },
                    options,
                ))
            }
        }
        // Keep VK choices untouched and complement partial lists with local preferences.
        {
            let existing = self
                .groups
                .iter()
                .flat_map(|(_, _, options)| options.iter().map(|(_, label)| label.to_lowercase()))
                .collect::<BTreeSet<_>>();
            let items = [
                (1, "Рок"),
                (2, "Поп"),
                (3, "Рэп и хип-хоп"),
                (4, "Лёгкая музыка"),
                (5, "Хаус и танцевальная"),
                (6, "Инструментальная"),
                (7, "Метал"),
                (8, "Дабстеп"),
                (10, "Драм-н-бейс"),
                (11, "Транс"),
                (12, "Шансон"),
                (13, "Этническая"),
                (14, "Акустика и вокал"),
                (15, "Регги"),
                (16, "Классика"),
                (17, "Инди-поп"),
                (18, "Другое"),
                (19, "Речь"),
                (21, "Альтернатива"),
                (22, "Электропоп и диско"),
                (1001, "Джаз и блюз"),
            ];
            let missing: Vec<_> = items
                .into_iter()
                .filter(|(_, t)| !existing.contains(&t.to_lowercase()))
                .map(|(i, t)| (i.to_string(), t.into()))
                .collect();
            if !missing.is_empty() {
                self.groups.push((
                    "wavely_genres".into(),
                    "Жанры · в первую очередь".into(),
                    missing,
                ));
            }
        }
        self.error = self
            .groups
            .is_empty()
            .then(|| "VK не вернул настройки Микса".into());
        if self.groups.is_empty() {
            return;
        }
        self.saved = stored.cloned().unwrap_or(defaults);
        self.saved.retain(|key, ids| {
            let Some((_, _, options)) = self.groups.iter().find(|(k, _, _)| k == key) else {
                return false;
            };
            ids.retain(|id| options.iter().any(|(i, _)| i == id));
            !ids.is_empty()
        });
        self.draft = self.saved.clone();
    }
    pub fn options(&self, id: &str) -> Option<String> {
        if id != "common" || self.saved.is_empty() {
            return None;
        }
        serde_json::to_string(&self.saved).ok()
    }
    fn request(&mut self, b: &crate::backend::Backend) {
        self.error = None;
        self.waiting = true;
        b.mix_settings();
    }
    pub fn show(&mut self, u: &mut Ui, b: &crate::backend::Backend) {
        if self.waiting {
            loading(u, "Загружаем настройки…", 120.);
            return;
        }
        if let Some(e) = &self.error {
            let r = block(u, 44.);
            fit(u, r, e, 14., false, MUTED);
            let r = block(u, 40.);
            if chip(u, r, "", "Повторить", CARD, WHITE) {
                self.request(b)
            }
            return;
        }
        for (key, title, options) in &self.groups {
            if !title.is_empty() {
                let r = block(u, 33.);
                label(u, r.left(), r.center().y - 3., title, 15., true, WHITE)
            }
            let columns = if options.iter().any(|(_, t)| t.chars().count() > 14) {
                2
            } else {
                3
            };
            for row in options.chunks(columns) {
                let r = block(u, 48.);
                let step = (r.width() + 8.) / columns as f32;
                for (j, (id, text)) in row.iter().enumerate() {
                    let rect = rect(r.left() + j as f32 * step, r.top(), step - 8., 40.);
                    let on = self.draft.get(key).is_some_and(|s| s.contains(id));
                    let a = hit(u, rect);
                    let t = ease(u.ctx().animate_bool_with_time(
                        a.id.with(("option", key, id)),
                        on,
                        u.style().animation_time,
                    ));
                    fill(u, rect, 10., glass((16. + hover(u, &a) * 13.) as u8));
                    fill(u, rect, 10., accent(u).gamma_multiply(t * 0.17));
                    if t > 0. {
                        icon(
                            u,
                            rect.left() + 14.,
                            rect.center().y,
                            14.,
                            "check",
                            accent(u).gamma_multiply(t),
                        )
                    }
                    let c = WHITE.lerp_to_gamma(accent(u), t);
                    let width = u
                        .painter()
                        .layout_no_wrap(text.clone(), font(14., false), c)
                        .size()
                        .x;
                    if width < rect.width() - 42. {
                        mid(
                            u,
                            rect.center().x + 5. * t,
                            rect.center().y,
                            text,
                            14.,
                            false,
                            c,
                        )
                    } else {
                        fit(
                            u,
                            rect.with_min_x(rect.left() + 9. + 16. * t)
                                .with_max_x(rect.right() - 6.),
                            text,
                            14.,
                            false,
                            c,
                        )
                    }
                    if a.clicked() {
                        let group = self.draft.entry(key.clone()).or_default();
                        if !group.remove(id) {
                            group.insert(id.clone());
                        }
                        if group.is_empty() {
                            self.draft.remove(key);
                        }
                    }
                }
            }
            u.add_space(11.);
        }
    }
}
impl App {
    pub(super) fn configure_mix(&mut self) {
        let m = &mut self.browse.mix;
        m.draft = m.saved.clone();
        if m.groups.is_empty() && !m.waiting {
            m.request(&self.backend)
        }
        self.dialog = Some(Dialog::Mix);
    }
    pub(super) fn browse_vk(&mut self, u: &mut Ui, page: Page) {
        let mut tabs = self.browse.sections.clone();
        for (id, title) in [
            ("clips:музыкальный", "Клипы"),
            ("friends", "Музыка друзей"),
            ("dialogs", "Вложения"),
        ] {
            tabs.push(VkSectionRef {
                id: id.into(),
                title: title.into(),
                url: String::new(),
            });
        }
        let needle = match page {
            Page::Books => &["книг", "подкаст", "book", "podcast"][..],
            Page::Kids => &["дет", "kids"][..],
            Page::Friends => &["друз", "friend"][..],
            _ => &[],
        };
        let matching = tabs.iter().find(|t| {
            needle
                .iter()
                .any(|n| format!("{} {}", t.title, t.url).to_lowercase().contains(n))
        });
        let mut id = matching
            .map(|t| t.id.clone())
            .unwrap_or_else(|| self.browse.selected.clone());
        if matching.is_none() {
            let bar = block(u, 52.);
            ScrollArea::horizontal().id_salt("catalog-tabs").show(
                &mut child(u, bar, "tabs"),
                |v| {
                    let mut x = v.next_widget_position().x;
                    let start = x;
                    for (key, title) in std::iter::once(("", "Все подборки")).chain(
                        tabs.iter()
                            .filter(|s| !s.title.is_empty() && s.id != self.browse.default_id)
                            .map(|s| (s.id.as_str(), s.title.as_str())),
                    ) {
                        let w = v
                            .painter()
                            .layout_no_wrap(title.into(), font(15., true), WHITE)
                            .size()
                            .x
                            + 42.;
                        if chip(
                            v,
                            rect(x, bar.top(), w, 36.),
                            "",
                            title,
                            if id == key { CARD } else { CLEAR },
                            if id == key { accent(v) } else { MUTED },
                        ) {
                            id = key.to_string();
                            self.browse.detail = None;
                            self.browse.selected = id.clone()
                        }
                        x += w + 8.;
                    }
                    v.allocate_space(vec2(x - start, 38.));
                },
            );
        }
        if let Some((key, title)) = self.browse.detail.clone() {
            let row = block(u, 48.);
            if btn(
                u,
                row.left() + 16.,
                row.center().y,
                "arrow-left",
                "Назад",
                WHITE,
                19.,
            ) {
                self.browse.detail = None;
                return;
            }
            fit(
                u,
                row.with_min_x(row.left() + 48.),
                &title,
                20.,
                true,
                WHITE,
            );
            id = key;
        }
        if id.is_empty() || id == self.browse.default_id {
            self.catalog_rails(u, self.home_blocks.clone());
            return;
        }
        self.section_rows(u, id)
    }
    pub(super) fn section_rows(&mut self, u: &mut Ui, id: String) {
        let (blocks, next) = self.browse.loaded.get(&id).cloned().unwrap_or_default();
        if !blocks.is_empty() {
            self.catalog_rails(u, blocks);
        }
        if self.browse.pending.contains(&id) {
            loading(u, "Загружаем раздел…", 120.);
            return;
        }
        let error = self.browse.errors.get(&id);
        if let Some(e) = error {
            let r = block(u, 42.);
            fit(u, r, e, 14., false, MUTED)
        }
        let load = if error.is_some() || next.is_some() {
            let r = block(u, 40.);
            chip(
                u,
                r,
                "",
                if error.is_some() {
                    "Повторить"
                } else {
                    "Показать ещё"
                },
                CARD,
                WHITE,
            )
        } else if let Some((rows, _)) = self.browse.loaded.get(&id) {
            if rows.is_empty() {
                empty(u, "В этом разделе пока тихо — как в открытом космосе")
            }
            false
        } else {
            true
        };
        if load {
            self.browse.errors.remove(&id);
            self.browse.pending.insert(id.clone());
            self.backend.section(id, next)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mix_options_are_scoped() {
        let mut m = Mix::default();
        m.receive(Ok(serde_json::json!({"settings":{"categories":[{"id":"genre","options":[{"id":"pop","title":"Поп","selected":true},{"id":"rock","title":"Рок","selected":1}]}]}})),None);
        assert_eq!(m.options("common").unwrap(), r#"{"genre":["pop","rock"]}"#);
        assert!(m.options("other").is_none());
    }
    #[test]
    fn mix_settings_respect_local_reset_and_removed_options() {
        let data = serde_json::json!({"settings":{"mix_categories":[{"id":"lang","options":[{"id":"ru","title":"Русский","selected":true}]}]}});
        let mut m = Mix::default();
        m.receive(Ok(data.clone()), None);
        assert_eq!(m.options("common").as_deref(), Some(r#"{"lang":["ru"]}"#));
        assert_eq!(m.options("artist"), None);
        m.receive(Ok(data.clone()), Some(&Choices::new()));
        assert!(m.saved.is_empty());
        let saved = Choices::from([("lang".into(), BTreeSet::from(["old".into()]))]);
        m.receive(Ok(data), Some(&saved));
        assert!(m.draft.is_empty());
    }
}

impl App {
    pub(super) fn resolve_title(&mut self, p: Page) {
        if !self.real {
            return;
        }
        let (owner, id, key) = match p {
            Page::Album(k) if crate::vk::unknown_title(&self.cat.albums[k].name) => {
                let a = &self.cat.albums[k];
                (
                    a.vk_owner_id.unwrap_or(0),
                    a.vk_id.unwrap_or(0),
                    String::new(),
                )
            }
            Page::List(k) if crate::vk::unknown_title(&self.s.playlists[k].name) => {
                let p = &self.s.playlists[k];
                (
                    p.owner_id.unwrap_or(0),
                    p.server_id.unwrap_or(0),
                    p.access_key.clone(),
                )
            }
            _ => return,
        };
        if owner != 0 && id > 0 && self.browse.title_requests.insert((owner, id)) {
            self.browse.title_queue.push_back((owner, id, key));
        }
    }
    pub(super) fn poll_titles(&mut self) {
        if let Some(rx) = &self.browse.title_reply {
            match rx.try_recv() {
                Ok((owner, id, title)) if !title.is_empty() => {
                    for p in &mut self.s.playlists {
                        if p.server_id == Some(id)
                            && p.owner_id == Some(owner)
                            && crate::vk::unknown_title(&p.name)
                        {
                            p.name = title.clone();
                        }
                    }
                    for a in &mut self.cat.albums {
                        if a.vk_id == Some(id) && a.vk_owner_id == Some(owner) {
                            a.name = title.clone();
                        }
                    }
                    self.catalog_dirty = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                _ => {}
            }
            self.browse.title_reply = None;
        }
        if self.now < self.browse.title_after {
            return;
        }
        if let Some(session) = self.backend.session.clone()
            && let Some((owner, id, key)) = self.browse.title_queue.pop_front()
        {
            self.browse.title_after = self.now + 0.65;
            let (tx, rx) = std::sync::mpsc::channel();
            self.browse.title_reply = Some(rx);
            self.backend.rt.spawn(async move {
                let mut params = vec![
                    ("owner_id", owner.to_string()),
                    ("playlist_id", id.to_string()),
                ];
                if !key.is_empty() {
                    params.push(("access_key", key.clone()));
                }
                let mut name = String::new();
                if let Ok(v) = session
                    .music
                    .client
                    .call("audio.getPlaylistById", &params)
                    .await
                {
                    let p = v.get("playlist").unwrap_or(&v);
                    if crate::vk::val_i64(p, "id") == Some(id)
                        && crate::vk::val_i64(p, "owner_id") == Some(owner)
                    {
                        name = crate::vk::release_title(p);
                    }
                }
                if name.is_empty()
                    && let Ok((p, tracks, n)) = session.music.playlist(owner, id, &key, 0, 2).await
                {
                    name = p.title;
                    if name.is_empty()
                        && n == 1
                        && let Some(track) = tracks.first()
                    {
                        name = track.title.clone();
                    }
                }
                let _ = tx.send((owner, id, name));
            });
        }
    }
}

#[cfg(test)]
mod genre_checks {
    use super::*;
    #[test]
    fn supplements_partial_genres_without_replacing_vk_settings() {
        let mut mix = Mix::default();
        mix.receive(
            Ok(
                serde_json::json!({"categories":[{"id":"genre","title":"Жанры",
            "options":[{"id":"vk-rock","title":"Рок","selected":true}]}]}),
            ),
            None,
        );
        assert!(mix.saved["genre"].contains("vk-rock"));
        let extra = &mix
            .groups
            .iter()
            .find(|(k, _, _)| k == "wavely_genres")
            .unwrap()
            .2;
        assert_eq!(extra.len(), 20);
        assert!(extra.iter().any(|(id, _)| id == "1001"));
        assert!(!extra.iter().any(|(id, _)| id == "1"));
    }
}
