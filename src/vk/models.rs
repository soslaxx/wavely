//! Data models for the VK Music API responses (the wire format follows the
//! Android client: snake_case JSON with string audio/artist identifiers).

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn val_str(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn val_i64(v: &Value, key: &str) -> Option<i64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    }
}

pub fn val_bool(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        _ => false,
    }
}

pub fn val_str_vec(v: &Value, key: &str) -> Vec<String> {
    match v.get(key) {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| match x {
                Value::String(s) => Some(s.clone()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Picks the largest available image URL from a VK photo/thumb object.
pub fn pick_photo(v: &Value) -> Option<String> {
    if let Value::String(s) = v {
        return (!s.is_empty()).then(|| s.clone());
    }
    if let Some(arr) = v.as_array() {
        let mut best: Option<(i64, String)> = None;
        for item in arr {
            let url = pick_photo(item);
            let width = val_i64(item, "width").unwrap_or(0);
            if let Some(url) = url
                && best.as_ref().is_none_or(|(w, _)| width > *w)
            {
                best = Some((width, url));
            }
        }
        return best.map(|(_, u)| u);
    }
    if !v.is_object() {
        return None;
    }
    for key in [
        "photo_1200",
        "photo_1000",
        "photo_800",
        "photo_600",
        "photo_400_orig",
        "photo_400",
        "photo_300",
        "photo_270",
        "photo_200_orig",
        "photo_200",
        "photo_100",
        "photo_68",
        "photo_50",
        "photo_max_orig",
        "photo_max",
        "cover",
        "url",
    ] {
        if let Some(Value::String(s)) = v.get(key)
            && !s.is_empty()
        {
            return Some(s.clone());
        }
    }
    for key in [
        "thumb", "photo", "cover", "image", "images", "album", "thumbs", "sizes",
    ] {
        if let Some(inner) = v.get(key)
            && let Some(found) = pick_photo(inner)
        {
            return Some(found);
        }
    }
    None
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VkProfile {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub screen_name: String,
    #[serde(default)]
    pub photo: String,
}

impl VkProfile {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_string()
    }
}

/// A VK audio record together with everything playback and UI need.
#[derive(Clone, Debug, Default)]
pub struct VkAudio {
    /// Recording identity survives VK copying an audio into a personal library.
    pub recording: String,
    pub id: i64,
    pub owner_id: i64,
    pub title: String,
    pub artist: String,
    pub duration: u32,
    pub url: Option<String>,
    pub access_key: String,
    pub album_id: Option<i64>,
    pub album_owner_id: Option<i64>,
    pub album_title: String,
    pub cover_url: Option<String>,
    pub has_lyrics: bool,
    pub lyrics_id: Option<i64>,
    pub date: Option<i64>,
    pub is_explicit: bool,
    pub genre_id: Option<i64>,
    pub artist_id: Option<String>,
    /// Available streams ordered by playback preference (mp3, aac, flac, ...).
    pub streams: Vec<(String, String)>,
}

impl VkAudio {
    pub fn matches_copy(&self, other: &Self) -> bool {
        if !self.recording.is_empty() && !other.recording.is_empty() {
            return self.recording == other.recording;
        }
        // Only used alongside the exact owner + id returned by audio.add.
        self.title == other.title && self.duration == other.duration && self.artist == other.artist
    }

    pub fn key(&self) -> String {
        format!("{}_{}", self.owner_id, self.id)
    }

    /// Selects a direct stream that Windows Media Foundation can decode natively.
    pub fn best_stream(&self) -> Option<(String, String)> {
        const PRIORITY: [&str; 3] = ["mp3", "aac", "flac"];
        for wanted in PRIORITY {
            if let Some((t, u)) = self
                .streams
                .iter()
                .find(|(t, u)| t.eq_ignore_ascii_case(wanted) && !u.is_empty())
            {
                return Some((t.clone(), u.clone()));
            }
        }
        self.url
            .clone()
            .filter(|u| !u.is_empty())
            .map(|u| ("mp3".into(), u))
    }

    pub fn from_json(v: &Value) -> Option<Self> {
        let id = val_i64(v, "id")?;
        let owner_id = val_i64(v, "owner_id").unwrap_or(0);
        let mut artist = val_str(v, "artist");
        if artist.is_empty() {
            artist = val_str(v, "artist_name");
        }
        let album = v.get("album");
        let album_id = val_i64(v, "album_id").or_else(|| album.and_then(|a| val_i64(a, "id")));
        let album_owner_id = album
            .and_then(|a| val_i64(a, "owner_id"))
            .or_else(|| v.get("album").and_then(|a| val_i64(a, "owner_id")));
        let album_title = album.map(release_title).unwrap_or_default();
        let cover_url = pick_photo(v.get("thumb").unwrap_or(&Value::Null))
            .or_else(|| album.and_then(pick_photo))
            .or_else(|| v.get("main_artists").and_then(pick_photo));
        let mut streams = Vec::new();
        if let Some(Value::Array(list)) = v.get("audio_streams") {
            for s in list {
                let t = val_str(s, "type").to_lowercase();
                let u = val_str(s, "url");
                if !t.is_empty() && !u.is_empty() {
                    streams.push((t, u));
                }
            }
        }
        let date = val_i64(v, "date");
        let recording = ["track_id", "release_audio_id", "file_id"]
            .into_iter()
            .find_map(|key| {
                let value = val_str(v, key);
                (!value.is_empty() && value != "0" && value != "-1")
                    .then(|| format!("{key}:{value}"))
            })
            .unwrap_or_default();
        Some(Self {
            recording,
            id,
            owner_id,
            title: {
                let t = val_str(v, "title");
                if t.is_empty() {
                    "Без названия".into()
                } else {
                    t
                }
            },
            artist: if artist.is_empty() {
                "Неизвестный исполнитель".into()
            } else {
                artist
            },
            duration: val_i64(v, "duration").unwrap_or(0).max(0) as u32,
            url: v
                .get("url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty()),
            access_key: val_str(v, "access_key"),
            album_id,
            album_owner_id,
            album_title,
            cover_url,
            has_lyrics: val_bool(v, "has_lyrics") || val_i64(v, "lyrics_id").unwrap_or(0) > 0,
            lyrics_id: val_i64(v, "lyrics_id"),
            date,
            is_explicit: val_bool(v, "is_explicit"),
            genre_id: val_i64(v, "genre_id").or_else(|| val_i64(v, "track_genre_id")),
            artist_id: v
                .get("main_artists")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .map(|x| val_str(x, "id"))
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    v.get("main_artist")
                        .and_then(Value::as_str)
                        .and_then(|s| s.split('_').next())
                        .map(str::to_string)
                }),
            streams,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct VkPlaylist {
    pub id: i64,
    pub owner_id: i64,
    pub title: String,
    pub description: String,
    pub cover_url: Option<String>,
    pub count: usize,
    pub access_key: String,
    pub is_following: bool,
    pub year: Option<u32>,
    pub artists: String,
    pub tracks: Vec<VkAudio>,
}

impl VkPlaylist {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = val_i64(v, "id")?;
        let owner_id = val_i64(v, "owner_id")
            .or_else(|| v.get("original").and_then(|o| val_i64(o, "owner_id")))
            .unwrap_or(0);
        let photo = v
            .get("photo")
            .or_else(|| v.get("thumbs"))
            .unwrap_or(&Value::Null);
        let artists = v
            .get("main_artists")
            .or_else(|| v.get("artists"))
            .and_then(|a| a.as_array())
            .map(|a| {
                a.iter()
                    .map(|x| val_str(x, "name"))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let tracks = v
            .get("audios")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkAudio::from_json).collect())
            .unwrap_or_default();
        Some(Self {
            id,
            owner_id,
            title: release_title(v),
            description: val_str(v, "description"),
            cover_url: pick_photo(photo).or_else(|| pick_photo(v)),
            count: val_i64(v, "count")
                .or_else(|| val_i64(v, "audios_count"))
                .or_else(|| val_i64(v, "tracks_count"))
                .unwrap_or(0)
                .max(0) as usize,
            access_key: val_str(v, "access_key"),
            is_following: val_bool(v, "is_following"),
            year: val_i64(v, "year").map(|y| y.max(0) as u32),
            artists,
            tracks,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct VkArtist {
    pub id: String,
    pub name: String,
    pub photo_url: Option<String>,
    pub is_followed: bool,
    pub can_follow: bool,
    pub bio: String,
}

impl VkArtist {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = val_str(v, "id");
        let name = val_str(v, "name");
        if id.is_empty() || name.is_empty() {
            return None;
        }
        Some(Self {
            id,
            name,
            photo_url: pick_photo(v.get("photo").unwrap_or(&Value::Null))
                .or_else(|| pick_photo(v.get("photo_url").unwrap_or(&Value::Null))),
            is_followed: val_bool(v, "is_followed"),
            can_follow: val_bool(v, "can_follow"),
            bio: {
                let bio = val_str(v, "bio");
                if bio.is_empty() {
                    val_str(v, "about")
                } else {
                    bio
                }
            },
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VkAlbum {
    pub id: i64,
    pub owner_id: i64,
    pub title: String,
    pub cover_url: Option<String>,
    pub year: Option<u32>,
    pub artists: String,
}

impl VkAlbum {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = val_i64(v, "id")?;
        Some(Self {
            id,
            owner_id: val_i64(v, "owner_id").unwrap_or(0),
            title: release_title(v),
            cover_url: pick_photo(v.get("thumb").unwrap_or(&Value::Null)).or_else(|| pick_photo(v)),
            year: val_i64(v, "year").map(|y| y.max(0) as u32),
            artists: v
                .get("main_artists")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .map(|x| val_str(x, "name"))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct VkBlock {
    pub id: String,
    pub data_type: String,
    pub layout: String,
    pub title: String,
    pub url: Option<String>,
    pub next_from: Option<String>,
    pub audios: Vec<VkAudio>,
    pub playlists: Vec<VkPlaylist>,
    pub artists: Vec<VkArtist>,
    pub albums: Vec<VkAlbum>,
    pub mixes: Vec<VkStreamMix>,
    pub links: Vec<CatalogLink>,
}

/// A catalog section descriptor returned by `catalog.getAudio`.
#[derive(Clone, Debug, Default)]
pub struct VkSectionRef {
    pub id: String,
    pub title: String,
    pub url: String,
}

/// A resolved VK catalog/search response: flat entity lists plus rich blocks.
#[derive(Clone, Debug, Default)]
pub struct VkFeed {
    pub audios: Vec<VkAudio>,
    pub playlists: Vec<VkPlaylist>,
    pub artists: Vec<VkArtist>,
    pub albums: Vec<VkAlbum>,
    pub mixes: Vec<VkStreamMix>,
    pub blocks: Vec<VkBlock>,
    pub next_from: Option<String>,
    pub sections: Vec<VkSectionRef>,
    pub default_section: Option<String>,
}

impl VkFeed {
    /// Appends entities from another feed, avoiding duplicate audio/playlist ids.
    pub fn merge_from(&mut self, other: VkFeed) {
        if self.default_section.is_none() {
            self.default_section = other.default_section;
        }
        for section in other.sections {
            if !self.sections.iter().any(|s| s.id == section.id) {
                self.sections.push(section)
            }
        }
        for block in other.blocks {
            if block.id.is_empty() || !self.blocks.iter().any(|b| b.id == block.id) {
                self.blocks.push(block)
            }
        }
        for a in other.audios {
            if !self
                .audios
                .iter()
                .any(|x| x.id == a.id && x.owner_id == a.owner_id)
            {
                self.audios.push(a);
            }
        }
        for p in other.playlists {
            if !self
                .playlists
                .iter()
                .any(|x| x.id == p.id && x.owner_id == p.owner_id)
            {
                self.playlists.push(p);
            }
        }
        for a in other.artists {
            if let Some(existing) = self.artists.iter_mut().find(|x| x.id == a.id) {
                if !a.bio.is_empty() {
                    *existing = a;
                }
            } else {
                self.artists.push(a);
            }
        }
        for al in other.albums {
            if !self
                .albums
                .iter()
                .any(|x| x.id == al.id && x.owner_id == al.owner_id)
            {
                self.albums.push(al);
            }
        }
        for m in other.mixes {
            if !self.mixes.iter().any(|x| x.id == m.id) {
                self.mixes.push(m);
            }
        }
    }
    /// Resolves the VK `ResponseData` shape: blocks reference top-level entities by id.
    pub fn from_response(resp: &Value) -> Self {
        let audios: Vec<VkAudio> = resp
            .get("audios")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkAudio::from_json).collect())
            .unwrap_or_default();
        let mut playlists: Vec<VkPlaylist> = resp
            .get("playlists")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkPlaylist::from_json).collect())
            .unwrap_or_default();
        if let Some(single) = resp.get("playlist")
            && let Some(p) = VkPlaylist::from_json(single)
        {
            playlists.push(p);
        }
        let mut artists: Vec<VkArtist> = resp
            .get("artists")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkArtist::from_json).collect())
            .unwrap_or_default();
        if let Some(artist) = resp.get("artist").and_then(VkArtist::from_json)
            && !artists.iter().any(|a| a.id == artist.id)
        {
            artists.push(artist);
        }
        for audio in resp
            .get("audios")
            .or_else(|| resp.get("items"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for field in ["main_artists", "featured_artists"] {
                for artist in audio
                    .get(field)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(VkArtist::from_json)
                {
                    if !artists.iter().any(|a| a.id == artist.id) {
                        artists.push(artist)
                    }
                }
            }
        }
        let albums: Vec<VkAlbum> = resp
            .get("albums")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkAlbum::from_json).collect())
            .unwrap_or_default();
        let mixes: Vec<VkStreamMix> = resp
            .get("audio_stream_mixes")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(VkStreamMix::from_json).collect())
            .unwrap_or_default();
        let mut blocks = Vec::new();
        if let Some(block) = resp
            .get("block")
            .and_then(|b| parse_block(b, &audios, &playlists, &artists, &albums, &mixes))
        {
            blocks.push(block);
        }
        let mut push_section = |section: &Value| {
            if let Some(list) = section.get("blocks").and_then(Value::as_array) {
                for b in list {
                    if let Some(block) =
                        parse_block(b, &audios, &playlists, &artists, &albums, &mixes)
                    {
                        blocks.push(block);
                    }
                }
            }
        };
        if let Some(section) = resp.get("section") {
            push_section(section);
        }
        push_section(resp);
        if let Some(list) = resp
            .get("catalog")
            .and_then(|c| c.get("sections"))
            .and_then(Value::as_array)
        {
            for section in list {
                push_section(section);
            }
        }
        add_media(resp, &mut blocks);
        let mut sections = Vec::new();
        let mut default_section = None;
        if let Some(cat) = resp.get("catalog") {
            default_section = cat
                .get("default_section")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if let Some(list) = cat.get("sections").and_then(Value::as_array) {
                for s in list {
                    let id = val_str(s, "id");
                    if !id.is_empty() {
                        sections.push(VkSectionRef {
                            id,
                            title: val_str(s, "title"),
                            url: val_str(s, "url"),
                        });
                    }
                }
            }
        }
        if let Some(list) = resp.get("sections").and_then(Value::as_array) {
            for s in list {
                let id = val_str(s, "id");
                if !id.is_empty() && !sections.iter().any(|x| x.id == id) {
                    sections.push(VkSectionRef {
                        id,
                        title: val_str(s, "title"),
                        url: val_str(s, "url"),
                    });
                }
            }
        }
        if default_section.is_none() {
            default_section = resp
                .get("default_section")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| sections.first().map(|s| s.id.clone()));
        }
        let next_from = resp
            .get("section")
            .and_then(|s| s.get("next_from"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut audios = audios;
        if resp.get("items").is_some() {
            if let Some(items) = resp.get("items").and_then(Value::as_array) {
                for it in items {
                    if let Some(a) = VkAudio::from_json(it)
                        && !audios
                            .iter()
                            .any(|x| x.id == a.id && x.owner_id == a.owner_id)
                    {
                        audios.push(a);
                    }
                }
            }
        }
        if let Some(p) = resp.get("playlist")
            && let Some(tracks) = p.get("audios").and_then(Value::as_array)
        {
            for t in tracks {
                if let Some(a) = VkAudio::from_json(t)
                    && !audios
                        .iter()
                        .any(|x| x.id == a.id && x.owner_id == a.owner_id)
                {
                    audios.push(a);
                }
            }
        }
        Self {
            audios,
            playlists,
            artists,
            albums,
            mixes,
            blocks,
            next_from,
            sections,
            default_section,
        }
    }
}

fn parse_block(
    b: &Value,
    audios: &[VkAudio],
    playlists: &[VkPlaylist],
    artists: &[VkArtist],
    albums: &[VkAlbum],
    mixes: &[VkStreamMix],
) -> Option<VkBlock> {
    let layout = b.get("layout");
    let layout_name = layout.map(|l| val_str(l, "name")).unwrap_or_default();
    let data_type = val_str(b, "data_type");
    let title = layout
        .map(|l| val_str(l, "title"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| val_str(b, "title"));
    let id = val_str(b, "id");
    if id.is_empty() && title.is_empty() && data_type.is_empty() {
        return None;
    }
    let mut block_audios = Vec::new();
    for key in val_str_vec(b, "audios_ids") {
        let mut parts = key.split('_');
        let (Some(owner), Some(audio)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(owner), Ok(audio)) = (owner.parse::<i64>(), audio.parse::<i64>()) else {
            continue;
        };
        if let Some(a) = audios.iter().find(|a| a.id == audio && a.owner_id == owner)
            && !block_audios
                .iter()
                .any(|x: &VkAudio| x.id == a.id && x.owner_id == a.owner_id)
        {
            block_audios.push(a.clone());
        }
    }
    let block_playlists = val_str_vec(b, "playlists_ids")
        .into_iter()
        .filter_map(|id| {
            let mut parts = id.split('_');
            let owner = parts.next().and_then(|s| s.parse::<i64>().ok());
            let pid = parts.next().and_then(|s| s.parse::<i64>().ok());
            playlists
                .iter()
                .find(|p| {
                    p.id.to_string() == id
                        || format!("{}_{}", p.owner_id, p.id) == id
                        || (Some(p.owner_id) == owner && Some(p.id) == pid)
                })
                .cloned()
        })
        .collect();
    let block_artists = val_str_vec(b, "artists_ids")
        .into_iter()
        .filter_map(|id| artists.iter().find(|a| a.id == id).cloned())
        .collect();
    let block_albums = if let Some(list) = b.get("albums").and_then(Value::as_array) {
        list.iter().filter_map(VkAlbum::from_json).collect()
    } else if let Some(ids) = b.get("album_ids").and_then(Value::as_array) {
        ids.iter()
            .filter_map(|id| {
                let id = id.as_i64()?;
                albums.iter().find(|a| a.id == id).cloned()
            })
            .collect()
    } else {
        val_str_vec(b, "albums_ids")
            .into_iter()
            .filter_map(|id| {
                let mut parts = id.split('_');
                let owner = parts.next().and_then(|s| s.parse::<i64>().ok());
                let album = parts.next().and_then(|s| s.parse::<i64>().ok());
                albums
                    .iter()
                    .find(|a| {
                        a.id.to_string() == id
                            || (Some(a.owner_id) == owner && Some(a.id) == album)
                    })
                    .cloned()
            })
            .collect()
    };
    let block_mixes = val_str_vec(b, "audio_stream_mixes_ids")
        .into_iter()
        .filter_map(|id| mixes.iter().find(|m| m.id == id).cloned())
        .collect();
    Some(VkBlock {
        id,
        data_type,
        layout: layout_name,
        title,
        url: b.get("url").and_then(Value::as_str).map(str::to_string),
        next_from: b
            .get("next_from")
            .and_then(Value::as_str)
            .map(str::to_string),
        audios: block_audios,
        playlists: block_playlists,
        artists: block_artists,
        albums: block_albums,
        mixes: block_mixes,
        links: vec![],
    })
}

/// VK Mix descriptor from `audio_stream_mixes`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VkStreamMix {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub background_animation_url: String,
}

impl VkStreamMix {
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = val_str(v, "id");
        if id.is_empty() {
            return None;
        }
        Some(Self {
            id,
            description: val_str(v, "description"),
            background_animation_url: val_str(v, "background_animation_url"),
        })
    }
}

/// Parsed VK lyrics (`audio.getLyrics`).
#[derive(Clone, Debug, Default)]
pub struct VkLyrics {
    pub text: Vec<String>,
    pub timestamps: Vec<VkLyricTimestamp>,
}

#[derive(Clone, Debug, Default)]
pub struct VkLyricTimestamp {
    pub begin_ms: i64,
    pub end_ms: i64,
    pub line: String,
}

impl VkLyrics {
    pub fn from_json(resp: &Value) -> Option<Self> {
        let info = resp.get("lyrics").unwrap_or(resp);
        let text: Vec<String> = match info.get("text") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect(),
            Some(Value::String(s)) => s.lines().map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let timestamps: Vec<VkLyricTimestamp> = info
            .get("timestamps")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|t| VkLyricTimestamp {
                        begin_ms: val_i64(t, "begin").unwrap_or(0),
                        end_ms: val_i64(t, "end").unwrap_or(0),
                        line: val_str(t, "line"),
                    })
                    .filter(|t| !t.line.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if text.is_empty() && timestamps.is_empty() {
            return None;
        }
        Some(Self { text, timestamps })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_audio_and_prefers_direct_streams() {
        let v = json!({
            "id": 456,
            "owner_id": 123,
            "title": "Track",
            "artist": "Artist",
            "duration": 201,
            "url": "https://cdn.example/a.mp3",
            "access_key": "key",
            "has_lyrics": true,
            "thumb": {"photo_300": "https://img.example/300.jpg", "photo_600": "https://img.example/600.jpg"},
            "main_artists": [{"id": "777", "name": "Artist"}],
            "audio_streams": [
                {"type": "hls", "url": "https://cdn.example/master.m3u8"},
                {"type": "flac", "url": "https://cdn.example/a.flac"},
                {"type": "mp3", "url": "https://cdn.example/a-stream.mp3"}
            ]
        });
        let a = VkAudio::from_json(&v).expect("audio");
        assert_eq!(a.key(), "123_456");
        assert_eq!(a.cover_url.as_deref(), Some("https://img.example/600.jpg"));
        assert_eq!(a.artist_id.as_deref(), Some("777"));
        assert!(a.has_lyrics);
        let (kind, url) = a.best_stream().expect("stream");
        assert_eq!(kind, "mp3");
        assert_eq!(url, "https://cdn.example/a-stream.mp3");
        let mut no_streams = a.clone();
        no_streams.streams.clear();
        assert_eq!(
            no_streams.best_stream().unwrap().1,
            "https://cdn.example/a.mp3"
        );
    }

    #[test]
    fn resolves_blocks_and_catalog_sections() {
        let v = json!({
            "catalog": {
                "default_section": "sec_main",
                "sections": [{"id": "sec_main", "title": "Для вас", "url": "vk.ru/audio"}]
            }
        });
        let feed = VkFeed::from_response(&v);
        assert_eq!(feed.default_section.as_deref(), Some("sec_main"));
        assert_eq!(feed.sections.len(), 1);

        let section = json!({
            "section": {
                "id": "sec_main",
                "next_from": "next_page",
                "blocks": [{
                    "id": "blk1",
                    "data_type": "music_recommended_playlists",
                    "layout": {"name": "list", "title": "Для вас"},
                    "audios_ids": ["123_456"],
                    "playlists_ids": ["55"],
                    "artists_ids": ["777"]
                }]
            },
            "audios": [{"id": 456, "owner_id": 123, "title": "T", "artist": "A", "duration": 10}],
            "playlists": [{"id": 55, "owner_id": 123, "title": "PL", "count": 3}],
            "artists": [{"id": "777", "name": "Artist"}]
        });
        let feed = VkFeed::from_response(&section);
        assert_eq!(feed.next_from.as_deref(), Some("next_page"));
        assert_eq!(feed.blocks.len(), 1);
        let b = &feed.blocks[0];
        assert_eq!(b.title, "Для вас");
        assert_eq!(b.audios.len(), 1);
        assert_eq!(b.playlists.len(), 1);
        assert_eq!(b.artists.len(), 1);
    }

    #[test]
    fn parses_lyrics_with_timestamps_and_plain_text() {
        let timed = json!({"lyrics": {"text": ["one", "two"], "timestamps": [{"begin": 1000, "end": 2500, "line": "one"}]}});
        let l = VkLyrics::from_json(&timed).expect("lyrics");
        assert_eq!(l.timestamps.len(), 1);
        assert_eq!(l.timestamps[0].begin_ms, 1000);
        let plain = json!({"lyrics": {"text": ["hello", "world"]}});
        let l = VkLyrics::from_json(&plain).expect("lyrics");
        assert!(l.timestamps.is_empty());
        assert_eq!(l.text, vec!["hello", "world"]);
    }
}

#[derive(Clone, Debug, Default)]
pub struct CatalogLink {
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
    pub destination: String,
}
pub fn vk_url(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some("vk.com" | "vk.ru" | "m.vk.com" | "m.vk.ru" | "music.vk.com" | "music.vk.ru")
            )
    })
}
/// Keep catalog destinations inside the music client. Ordinary VK pages stay external.
pub fn catalog_route(link: &str) -> Option<String> {
    if !vk_url(link) {
        return None;
    }
    let u = url::Url::parse(link).ok()?;
    let path = u.path().trim_matches('/');
    if let Some(key) = path.strip_prefix("audio") {
        let mut fields = key.split('_');
        if fields.next()?.parse::<i64>().is_ok()
            && fields.next().is_some_and(|id| id.parse::<u64>().is_ok())
            && key.len() < 200
            && key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Some(format!("audio:{key}"));
        }
    }
    [
        "music",
        "audio",
        "podcast",
        "book",
        "kids",
        "audiobook",
        "artist/",
        "show/",
    ]
    .iter()
    .any(|p| path.starts_with(p))
    .then(|| format!("catalog:{link}"))
}
fn add_media(v: &Value, blocks: &mut Vec<VkBlock>) {
    let raw = v.get("section").unwrap_or(v);
    for row in raw["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(
            v["catalog"]["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|s| s["blocks"].as_array().into_iter().flatten()),
        )
        .chain(v.get("block"))
    {
        let id = val_str(row, "id");
        let Some(block) = blocks.iter_mut().find(|b| b.id == id) else {
            continue;
        };
        let (key, field) = match block.data_type.as_str() {
            "videos" => ("videos", "videos_ids"),
            "artist_videos" => ("artist_videos", "artist_videos_ids"),
            "radiostations" => ("radio_stations", "radio_stations_ids"),
            "links" => ("links", "links_ids"),
            "audio_books" => ("audio_books", "audio_book_ids"),
            "podcasts" => ("podcasts", "podcast_items_ids"),
            "catalog_banners" => ("catalog_banners", "catalog_banner_ids"),
            _ => continue,
        };
        let ids = val_str_vec(row, field);
        for item in v[key].as_array().into_iter().flatten() {
            let id = val_str(item, "id");
            if !ids.is_empty()
                && !ids
                    .iter()
                    .any(|x| *x == id || *x == format!("{}_{}", val_str(item, "owner_id"), id))
            {
                continue;
            }
            if matches!(key, "videos" | "artist_videos") {
                if let Some(video) = music_video(item) {
                    block.links.push(video);
                }
                continue;
            }
            if key == "radio_stations" {
                let stream = val_str(item, "stream_url");
                if let Some(id) = val_i64(item, "id")
                    && stream.starts_with("https://")
                    && item["is_enabled"] != false
                {
                    block.audios.push(VkAudio {
                        id,
                        owner_id: 0,
                        artist: "Радио VK".into(),
                        title: val_str(item, "name"),
                        cover_url: pick_photo(&item["logo_png_url"]),
                        url: Some(stream),
                        ..Default::default()
                    });
                }
                continue;
            }
            let mut title = val_str(item, "title");
            let mut subtitle = val_str(item, "subtitle");
            let mut destination = val_str(item, "url");
            if key == "catalog_banners" {
                destination = val_str(&item["click_action"]["action"], "url");
                subtitle = val_str(item, "text")
            }
            if key == "audio_books" {
                subtitle = val_str(&item["authors"][0], "name");
                if destination.is_empty() {
                    destination = val_str(row, "url");
                }
            }
            if key == "podcasts" {
                let podcast = val_str(item, "podcast_title");
                if title.is_empty() {
                    title = podcast.clone()
                } else if subtitle.is_empty() {
                    subtitle = podcast
                }
                if let Some(mut episode) = VkAudio::from_json(item.get("audio").unwrap_or(item))
                    && (episode
                        .url
                        .as_deref()
                        .is_some_and(|s| s.starts_with("https://"))
                        || !episode.streams.is_empty())
                {
                    if episode.artist.is_empty() {
                        episode.artist = subtitle.clone()
                    }
                    if episode.title == "Без названия" {
                        episode.title = title.clone()
                    }
                    block.audios.push(episode);
                    continue;
                }
                if destination.is_empty() {
                    destination = val_str(row, "url");
                }
            }
            if destination.starts_with('/') && !destination.starts_with("//") {
                destination = format!("https://vk.ru{destination}")
            }
            if !vk_url(&destination) {
                destination.clear()
            }
            if title.is_empty() {
                continue;
            }
            let image = pick_photo(&item["image"])
                .or_else(|| pick_photo(&item["images"]))
                .or_else(|| pick_photo(&item["cover"]))
                .or_else(|| pick_photo(&item["thumbs"]));
            block.links.push(CatalogLink {
                title,
                subtitle,
                image,
                destination,
            });
        }
    }
}

pub fn artist_link(link: &str) -> Option<String> {
    if !vk_url(link) {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    let path = url.path().trim_end_matches('/');
    let slug = path
        .strip_prefix("/artist/")
        .or_else(|| path.strip_prefix("/music/artist/"))?;
    (!slug.is_empty()
        && slug
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')))
    .then(|| slug.to_string())
}
#[test]
fn artist_routes() {
    for s in [
        "https://vk.ru/artist/mashaimedved",
        "https://m.vk.com/music/artist/mashaimedved/?ref=music",
    ] {
        assert_eq!(artist_link(s).as_deref(), Some("mashaimedved"));
    }
    for s in [
        "https://vk.ru/artist/",
        "https://vk.ru/artist/test/extra",
        "https://vk.ru.example.org/artist/test",
    ] {
        assert!(artist_link(s).is_none());
    }
}
pub fn album_link(link: &str) -> Option<VkPlaylist> {
    if !vk_url(link) {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    let path = url.path().trim_end_matches('/');
    let mut parts = path
        .strip_prefix("/music/album/")
        .or_else(|| path.strip_prefix("/music/playlist/"))?
        .splitn(3, '_');
    let owner_id = parts.next()?.parse().ok()?;
    let id = parts.next()?.parse().ok()?;
    let access_key = parts.next().unwrap_or_default();
    if owner_id == 0
        || id <= 0
        || !access_key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return None;
    }
    Some(VkPlaylist {
        owner_id,
        id,
        access_key: access_key.into(),
        ..Default::default()
    })
}
#[test]
fn album_route() {
    let p =
        album_link("https://vk.ru/music/album/-2000646198_28646198_example?from=music").unwrap();
    assert_eq!(
        (p.owner_id, p.id, p.access_key),
        (-2000646198, 28646198, "example".into())
    );
    assert!(album_link("https://example.org/music/album/1_2").is_none());
}

pub fn player_url(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some(
                    "vk.com"
                        | "vk.ru"
                        | "vkvideo.ru"
                        | "vkvideo.com"
                        | "vkvideo.net"
                        | "m.vk.com"
                        | "m.vk.ru"
                )
            )
            && (u.path().starts_with("/video") || u.path().starts_with("/clip"))
    })
}
pub fn music_video(item: &Value) -> Option<CatalogLink> {
    let mut player = val_str(item, "player");
    if !player_url(&player) {
        player = format!(
            "https://vkvideo.ru/video{}_{}",
            val_i64(item, "owner_id")?,
            val_i64(item, "id")?
        );
    }
    let title = val_str(item, "title");
    if title.is_empty() {
        return None;
    }
    let dur = val_i64(item, "duration").unwrap_or(0);
    Some(CatalogLink {
        title,
        subtitle: if dur > 0 {
            format!("Клип · {}:{:02}", dur / 60, dur % 60)
        } else {
            String::new()
        },
        image: pick_photo(&item["image"]).or_else(|| pick_photo(&item["first_frame"])),
        destination: format!("video:{player}"),
    })
}

pub fn unknown_title(name: &str) -> bool {
    let s = name.trim();
    s.is_empty()
        || s.eq_ignore_ascii_case("unnamed")
        || s.eq_ignore_ascii_case("untitled")
        || matches!(s, "Плейлист" | "Альбом")
}
pub fn release_title(v: &Value) -> String {
    [
        val_str(v, "title"),
        val_str(&v["album"], "title"),
        val_str(v, "name"),
    ]
    .into_iter()
    .find(|t| !unknown_title(t))
    .map(|s| html_escape::decode_html_entities(s.trim()).into_owned())
    .unwrap_or_default()
}
#[test]
fn nested_titles() {
    assert_eq!(
        release_title(&serde_json::json!({"title":"unnamed","album":{"title":"A &amp; B"}})),
        "A & B"
    );
    assert_eq!(release_title(&serde_json::json!({"title":" UNNAMED "})), "");
}

#[cfg(test)]
mod routes_test {
    use super::catalog_route;
    #[test]
    fn native_catalog_links_are_scoped_to_vk() {
        assert_eq!(
            catalog_route("https://vk.ru/audio-12_34").as_deref(),
            Some("audio:-12_34")
        );
        for url in [
            "https://vk.ru/podcast-22_41",
            "https://vk.com/music/kids",
            "https://vk.ru/audiobook-1_2",
        ] {
            assert_eq!(catalog_route(url), Some(format!("catalog:{url}")));
        }
        assert!(catalog_route("https://vk.ru.example.org/music/kids").is_none());
        assert!(catalog_route("https://vk.ru/feed").is_none());
    }
}
