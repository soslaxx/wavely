use crate::playback::PlaybackState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub const COUNT: usize = 4642;
pub const GENRES: [&str; 12] = [
    "Все",
    "Поп",
    "Электронная",
    "Альтернатива",
    "Грусть",
    "Рок",
    "Рэп",
    "Инди",
    "Энергия",
    "Ностальгия",
    "Релакс",
    "Любовь",
];
pub const MOOD: [&str; 6] = [
    "Ночной вайб",
    "Радостно",
    "Грустно",
    "Активно",
    "Спокойно",
    "Любовь",
];
pub const SHELVES: [&str; 11] = [
    "Недавно слушали",
    "Для вас",
    "На повторе",
    "Новинки ваших артистов",
    "Похожие на любимые треки",
    "Рекомендованные плейлисты",
    "Популярные альбомы",
    "Чарт VK Музыки",
    "Открытия недели",
    "Рекомендованные артисты",
    "Сейчас в тренде",
];
pub const KEYS: [&str; 15] = [
    "Space",
    "Ctrl+K",
    "Ctrl+F",
    "Ctrl+Right",
    "Ctrl+Left",
    "Right",
    "Left",
    "Ctrl+Up",
    "Ctrl+Down",
    "Ctrl+M",
    "Ctrl+L",
    "Ctrl+N",
    "Alt+Left",
    "Alt+Right",
    "F11",
];
pub const ACTIONS: [&str; 15] = [
    "Пауза / Продолжить",
    "Глобальный поиск",
    "Поиск на странице",
    "Следующий трек",
    "Предыдущий трек",
    "Вперёд на 5 секунд",
    "Назад на 5 секунд",
    "Громче",
    "Тише",
    "Отключить звук",
    "В медиатеку",
    "Создать плейлист",
    "Назад",
    "Вперёд",
    "Полный экран",
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Page {
    #[default]
    Home,
    Explore,
    Books,
    Kids,
    Music,
    Tracks,
    Lists,
    Albums,
    Artists,
    History,
    Downloads,
    Settings,
    Search,
    Artist(usize),
    ArtistTracks(usize),
    Album(usize),
    List(usize),
    Shelf(usize),
    Station(usize),
    Genre(usize),
    Pair(usize),
    Friends,
    #[serde(other)]
    Unknown,
}
use Page::*;
pub const NAV: [(Page, &str, &str); 11] = [
    (Home, "Главная", "house"),
    (Explore, "Обзор", "compass"),
    (Books, "Книги и шоу", "book-open"),
    (Kids, "Детям", "baby"),
    (Music, "Моя музыка", "library-big"),
    (Tracks, "Мои треки", "music"),
    (Lists, "Плейлисты", "list-music"),
    (Albums, "Альбомы", "disc-3"),
    (Artists, "Артисты", "mic-vocal"),
    (History, "Недавно слушали", "history"),
    (Downloads, "Скачанное", "download"),
];
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrackSource {
    #[serde(default)]
    pub recording: String,
    /// Stable VK audio key `owner_id_id` used for re-resolving stream URLs.
    pub key: String,
    pub owner_id: i64,
    pub audio_id: i64,
    pub access_key: String,
    pub url: Option<String>,
    pub has_lyrics: bool,
    pub cover_url: Option<String>,
    pub album_id: Option<i64>,
    pub album_owner_id: Option<i64>,
    pub artist_id: Option<String>,
    pub artist_key: String,
    pub album_key: String,
    pub date: Option<i64>,
}

impl TrackSource {
    /// `audio.getLyrics` expects `owner_id_id_access_key` as `audio_id`.
    pub fn lyrics_key(&self) -> String {
        if self.access_key.is_empty() {
            self.key.clone()
        } else {
            format!("{}_{}", self.key, self.access_key)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub title: String,
    pub artist: usize,
    pub album: usize,
    pub length: u32,
    pub genre: usize,
    pub search: String,
    #[serde(default)]
    pub source: Option<TrackSource>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Artist {
    pub name: String,
    pub photo: usize,
}
impl Album {
    pub fn year(&self, index: usize) -> usize {
        if (32..80).contains(&index) {
            2002 + index / 4
        } else {
            2026 - index % 6
        }
    }
    // Local demo credits: one guest on the opening track of each music release.
    pub fn guest(&self, index: usize) -> Option<usize> {
        (index < 80).then_some((self.artist + 1 + index / 16 * 3) % 16)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Album {
    pub name: String,
    pub artist: usize,
    pub cover: usize,
    #[serde(default)]
    pub vk_id: Option<i64>,
    #[serde(default)]
    pub vk_owner_id: Option<i64>,
    #[serde(default)]
    pub year: Option<u32>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub desc: String,
    pub cover: usize,
    pub tracks: Vec<usize>,
    pub owned: bool,
    /// Server-side identifiers for real VK playlists.
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub owner_id: Option<i64>,
    #[serde(default)]
    pub access_key: String,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub loaded: bool,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Catalog {
    #[serde(skip)]
    pub recording_revision: u64,
    pub tracks: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    /// Runtime indexes for real VK catalog entries (empty for the demo catalog).
    pub by_key: std::collections::HashMap<String, usize>,
    pub artist_by_key: std::collections::HashMap<String, usize>,
    pub album_by_key: std::collections::HashMap<String, usize>,
    pub remote_art: std::collections::HashMap<String, usize>,
    pub next_art: usize,
    pub real: bool,
    /// Real VK artist id per catalog artist index (for artist pages).
    pub artist_vk: std::collections::HashMap<usize, String>,
    /// Real VK album descriptor per catalog album index (for album pages).
    pub album_vk: std::collections::HashMap<usize, crate::vk::VkAlbum>,
}
const TITLES: [&str; 32] = [
    "MilkyWay",
    "Огни проспекта",
    "крестики-нолики",
    "Run Rabbit",
    "moron",
    "One More",
    "Lovefool",
    "тебе нравится",
    "Моя весна",
    "Без тебя",
    "Lost in Space",
    "Северный ветер",
    "Самолёты",
    "Февраль",
    "ты и я",
    "White Horse",
    "Линия света",
    "Молчание",
    "После дождя",
    "Белые розы",
    "Another Planet",
    "Город спит",
    "Дежавю",
    "На рассвете",
    "Дорога к морю",
    "Последний день лета",
    "Дневник",
    "Стёкла",
    "Станция",
    "Тепло",
    "Автопилот",
    "Октябрь",
];
const SERIES: [&str; 12] = [
    "Мир океана",
    "Сказки на ночь",
    "Лабиринт снов",
    "Большое путешествие",
    "Голос города",
    "Внутри музыки",
    "Запись пошла",
    "Вне студии",
    "Лисёнок",
    "Звёздный кот",
    "Сонный замок",
    "Динозаврик",
];
pub const EXTRA: usize = COUNT + 144;
impl Catalog {
    // Rank the local demo catalog once per explicit request. Instrumental variants
    // and language are inferred from the generated titles, familiarity from history.
    pub fn recommend(&self, state: &Saved) -> Vec<usize> {
        let prefs = state.mix;
        let mut ids: Vec<_> = (0..COUNT).filter(|id| !state.hidden.contains(id)).collect();
        ids.sort_by_cached_key(|&id| {
            let track = &self.tracks[id];
            let lang = if track.title.contains("Instrumental") || track.title.contains("Piano") {
                3
            } else if track
                .title
                .chars()
                .any(|c| ('А'..='я').contains(&c) || c == 'ё')
            {
                1
            } else {
                2
            };
            let known = state.history.contains(&id);
            let familiar = match prefs.familiarity {
                1 => known,
                2 => !known,
                3 => id < 120,
                _ => true,
            };
            let mood = match prefs.mood {
                1 => id == 1 || track.title.contains("ноч") || track.genre == 9,
                2 => matches!(track.genre, 1 | 8),
                3 => track.genre == 4,
                4 => matches!(track.genre, 2 | 8),
                5 => matches!(track.genre, 4 | 7),
                6 => matches!(track.genre, 1 | 7),
                _ => true,
            };
            (
                prefs.language != 0 && prefs.language != lang,
                !familiar,
                !mood,
                id >= 32,
                (id * 127 + prefs.offset()) % COUNT,
            )
        });
        ids.truncate(80);
        ids
    }
    pub fn new() -> Self {
        let artists: Vec<_> = [
            "алёна швец.",
            "Би-2, Ева Би-2",
            "zhanulka, КАКАЯ РАЗНИЦА",
            "Mollie Elizabeth",
            "m1v, luvwillow",
            "Skarlix",
            "The Cardigans",
            "МЫ",
            "Дора",
            "Сироткин",
            "Луна",
            "Кино",
            "Комната культуры",
            "Моя Мишель",
            "polnalyubvi",
            "Буерак",
            "Студия «Звук»",
            "Тихий час",
            "Радио Дети",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, name)| Artist {
            name: name.into(),
            photo: if i < 15 { 64 + i } else { 28 + i % 4 },
        })
        .collect();
        let albums: Vec<_> = (0..92)
            .map(|i| Album {
                name: if i >= 80 {
                    SERIES[i - 80].into()
                } else if i < 32 {
                    TITLES[i].into()
                } else {
                    format!("{} • {}", TITLES[(i * 7) % 32], 2010 + i / 4 - 8)
                },
                artist: if i >= 80 { 16 + (i - 80) / 4 } else { i % 16 },
                cover: if i >= 80 {
                    [18, 25, 26, 31, 28, 29, 30, 22, 24, 25, 26, 27][i - 80]
                } else {
                    (i + i / 64 * 7) % 64
                },
                vk_id: None,
                vk_owner_id: None,
                year: None,
            })
            .collect();
        let tracks = (0..EXTRA)
            .map(|i| {
                let a = if i < COUNT {
                    i % 80
                } else {
                    80 + (i - COUNT) / 12
                };
                let al = &albums[a];
                let title = if i >= COUNT {
                    format!(
                        "{} • {} {}",
                        al.name,
                        ["Глава", "Выпуск", "Часть"][(a - 80) / 4],
                        (i - COUNT) % 12 + 1
                    )
                } else if i < 32 {
                    TITLES[i].into()
                } else {
                    let t = TITLES[(i * 13 + i / 80) % 32];
                    let s = [
                        "Live",
                        "Remix",
                        "Акустика",
                        "Radio Edit",
                        "Demo",
                        "Piano",
                        "Slow",
                        "Instrumental",
                        "Club Mix",
                        "Deluxe",
                    ][(i / 32) % 10];
                    format!("{t} ({s} {})", 2010 + i / 320)
                };
                Track {
                    search: format!(
                        "{} {} {} {}",
                        title,
                        artists[al.artist].name,
                        al.name,
                        GENRES[1 + (i * 5 + i / 13) % 11]
                    )
                    .to_lowercase(),
                    title,
                    artist: al.artist,
                    album: a,
                    genre: 1 + (i * 5 + i / 13) % 11,
                    length: if i == 0 {
                        255
                    } else if (80..88).contains(&a) {
                        800 + (i * 43 % 1600) as u32
                    } else {
                        142 + (i * 37 % 160) as u32
                    },
                    source: None,
                }
            })
            .collect();
        Self {
            tracks,
            artists,
            albums,
            recording_revision: 0,
            by_key: Default::default(),
            artist_by_key: Default::default(),
            album_by_key: Default::default(),
            remote_art: Default::default(),
            next_art: 1_000_000,
            real: false,
            artist_vk: Default::default(),
            album_vk: Default::default(),
        }
    }

    /// Creates an empty runtime catalog that is filled from real VK data.
    /// Track 0 is a neutral placeholder that keeps UI invariants before data arrives.
    pub fn empty() -> Self {
        Self {
            tracks: vec![Track {
                title: "Выберите трек".into(),
                artist: 0,
                album: 0,
                length: 0,
                genre: 0,
                search: String::new(),
                source: None,
            }],
            artists: vec![Artist {
                name: "Wavely".into(),
                photo: crate::images::NO_ART,
            }],
            albums: vec![Album {
                name: "Wavely".into(),
                artist: 0,
                cover: crate::images::NO_ART,
                vk_id: None,
                vk_owner_id: None,
                year: None,
            }],
            recording_revision: 0,
            by_key: Default::default(),
            artist_by_key: Default::default(),
            album_by_key: Default::default(),
            remote_art: Default::default(),
            next_art: 1_000_000,
            real: true,
            artist_vk: Default::default(),
            album_vk: Default::default(),
        }
    }

    /// Inserts or refreshes a real VK artist card and returns its catalog index.
    pub fn add_vk_artist(
        &mut self,
        ar: &crate::vk::VkArtist,
        images: &mut crate::images::Images,
    ) -> usize {
        let key = format!("id:{}", ar.id);
        let photo = self.art_for(images, ar.photo_url.as_deref());
        if let Some(&i) = self.artist_by_key.get(&key) {
            let a = &mut self.artists[i];
            if !ar.name.is_empty() {
                a.name = ar.name.clone();
            }
            if photo != crate::images::NO_ART {
                a.photo = photo;
            }
            self.artist_vk.insert(i, ar.id.clone());
            return i;
        }
        let i = self.artists.len();
        self.artists.push(Artist {
            name: ar.name.clone(),
            photo,
        });
        self.artist_by_key.insert(key, i);
        self.artist_vk.insert(i, ar.id.clone());
        i
    }

    /// Inserts or refreshes a real VK album and returns its catalog index.
    pub fn add_vk_album(
        &mut self,
        al: &crate::vk::VkAlbum,
        images: &mut crate::images::Images,
    ) -> usize {
        let key = format!("al:{}_{}", al.owner_id, al.id);
        let cover = self.art_for(images, al.cover_url.as_deref());
        if let Some(&i) = self.album_by_key.get(&key) {
            if cover != crate::images::NO_ART {
                self.albums[i].cover = cover;
            }
            if !crate::vk::unknown_title(&al.title) {
                self.albums[i].name = al.title.clone();
            }
            self.album_vk.insert(i, al.clone());
            return i;
        }
        let artist_name = al
            .artists
            .split(',')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Неизвестный исполнитель");
        let artist_key = format!("name:{}", artist_name.to_lowercase());
        let artist = *self.artist_by_key.entry(artist_key).or_insert_with(|| {
            let i = self.artists.len();
            self.artists.push(Artist {
                name: artist_name.to_string(),
                photo: if cover != crate::images::NO_ART {
                    cover
                } else {
                    crate::images::NO_ART
                },
            });
            i
        });
        let i = self.albums.len();
        self.albums.push(Album {
            name: if al.title.is_empty() {
                "Альбом".into()
            } else {
                al.title.clone()
            },
            artist,
            cover,
            vk_id: Some(al.id),
            vk_owner_id: Some(al.owner_id),
            year: al.year,
        });
        self.album_by_key.insert(key, i);
        self.album_vk.insert(i, al.clone());
        i
    }

    /// Reconstructs a VK audio record from a catalog track (for API mutations/playback).
    pub fn vk_audio(&self, id: usize) -> Option<crate::vk::VkAudio> {
        let track = self.tracks.get(id)?;
        let src = track.source.as_ref()?;
        if src.owner_id == 0 {
            return None;
        }
        Some(crate::vk::VkAudio {
            recording: src.recording.clone(),
            id: src.audio_id,
            owner_id: src.owner_id,
            title: track.title.clone(),
            artist: self.artist(id).to_string(),
            duration: track.length,
            url: src.url.clone(),
            access_key: src.access_key.clone(),
            album_id: src.album_id,
            album_owner_id: src.album_owner_id,
            album_title: self
                .albums
                .get(track.album)
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            cover_url: src.cover_url.clone(),
            has_lyrics: src.has_lyrics,
            lyrics_id: None,
            date: src.date,
            is_explicit: false,
            genre_id: None,
            artist_id: src.artist_id.clone(),
            streams: Vec::new(),
        })
    }

    /// Reserves a remote artwork id for `url` and registers it with the image loader.
    pub fn art_for(&mut self, images: &mut crate::images::Images, url: Option<&str>) -> usize {
        let Some(url) = url.map(str::trim).filter(|u| !u.is_empty()) else {
            return crate::images::NO_ART;
        };
        if let Some(id) = self.remote_art.get(url) {
            return *id;
        }
        let id = self.next_art;
        self.next_art += 1;
        self.remote_art.insert(url.to_string(), id);
        images.register_url(id, url);
        id
    }

    /// Inserts or refreshes a real VK audio record and returns its catalog id.
    pub fn add_vk_audio(
        &mut self,
        a: &crate::vk::VkAudio,
        images: &mut crate::images::Images,
    ) -> usize {
        let key = a.key();
        let cover = self.art_for(images, a.cover_url.as_deref());
        if let Some(&id) = self.by_key.get(&key) {
            let source = Some(TrackSource {
                recording: a.recording.clone(),
                key: key.clone(),
                owner_id: a.owner_id,
                audio_id: a.id,
                access_key: a.access_key.clone(),
                url: a.best_stream().map(|(_, u)| u).or_else(|| a.url.clone()),
                has_lyrics: a.has_lyrics,
                cover_url: a.cover_url.clone(),
                album_id: a.album_id,
                album_owner_id: a.album_owner_id,
                artist_id: a.artist_id.clone(),
                artist_key: String::new(),
                album_key: String::new(),
                date: a.date,
            });
            let t = &mut self.tracks[id];
            if let Some(v) = a.artist_id.as_ref().filter(|v| !v.is_empty()) {
                self.artist_vk.insert(t.artist, v.clone());
                if let Some(source) = t.source.as_mut() {
                    source.artist_id = Some(v.clone());
                }
            }
            if !a.title.is_empty() {
                t.title = a.title.clone();
            }
            if a.duration > 0 {
                t.length = a.duration;
            }
            if !a.artist.is_empty() {
                t.search = format!("{} {} {}", t.title, a.artist, a.album_title).to_lowercase();
            }
            if let Some(existing) = t.source.as_mut() {
                if !a.recording.is_empty() && a.recording != existing.recording {
                    existing.recording.clone_from(&a.recording);
                    self.recording_revision += 1;
                }
                existing.url = source.as_ref().and_then(|s| s.url.clone());
                existing.has_lyrics = a.has_lyrics;
                if a.cover_url.is_some() {
                    existing.cover_url = a.cover_url.clone();
                }
            }
            if let Some(album) = self.albums.get_mut(t.album) {
                if cover != crate::images::NO_ART {
                    album.cover = cover;
                }
                if !crate::vk::unknown_title(&a.album_title) {
                    album.name = a.album_title.clone();
                }
            }
            return id;
        }
        let artist_key = if let Some(artist_id) = a.artist_id.as_deref().filter(|s| !s.is_empty()) {
            format!("id:{artist_id}")
        } else {
            format!("name:{}", a.artist.to_lowercase())
        };
        let artist = if let Some(&i) = self.artist_by_key.get(&artist_key) {
            if self.artists[i].photo == crate::images::NO_ART && cover != crate::images::NO_ART {
                self.artists[i].photo = cover;
            }
            i
        } else {
            let i = self.artists.len();
            self.artists.push(Artist {
                name: if a.artist.is_empty() {
                    "Неизвестный исполнитель".into()
                } else {
                    a.artist.clone()
                },
                photo: cover,
            });
            self.artist_by_key.insert(artist_key.clone(), i);
            i
        };
        if let Some(v) = a.artist_id.as_ref().filter(|v| !v.is_empty()) {
            self.artist_vk.insert(artist, v.clone());
        }
        let album_key = if let Some(album_id) = a.album_id {
            format!("al:{}_{}", a.album_owner_id.unwrap_or(a.owner_id), album_id)
        } else {
            format!("single:{artist_key}")
        };
        let album = if let Some(&i) = self.album_by_key.get(&album_key) {
            if !crate::vk::unknown_title(&a.album_title) {
                self.albums[i].name = a.album_title.clone();
            }
            i
        } else {
            let i = self.albums.len();
            let name = if !a.album_title.is_empty() {
                a.album_title.clone()
            } else if a.album_id.is_some() {
                "Альбом".into()
            } else {
                format!("{} — синглы", self.artists[artist].name)
            };
            self.albums.push(Album {
                name,
                artist,
                cover,
                vk_id: a.album_id,
                vk_owner_id: a.album_owner_id.or(Some(a.owner_id)),
                year: None,
            });
            self.album_by_key.insert(album_key.clone(), i);
            i
        };
        let id = self.tracks.len();
        let source = TrackSource {
            recording: a.recording.clone(),
            key: key.clone(),
            owner_id: a.owner_id,
            audio_id: a.id,
            access_key: a.access_key.clone(),
            url: a.best_stream().map(|(_, u)| u).or_else(|| a.url.clone()),
            has_lyrics: a.has_lyrics,
            cover_url: a.cover_url.clone(),
            album_id: a.album_id,
            album_owner_id: a.album_owner_id,
            artist_id: a.artist_id.clone(),
            artist_key,
            album_key,
            date: a.date,
        };
        let title = if a.title.is_empty() {
            "Без названия".to_string()
        } else {
            a.title.clone()
        };
        let search = format!(
            "{} {} {}",
            title, self.artists[artist].name, self.albums[album].name
        )
        .to_lowercase();
        self.tracks.push(Track {
            title,
            artist,
            album,
            length: a.duration,
            genre: 0,
            search,
            source: Some(source),
        });
        self.by_key.insert(key, id);
        id
    }
    pub fn cover(&self, id: usize) -> usize {
        self.albums[self.tracks[id].album].cover
    }
    pub fn artist(&self, id: usize) -> &str {
        self.artists
            .get(self.tracks.get(id).map(|t| t.artist).unwrap_or(0))
            .map(|a| a.name.as_str())
            .unwrap_or("")
    }
    pub fn results(&self, q: &str) -> Vec<usize> {
        let query = q.trim().to_lowercase();
        let mut result: Vec<_> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.search.contains(&query))
            .map(|(i, _)| i)
            .collect();
        if !query.is_empty() {
            result.sort_by_cached_key(|&i| {
                let t = self.tracks[i].title.to_lowercase();
                (t != query, !t.starts_with(&query))
            });
        }
        result
    }
}
#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct MixPreferences {
    pub mood: usize,
    pub familiarity: usize,
    pub language: usize,
}
impl MixPreferences {
    pub fn offset(self) -> usize {
        self.mood * 7 + self.familiarity * 11 + self.language * 19
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct User {
    pub name: String,
    pub photo: usize,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct AppSettings {
    pub design: crate::config::Design,
    pub collapsed: bool,
    pub theme: usize,
    pub left: f32,
    pub right: f32,
    pub mode: usize,
    pub auto_panel: bool,
    pub playback_log: bool,
    pub tint: f32,
    pub darkness: f32,
    pub saturation: f32,
    pub softness: f32,
    pub transparency: f32,
    pub speed: f32,
    pub backdrop: usize,
    pub pins: BTreeSet<usize>,
    pub order: Vec<usize>,
    pub layout_version: u8,
    pub oled: bool,
    pub accent: usize,
    pub dynamic: bool,
    pub blur: bool,
    pub motion: bool,
    pub reduce: bool,
    pub compact: bool,
    pub scale: usize,
    pub minimize: bool,
    pub close_action: usize,
    pub remember: bool,
    pub size: [f32; 2],
    pub quality: usize,
    pub normalize: bool,
    pub fade: f32,
    pub eq: [f32; 5],
    pub auto: bool,
    pub keys: Vec<String>,
    pub cache: usize,
    pub language: usize,
}
impl Default for AppSettings {
    fn default() -> Self {
        Self {
            design: Default::default(),
            collapsed: true,
            theme: 0,
            left: 272.,
            right: 344.,
            mode: 5,
            auto_panel: true,
            playback_log: false,
            tint: 0.045,
            darkness: 0.61,
            saturation: 1.23,
            softness: 0.5,
            transparency: 0.,
            speed: 1.,
            backdrop: 0,
            pins: Default::default(),
            order: vec![],
            layout_version: 3,
            oled: false,
            accent: 0,
            dynamic: true,
            blur: true,
            motion: true,
            reduce: false,
            compact: false,
            scale: 1,
            minimize: false,
            close_action: 0,
            remember: true,
            size: [1440., 900.],
            quality: 1,
            normalize: true,
            fade: 0.,
            eq: [0.; 5],
            auto: true,
            keys: KEYS.iter().map(|s| s.to_string()).collect(),
            cache: 96,
            language: 0,
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Saved {
    pub profiles: Vec<crate::config::Profile>,
    pub themes: Vec<crate::config::Theme>,
    pub folders: std::collections::BTreeMap<usize, String>,
    pub folder_names: Vec<String>,
    pub offsets: std::collections::BTreeMap<usize, i32>,
    pub lyrics: std::collections::BTreeMap<usize, String>,
    pub marks: std::collections::BTreeMap<usize, std::collections::BTreeMap<usize, f32>>,

    pub user: User,
    pub page: Page,
    pub mix: MixPreferences,
    pub discord_enabled: bool,
    pub library_order: Vec<usize>,
    #[serde(skip)]
    pub duplicate_likes: BTreeSet<usize>,
    pub library_aliases: std::collections::BTreeMap<usize, usize>,
    pub library_dates: std::collections::BTreeMap<usize, i64>,
    pub vk_mix_options: Option<std::collections::BTreeMap<String, BTreeSet<String>>>,
    pub settings: AppSettings,
    pub play: PlaybackState,
    pub library: BTreeSet<usize>,
    pub downloads: BTreeSet<usize>,
    pub hidden: BTreeSet<usize>,
    pub playlists: Vec<Playlist>,
    pub follows: BTreeSet<usize>,
    pub saved_albums: BTreeSet<usize>,
    pub history: Vec<usize>,
    pub queries: Vec<String>,
    pub query: String,
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            user: User {
                name: "Егор".into(),
                photo: 79,
            },
            page: Home,
            profiles: vec![],
            themes: vec![],
            folders: Default::default(),
            folder_names: vec![],
            offsets: Default::default(),
            marks: Default::default(),
            lyrics: Default::default(),
            mix: MixPreferences::default(),
            discord_enabled: false,
            library_order: Vec::new(),
            duplicate_likes: Default::default(),
            library_aliases: Default::default(),
            library_dates: Default::default(),
            vk_mix_options: None,
            settings: AppSettings::default(),
            play: PlaybackState::default(),
            library: (0..COUNT).collect(),
            downloads: (1..COUNT).step_by(29).collect(),
            hidden: BTreeSet::new(),
            playlists: [
                "Мой вайб",
                "Ночные поездки",
                "Для прогулки",
                "Любимое",
                "Музыка для работы",
                "Пульс города",
                "Вечеринка",
                "В дороге",
                "Инди на русском",
                "Медленный старт",
                "Заряд энергии",
                "Тихие вечера",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, n)| Playlist {
                name: n.into(),
                desc: if i < 4 {
                    "Личная подборка"
                } else {
                    "Выбор редакции VK Музыки"
                }
                .into(),
                cover: 48 + i,
                tracks: (0..24).map(|j| (i * 7 + j * 3) % COUNT).collect(),
                owned: i < 4,
                server_id: None,
                owner_id: None,
                access_key: String::new(),
                total: 24,
                loaded: true,
            })
            .collect(),
            follows: (0..9).collect(),
            saved_albums: (0..12).collect(),
            history: vec![
                0, 3, 7, 12, 5, 6, 9, 16, 20, 23, 19, 10, 11, 15, 2, 8, 1, 13, 22, 17, 14, 24, 25,
                29,
            ],
            queries: vec!["алёна швец.".into(), "Lovefool".into()],
            query: String::new(),
        }
    }
}
impl Saved {
    /// Recover links lost by older versions and resolve new search / mix rows.
    /// Never pick an arbitrary copy for deletion if several are saved.
    pub fn link_recordings(&mut self, cat: &Catalog) {
        self.duplicate_likes.clear();
        let mut saved = std::collections::HashMap::with_capacity(self.library.len());
        for &id in &self.library {
            if let Some(src) = cat.tracks.get(id).and_then(|t| t.source.as_ref())
                && !src.recording.is_empty()
            {
                saved
                    .entry(src.recording.as_str())
                    .and_modify(|slot| *slot = None)
                    .or_insert(Some(id));
            }
        }
        self.library_aliases.retain(|from, to| {
            if self.library.contains(from) || !self.library.contains(to) {
                return false;
            }
            let key = |i: usize| {
                cat.tracks
                    .get(i)
                    .and_then(|t| t.source.as_ref())
                    .map(|s| s.recording.as_str())
                    .unwrap_or_default()
            };
            key(*from).is_empty() || key(*to).is_empty() || key(*from) == key(*to)
        });
        for (i, t) in cat.tracks.iter().enumerate() {
            if let Some(src) = &t.source
                && let Some(&target) = saved.get(src.recording.as_str())
                && !self.library.contains(&i)
            {
                if let Some(copy) = target {
                    self.library_aliases.insert(i, copy);
                } else {
                    self.library_aliases.remove(&i);
                    self.duplicate_likes.insert(i);
                }
            }
        }
    }

    pub fn library_id(&self, id: usize) -> usize {
        self.library_aliases
            .get(&id)
            .copied()
            .filter(|x| self.library.contains(x))
            .unwrap_or(id)
    }
    pub fn liked(&self, id: usize) -> bool {
        self.duplicate_likes.contains(&id) || self.library.contains(&self.library_id(id))
    }
    pub fn ordered_library(&self) -> Vec<usize> {
        if self.library_order.is_empty() {
            return self.library.iter().copied().collect();
        }
        self.library_order
            .iter()
            .copied()
            .filter(|i| self.library.contains(i))
            .collect()
    }
    pub fn prepend_like(&mut self, id: usize) {
        if self.library_order.is_empty() {
            self.library_order.extend(self.library.iter().copied());
        }
        self.library_order.retain(|i| *i != id);
        self.library_order.insert(0, id);
        self.library.insert(id);
    }
    pub fn confirm_like(&mut self, id: usize, copy: usize, date: Option<i64>) {
        if copy != id {
            self.library.remove(&id);
            self.library_order.retain(|i| *i != copy);
            for item in &mut self.library_order {
                if *item == id {
                    *item = copy;
                }
            }
            self.library_aliases.insert(id, copy);
        }
        self.library.insert(copy);
        if let Some(date) = date.filter(|t| *t > 0) {
            self.library_dates.insert(copy, date);
        }
    }
    pub fn liked_date(&self, id: usize) -> Option<i64> {
        let target = self.library_id(id);
        self.library_dates
            .get(&target)
            .copied()
            .filter(|_| self.library.contains(&target))
    }
    pub fn replace_library(&mut self, order: Vec<usize>) {
        self.library = order.iter().copied().collect();
        self.library_order = order;
        self.library_dates.retain(|i, _| self.library.contains(i));
        self.library_aliases
            .retain(|i, j| self.library.contains(j) && !self.library.contains(i));
    }

    /// Empty per-account state for real VK mode (no demo tracks, playlists or history).
    pub fn empty() -> Self {
        let mut s = Self::default();
        s.user = User {
            name: String::new(),
            photo: crate::images::NO_ART,
        };
        s.page = Home;
        s.library.clear();
        s.downloads.clear();
        s.hidden.clear();
        s.playlists.clear();
        s.follows.clear();
        s.saved_albums.clear();
        s.history.clear();
        s.queries.clear();
        s.query.clear();
        s.play = PlaybackState::empty();
        s
    }

    pub fn valid(&self) -> bool {
        let p = &self.play;
        !p.queue.ids.is_empty()
            && p.queue.index < p.queue.ids.len()
            && p.repeat <= 2
            && p.pos >= 0.
            && p.pos < 300000.
            && p.queue
                .original
                .as_ref()
                .is_none_or(|list| !list.is_empty())
            && self.settings.keys.len() == KEYS.len()
            && self.mix.mood <= 6
            && self.mix.language <= 3
            && self.mix.familiarity <= 3
            && match self.page {
                Page::Genre(k) => k < 20,
                Page::Pair(k) => k < 6,
                Page::Station(k) => k < 100,
                _ => true,
            }
            && self
                .settings
                .size
                .iter()
                .all(|x| (400.0..=16384.).contains(x))
            && self.settings.mode <= 7
            && self.settings.theme < 9
            && self.settings.backdrop < 6
            && self.settings.scale < 4
            && self.settings.accent < 5
    }
}
pub fn time(s: f32) -> String {
    let s = s.max(0.) as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}
pub fn count(n: usize) -> String {
    if n >= 1000 {
        format!("{} {:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_references_and_catalog_integrity() {
        let c = Catalog::new();
        let s = Saved::default();
        assert_eq!(s.library.len(), 4642);
        assert_eq!(c.tracks[0].title, "MilkyWay");
        assert_eq!(c.artist(0), "алёна швец.");
        assert_eq!(time(s.play.pos), "02:46");
        assert_eq!(time(c.tracks[0].length as f32), "04:15");
        for (i, t) in c.tracks.iter().enumerate() {
            assert_eq!(t.artist, c.albums[t.album].artist);
            assert!(c.cover(i) < 64);
            assert!(t.length > 0);
        }
    }
    #[test]
    fn bilingual_search() {
        let c = Catalog::new();
        assert_eq!(c.results("mIlKyWaY")[0], 0);
        assert_eq!(c.results("оГнИ про")[0], 1);
        assert!(c.results("АЛЁНА").contains(&0));
        assert!(c.results("∅∅∅").is_empty());
    }
    #[test]
    fn personalized_ranking() {
        let c = Catalog::new();
        let mut s = Saved::default();
        s.mix.mood = 1;
        assert_eq!(c.recommend(&s)[0], 1);
        s.hidden.insert(1);
        assert!(!c.recommend(&s).contains(&1));
        s.mix.language = 3;
        assert!(
            c.recommend(&s)
                .iter()
                .all(|&i| c.tracks[i].title.contains("Piano")
                    || c.tracks[i].title.contains("Instrumental"))
        );
    }
    #[test]
    fn invalid_local_state_is_rejected() {
        let mut s = Saved::default();
        s.page = Page::Genre(999);
        assert!(!s.valid());
        s.page = Page::Home;
        s.play.queue.index = COUNT;
        assert!(!s.valid());
        s.play.queue.index = 0;
        s.play.repeat = 3;
        assert!(!s.valid());
        s.play.repeat = 0;
        s.play.queue.ids.clear();
        assert!(!s.valid());
        // Real catalogs use ids beyond the demo range; structural validation must accept them.
        s.play.queue.ids = vec![1_500_000];
        s.play.queue.index = 0;
        assert!(s.valid());
    }
}

impl Playlist {
    pub fn count_label(&self) -> String {
        let n = self.total.max(self.tracks.len());
        if n == 0 && !self.loaded && self.server_id.is_some() {
            return "Плейлист VK".into();
        }
        let word = match (n % 100, n % 10) {
            (11..=14, _) => "треков",
            (_, 1) => "трек",
            (_, 2..=4) => "трека",
            _ => "треков",
        };
        format!("{} {word}", count(n))
    }
}

#[test]
fn confirmed_likes_keep_click_order_and_dates() {
    let mut s = Saved::empty();
    s.replace_library(vec![12, 2, 8]);
    s.prepend_like(1);
    s.prepend_like(3);
    s.confirm_like(3, 90, Some(56));
    s.confirm_like(1, 8, Some(54));
    assert_eq!(s.ordered_library(), vec![90, 8, 12, 2]);
    assert!(s.liked(1) && s.liked(8));
    assert_eq!(s.liked_date(1), Some(54));
    s.replace_library(vec![8, 90, 2]);
    assert_eq!(s.ordered_library(), vec![8, 90, 2]);
    assert!(!s.liked(12));
    s.replace_library(vec![90, 2]);
    assert_eq!(s.liked_date(1), None);
    assert!(!s.liked(1));
}

#[test]
fn links_saved_copies_by_vk_recording_after_sync() {
    let mut catalog = Catalog::empty();
    for (i, recording) in ["track_id:a", "track_id:a", "track_id:b", "", "track_id:a"]
        .into_iter()
        .enumerate()
    {
        let mut track = catalog.tracks[0].clone();
        track.source = Some(TrackSource {
            recording: recording.into(),
            audio_id: i as i64 + 1,
            ..Default::default()
        });
        catalog.tracks.push(track);
    }
    let mut s = Saved::empty();
    s.replace_library(vec![2]);
    s.link_recordings(&catalog);
    assert_eq!(s.library_id(1), 2);
    assert!(s.liked(1) && s.liked(5));
    assert!(!s.liked(3) && !s.liked(4));
    let mut s: Saved = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    s.replace_library(vec![5]);
    s.link_recordings(&catalog);
    assert_eq!(s.library_id(1), 5);
    s.replace_library(vec![]);
    s.link_recordings(&catalog);
    assert!(!s.liked(1));
    s.replace_library(vec![2, 5]);
    s.link_recordings(&catalog);
    assert_eq!(s.library_id(1), 1);
    assert!(s.liked(1) && s.duplicate_likes.contains(&1));
    assert!(!s.duplicate_likes.contains(&2));
    s.replace_library(vec![5]);
    s.link_recordings(&catalog);
    assert!(s.liked(1) && !s.duplicate_likes.contains(&1));
    assert_eq!(s.library_id(1), 5);
}
