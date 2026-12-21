//! Application backend: async runtime, account session, VK sync and native playback bridge.

use crate::accounts::{
    AccountSecret, AccountStore, account_data_dir, data_dir, now_ts, read_secret, store_secret,
};
use crate::audio::{EngineState, MediaCommand, NativeAudioEngine, TrackMeta};
use crate::diagnostics::{self, Event as Diagnostic};
use crate::model::{Catalog, TrackSource};
use crate::playback::PlaybackState;
use crate::vk::{
    AuthApi, VkAudio, VkClient, VkError, VkFeed, VkLyrics, VkMusic, VkPlaylist, VkProfile,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};

pub struct Session {
    pub account_id: i64,
    pub profile: Option<VkProfile>,
    pub music: VkMusic,
    pub client: VkClient,
}

#[derive(Debug)]
pub enum BackendEvent {
    MixSettings {
        generation: u64,
        result: Result<serde_json::Value, String>,
    },
    Section {
        generation: u64,
        id: String,
        append: bool,
        result: Result<VkFeed, String>,
    },
    Profile {
        account_id: i64,
        generation: u64,
        result: Result<VkProfile, String>,
    },
    SessionExpired {
        account_id: i64,
        generation: u64,
        message: String,
    },
    TracksPage {
        account_id: i64,
        generation: u64,
        offset: usize,
        total: usize,
        audios: Vec<VkAudio>,
        error: Option<String>,
    },
    Playlists {
        account_id: i64,
        generation: u64,
        playlists: Vec<VkPlaylist>,
        error: Option<String>,
    },
    Playlist {
        account_id: i64,
        generation: u64,
        index: usize,
        playlist: Option<VkPlaylist>,
        audios: Vec<VkAudio>,
        total: usize,
        error: Option<String>,
    },
    Search {
        account_id: i64,
        generation: u64,
        seq: u64,
        query: String,
        result: Result<VkFeed, String>,
    },
    Lyrics {
        account_id: i64,
        generation: u64,
        track_id: usize,
        lyrics: Option<VkLyrics>,
    },
    Home {
        account_id: i64,
        generation: u64,
        feed: VkFeed,
        error: Option<String>,
    },
    MixLoaded {
        account_id: i64,
        generation: u64,
        request_id: u64,
        append: bool,
        source: String,
        audios: Vec<VkAudio>,
        error: Option<String>,
    },
    ActionDone {
        account_id: i64,
        generation: u64,
        ok: bool,
        message: String,
    },
    PlaylistSynced {
        account_id: i64,
        generation: u64,
    },
    LibraryChanged {
        account_id: i64,
        generation: u64,
        id: usize,
        result: Result<Option<VkAudio>, String>,
    },
    DownloadDone {
        account_id: i64,
        generation: u64,
        track_id: usize,
        result: Result<String, String>,
    },
    ArtistData {
        account_id: i64,
        generation: u64,
        artist_index: usize,
        feed: VkFeed,
        error: Option<String>,
    },
    AlbumTracks {
        account_id: i64,
        generation: u64,
        album_index: usize,
        audios: Vec<VkAudio>,
        error: Option<String>,
    },
    Recording {
        generation: u64,
        key: String,
        recording: String,
    },
    StreamResolved {
        generation: u64,
        track_id: usize,
        result: Result<ResolvedStream, String>,
    },
}

#[derive(Clone, Debug)]
pub struct ResolvedStream {
    pub url: String,
    pub stream_type: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackTick {
    None,
    Ended,
    Failed(String),
}

struct Mp3Retry {
    client: reqwest::Client,
    started: std::time::Instant,
    url: String,
    meta: TrackMeta,
    opened: u64,
    task: Option<tokio::task::JoinHandle<()>>,
    result: Option<Receiver<Option<Vec<u8>>>>,
}

impl Drop for Mp3Retry {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

async fn fetch_mp3(client: reqwest::Client, url: String, play: u64) -> Option<Vec<u8>> {
    const LIMIT: usize = 48 * 1024 * 1024;
    let log = |http, bytes, result| {
        diagnostics::record(Diagnostic::MediaHttp {
            play,
            http,
            bytes,
            result,
        })
    };
    let mut response = match client
        .get(url)
        .header(reqwest::header::USER_AGENT, crate::vk::USER_AGENT)
        .timeout(std::time::Duration::from_secs(22))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            log(
                0,
                0,
                if e.is_timeout() {
                    "timeout"
                } else if e.is_connect() {
                    "connect_failed"
                } else {
                    "request_failed"
                },
            );
            return None;
        }
    };
    let code = response.status().as_u16();
    if code != 200 {
        log(code, 0, "unexpected_status");
        return None;
    }
    log(code, 0, "headers_received");
    let mut data = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if chunk.len() <= LIMIT - data.len() => data.extend_from_slice(&chunk),
            Ok(None) => break,
            Ok(Some(_)) => {
                log(code, data.len(), "too_large");
                return None;
            }
            Err(e) => {
                log(
                    code,
                    data.len(),
                    if e.is_timeout() {
                        "body_timeout"
                    } else {
                        "body_failed"
                    },
                );
                return None;
            }
        }
    }
    if !data.starts_with(b"ID3") && !matches!(data.as_slice(), [0xff,b,..] if b & 0xe0 == 0xe0) {
        log(code, data.len(), "invalid_mp3");
        return None;
    }
    log(code, data.len(), "mp3_received");
    Some(data)
}

pub struct Backend {
    mp3_retry: Option<Mp3Retry>,
    pub rt: tokio::runtime::Runtime,
    tx: Sender<BackendEvent>,
    pub rx: Receiver<BackendEvent>,
    pub store: AccountStore,
    pub auth: AuthApi,
    pub engine: NativeAudioEngine,
    pub session: Option<Arc<Session>>,
    generation: Arc<AtomicU64>,
    pub gen_id: u64,
    pub demo: bool,
    // playback bridge
    pub desired_playing: bool,
    load_gen: u64,
    loaded_track: Option<usize>,
    pending: Option<(u64, usize, TrackMeta)>,
    seen_ended: u64,
    seen_failed: u64,
    seen_opened: u64,
    last_volume: f32,
    last_muted: bool,
    track_error: Option<String>,
    pub search_seq: u64,
    pub synced_tracks: usize,
    pub tracks_total: usize,
    pub home_loaded: bool,
    pending_seek: Option<f64>,
    resume_pos: f64,
}

impl Backend {
    pub fn new(demo: bool) -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(3)
            .thread_name("wavely-net")
            .enable_all()
            .build()
            .expect("tokio runtime");
        let (tx, rx) = std::sync::mpsc::channel();
        let store = AccountStore::load();
        let auth = AuthApi::new(store.device_id.clone());
        let engine = NativeAudioEngine::start();
        Self {
            rt,
            tx,
            rx,
            store,
            auth,
            engine,
            session: None,
            generation: Arc::new(AtomicU64::new(1)),
            gen_id: 0,
            demo,
            desired_playing: false,
            load_gen: 0,
            loaded_track: None,
            mp3_retry: None,
            pending: None,
            seen_ended: 0,
            seen_failed: 0,
            seen_opened: 0,
            last_volume: -1.0,
            last_muted: false,
            track_error: None,
            search_seq: 0,
            synced_tracks: 0,
            tracks_total: 0,
            home_loaded: false,
            pending_seek: None,
            resume_pos: 0.0,
        }
    }

    /// Remembers a playback position to resume after the next source is opened.
    pub fn set_resume(&mut self, pos: f64) {
        self.resume_pos = if pos.is_finite() { pos.max(0.0) } else { 0.0 };
    }

    pub fn handle(&self) -> tokio::runtime::Handle {
        self.rt.handle().clone()
    }

    pub fn send(&self, ev: BackendEvent) {
        let _ = self.tx.send(ev);
    }

    fn generation_token(&self) -> (u64, Arc<AtomicU64>) {
        (self.gen_id, self.generation.clone())
    }

    /// Activates an account by id. Fails when no protected session is present.
    pub fn activate(&mut self, account_id: i64) -> Result<(), String> {
        let Some(secret) = read_secret(account_id).filter(|s| !s.access_token.is_empty()) else {
            return Err("Сессия не найдена. Войдите в аккаунт повторно".into());
        };
        let Some(info) = self.store.get(account_id).cloned() else {
            return Err("Аккаунт не найден".into());
        };
        self.store.set_active(account_id);
        self.store.touch(account_id);
        let _ = self.store.save();
        let client = VkClient::new(secret.access_token, self.store.device_id.clone()).with_session(
            account_id,
            secret.exchange_token,
            secret.expires_at,
        );
        let music = VkMusic::new(client.clone(), account_id);
        let profile = VkProfile {
            id: account_id,
            first_name: info.first_name.clone(),
            last_name: info.last_name.clone(),
            screen_name: info.screen_name.clone(),
            photo: info.photo.clone(),
        };
        self.gen_id += 1;
        let g = self.gen_id;
        self.generation.store(g.max(1), Ordering::Release);
        let active = Arc::new(Session {
            account_id,
            profile: Some(profile),
            music,
            client,
        });
        // A temporary outage at startup or after rotation must not leave the
        // session without a renewal key until the next restart. No VK request
        // is made while the key exists and access is not nearing expiry.
        let weak = Arc::downgrade(&active);
        self.session = Some(active);
        self.rt.spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                let Some(session) = weak.upgrade() else { break };
                session.client.prepare_session().await;
            }
        });
        self.stop_playback();
        self.search_seq = 0;
        self.synced_tracks = 0;
        self.tracks_total = 0;
        self.home_loaded = false;
        Ok(())
    }

    pub fn deactivate(&mut self) {
        self.gen_id += 1;
        self.generation.store(self.gen_id, Ordering::Release);
        self.session = None;
        self.stop_playback();
    }

    pub fn stop_playback(&mut self) {
        self.desired_playing = false;
        self.pending = None;
        self.loaded_track = None;
        self.resume_pos = 0.;
        self.mp3_retry = None;
        self.pending_seek = None;
        self.load_gen += 1;
        self.track_error = None;
        self.engine.stop();
    }

    pub fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.rt.spawn(fut);
    }

    // ------------------------------------------------------------------
    // Account data loading
    // ------------------------------------------------------------------

    /// Starts background synchronization after an account becomes active.
    pub fn start_sync(&self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        let profile = session.profile.clone();
        // Profile refresh
        let auth = self.auth.clone();
        let tok = token.clone();
        let tx2 = tx.clone();
        self.rt.spawn(async move {
            session.client.prepare_session().await;
            let result = auth.profile_with(&session.client, Some(account_id)).await;
            if tok.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok(profile) => {
                    let _ = tx2.send(BackendEvent::Profile {
                        account_id,
                        generation: gen_id,
                        result: Ok(profile),
                    });
                }
                Err(e) => {
                    let expired = e.is_expired();
                    let message = e.user_message();
                    let _ = tx2.send(BackendEvent::Profile {
                        account_id,
                        generation: gen_id,
                        result: Err(message.clone()),
                    });
                    if expired {
                        let _ = tx2.send(BackendEvent::SessionExpired {
                            account_id,
                            generation: gen_id,
                            message,
                        });
                    }
                }
            }
        });
        // First page of tracks
        self.load_tracks_page(0, 80);
        // Playlists
        self.load_playlists();
        // Home catalog
        self.load_home();
        let _ = profile;
    }

    pub fn load_tracks_page(&self, offset: usize, count: usize) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session.music.my_tracks(account_id, offset, count).await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok((audios, total)) => {
                    diagnostics::record(Diagnostic::Library {
                        offset,
                        received: audios.len(),
                        total,
                    });
                    let _ = tx.send(BackendEvent::TracksPage {
                        account_id,
                        generation: gen_id,
                        offset,
                        total,
                        audios,
                        error: None,
                    });
                }
                Err(e) => {
                    if e.is_expired() {
                        let _ = tx.send(BackendEvent::SessionExpired {
                            account_id,
                            generation: gen_id,
                            message: e.user_message(),
                        });
                    }
                    let _ = tx.send(BackendEvent::TracksPage {
                        account_id,
                        generation: gen_id,
                        offset,
                        total: 0,
                        audios: Vec::new(),
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    pub fn load_playlists(&self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session.music.playlists(account_id).await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok(playlists) => {
                    let _ = tx.send(BackendEvent::Playlists {
                        account_id,
                        generation: gen_id,
                        playlists,
                        error: None,
                    });
                }
                Err(e) => {
                    if e.is_expired() {
                        let _ = tx.send(BackendEvent::SessionExpired {
                            account_id,
                            generation: gen_id,
                            message: e.user_message(),
                        });
                    }
                    let _ = tx.send(BackendEvent::Playlists {
                        account_id,
                        generation: gen_id,
                        playlists: Vec::new(),
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    pub fn load_playlist(
        &self,
        index: usize,
        owner_id: i64,
        playlist_id: i64,
        access_key: String,
        offset: usize,
        count: usize,
    ) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session
                .music
                .playlist(owner_id, playlist_id, &access_key, offset, count)
                .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok((playlist, audios, total)) => {
                    let _ = tx.send(BackendEvent::Playlist {
                        account_id,
                        generation: gen_id,
                        index,
                        playlist: Some(playlist),
                        audios,
                        total,
                        error: None,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BackendEvent::Playlist {
                        account_id,
                        generation: gen_id,
                        index,
                        playlist: None,
                        audios: Vec::new(),
                        total: 0,
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    pub fn mix_settings(&self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (generation, token) = self.generation_token();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let result = session
                .music
                .mix_settings("common")
                .await
                .map_err(|e| e.user_message());
            if token.load(Ordering::Acquire) == generation {
                let _ = tx.send(BackendEvent::MixSettings { generation, result });
            }
        });
    }
    pub fn section(&self, id: String, cursor: Option<String>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (generation, token) = self.generation_token();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let result = session
                .music
                .browse_section(&id, cursor.as_deref())
                .await
                .map_err(|e| e.user_message());
            if token.load(Ordering::Acquire) == generation {
                let _ = tx.send(BackendEvent::Section {
                    generation,
                    id,
                    append: cursor.is_some(),
                    result,
                });
            }
        });
    }
    pub fn load_home(&self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = async {
                let cat_feed = session.music.audio_catalog(None, None).await?;
                let section_id = cat_feed
                    .default_section
                    .clone()
                    .or_else(|| cat_feed.sections.first().map(|s| s.id.clone()));
                match section_id {
                    Some(id) => match session.music.section(&id, None).await {
                        Ok(mut feed) => {
                            feed.merge_from(cat_feed);
                            Ok(feed)
                        }
                        Err(_) if !cat_feed.blocks.is_empty() => Ok(cat_feed),
                        Err(e) => Err(e),
                    },
                    None if !cat_feed.blocks.is_empty() || !cat_feed.audios.is_empty() => {
                        Ok(cat_feed)
                    }
                    None => Err(VkError::Parse("VK не вернул разделы каталога".into())),
                }
            }
            .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok(feed) => {
                    let _ = tx.send(BackendEvent::Home {
                        account_id,
                        generation: gen_id,
                        feed,
                        error: None,
                    });
                }
                Err(e) => {
                    if e.is_expired() {
                        let _ = tx.send(BackendEvent::SessionExpired {
                            account_id,
                            generation: gen_id,
                            message: e.user_message(),
                        });
                    }
                    let _ = tx.send(BackendEvent::Home {
                        account_id,
                        generation: gen_id,
                        feed: VkFeed::default(),
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    /// Starts a debounced global search. Stale responses are filtered by sequence and generation.
    pub fn search(&mut self, query: String) -> u64 {
        self.search_seq += 1;
        let seq = self.search_seq;
        let Some(session) = self.session.clone() else {
            return seq;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let mut result = session.music.search(&query, None).await;
            if let Ok(feed) = &mut result {
                if let Some(id) = feed.default_section.clone()
                    && let Ok(all) = session.music.section(&id, None).await
                {
                    feed.merge_from(all);
                }
                let links = feed.sections.clone();
                for tab in links
                    .iter()
                    .filter(|s| {
                        let v = format!("{} {}", s.title, s.url).to_lowercase();
                        v.contains("артист") || v.contains("исполнит") || v.contains("artist")
                    })
                    .take(1)
                {
                    if let Ok(extra) = session.music.section(&tab.id, None).await {
                        feed.merge_from(extra)
                    }
                }
            }
            // If the catalog search returned nothing usable, try the classic audio search.
            if let Ok(feed) = &result {
                let empty =
                    feed.audios.is_empty() && feed.artists.is_empty() && feed.playlists.is_empty();
                if empty {
                    match session.music.audio_search(&query, 0, 40).await {
                        Ok(audios) if !audios.is_empty() => {
                            result = Ok(VkFeed {
                                audios,
                                ..Default::default()
                            });
                        }
                        _ => {}
                    }
                }
            }
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let _ = tx.send(BackendEvent::Search {
                account_id,
                generation: gen_id,
                seq,
                query,
                result: result.map_err(|e| e.user_message()),
            });
        });
        seq
    }

    pub fn load_lyrics(&self, track_id: usize, key: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let lyrics = session.music.lyrics(&key).await.ok().flatten();
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let _ = tx.send(BackendEvent::Lyrics {
                account_id,
                generation: gen_id,
                track_id,
                lyrics,
            });
        });
    }

    /// Loads the real VK artist page (`catalog.getAudioArtist`).
    pub fn load_artist_data(&self, artist_index: usize, artist_id: String, name: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session.music.artist_page(&artist_id, &name).await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let _ = tx.send(match result {
                Ok(feed) => BackendEvent::ArtistData {
                    account_id,
                    generation: gen_id,
                    artist_index,
                    feed,
                    error: None,
                },
                Err(e) => BackendEvent::ArtistData {
                    account_id,
                    generation: gen_id,
                    artist_index,
                    feed: VkFeed::default(),
                    error: Some(e.user_message()),
                },
            });
        });
    }

    /// Loads the tracks of a VK album (`audio.get` with `album_id`).
    pub fn load_album_tracks(
        &self,
        album_index: usize,
        owner_id: i64,
        album_id: i64,
        access_key: Option<String>,
    ) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session
                .music
                .album_tracks(owner_id, album_id, access_key.as_deref(), 0, 500)
                .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let _ = tx.send(match result {
                Ok(audios) => BackendEvent::AlbumTracks {
                    account_id,
                    generation: gen_id,
                    album_index,
                    audios,
                    error: None,
                },
                Err(e) => BackendEvent::AlbumTracks {
                    account_id,
                    generation: gen_id,
                    album_index,
                    audios: Vec::new(),
                    error: Some(e.user_message()),
                },
            });
        });
    }

    /// Loads a real VK mix (`audio.getStreamMixAudios`) or VK recommendations for a track.
    pub fn load_mix(
        &self,
        request_id: u64,
        source: String,
        target_key: Option<String>,
        mix_id: Option<String>,
        append: bool,
        known: std::collections::BTreeSet<String>,
        options: Option<String>,
    ) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let mut parsed =
                options.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
            let genres: Vec<i64> = parsed
                .as_mut()
                .and_then(|v| v.as_object_mut()?.remove("wavely_genres"))
                .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|s| s.parse().ok())
                .collect();
            let options = parsed
                .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
                .map(|v| v.to_string());
            let mut attempts = 0;
            let result = loop {
                if token.load(Ordering::Acquire) != gen_id {
                    return;
                }
                let res = session
                    .music
                    .stream_mix_audios(
                        mix_id.as_deref().unwrap_or("common"),
                        options.as_deref(),
                        target_key.as_deref(),
                    )
                    .await;
                match res {
                    Ok(mut rows) => {
                        rows.retain(|a| !known.contains(&a.key()));
                        if !genres.is_empty() {
                            let wanted = |t: &crate::vk::VkAudio| {
                                t.genre_id.is_some_and(|i| genres.contains(&i))
                            };
                            if !rows.iter().any(wanted) {
                                let i = genres[request_id as usize % genres.len()];
                                if let Ok(popular) =
                                    session.music.popular(Some(i), known.len() / 5, 12).await
                                {
                                    let mut keys = rows
                                        .iter()
                                        .map(|a| a.key())
                                        .collect::<std::collections::BTreeSet<_>>();
                                    rows.splice(
                                        0..0,
                                        popular
                                            .into_iter()
                                            .filter(|a| {
                                                !known.contains(&a.key()) && keys.insert(a.key())
                                            })
                                            .take(3),
                                    );
                                }
                            } else {
                                rows.sort_by_key(|t| !wanted(t));
                            }
                        }
                        if !rows.is_empty() || attempts >= 3 {
                            break Ok(rows);
                        }
                        attempts += 1;
                        tokio::time::sleep(std::time::Duration::from_millis(450 * attempts)).await;
                    }
                    Err(e) => break Err(e),
                }
            };
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            match result {
                Ok(audios) if !audios.is_empty() => {
                    let _ = tx.send(BackendEvent::MixLoaded {
                        account_id,
                        generation: gen_id,
                        request_id,
                        append,
                        source,
                        audios,
                        error: None,
                    });
                }
                Ok(_) => {
                    let _ = tx.send(BackendEvent::MixLoaded {
                        account_id,
                        generation: gen_id,
                        request_id,
                        append,
                        source,
                        audios: Vec::new(),
                        error: Some("Микс пока пуст. Попробуйте позже".into()),
                    });
                }
                Err(e) if e.is_expired() => {
                    let _ = tx.send(BackendEvent::SessionExpired {
                        account_id,
                        generation: gen_id,
                        message: e.user_message(),
                    });
                }
                Err(e) => {
                    let _ = tx.send(BackendEvent::MixLoaded {
                        account_id,
                        generation: gen_id,
                        request_id,
                        append,
                        source,
                        audios: Vec::new(),
                        error: Some(e.user_message()),
                    });
                }
            }
        });
    }

    // ------------------------------------------------------------------
    // Library / playlist mutations
    // ------------------------------------------------------------------

    fn action_result(&self, result: Result<(), VkError>, ok_message: &str) -> BackendEvent {
        let account_id = self.session.as_ref().map(|s| s.account_id).unwrap_or(0);
        match result {
            Ok(()) => BackendEvent::ActionDone {
                account_id,
                generation: self.gen_id,
                ok: true,
                message: ok_message.to_string(),
            },
            Err(e) => {
                if e.is_expired() {
                    BackendEvent::SessionExpired {
                        account_id,
                        generation: self.gen_id,
                        message: e.user_message(),
                    }
                } else {
                    BackendEvent::ActionDone {
                        account_id,
                        generation: self.gen_id,
                        ok: false,
                        message: e.user_message(),
                    }
                }
            }
        }
    }

    // One bounded, read-only migration for recordings in pre-0.4.1 history.
    pub fn upgrade_history(&self, keys: Vec<String>) {
        if keys.is_empty() {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let (generation, token) = self.generation_token();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(rows) = session.music.audio_by_id(&keys).await {
                for audio in rows {
                    if token.load(Ordering::Acquire) != generation {
                        return;
                    }
                    if !audio.recording.is_empty() {
                        let _ = tx.send(BackendEvent::Recording {
                            generation,
                            key: audio.key(),
                            recording: audio.recording,
                        });
                    }
                }
            }
        });
    }

    pub fn library_change(&self, id: usize, audio: VkAudio, add: bool) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (generation, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let api = &session.music;
            let result = if add {
                match api.add_audio(&audio).await {
                    Ok(new_id) => {
                        // The saved copy can have a new owner and audio id.
                        // audio.get may still be serving an older first page.
                        let mut fresh = None;
                        if let Some(new_id) = new_id {
                            let key = format!("{account_id}_{new_id}");
                            fresh = api.audio_by_id(&[key]).await.ok().and_then(|rows| {
                                rows.into_iter().find(|row| {
                                    row.owner_id == account_id
                                        && row.id == new_id
                                        && audio.matches_copy(row)
                                })
                            });
                        }
                        if fresh.is_none() {
                            for delay in [0, 650, 1400] {
                                if delay > 0 {
                                    tokio::time::sleep(std::time::Duration::from_millis(delay))
                                        .await;
                                }
                                if let Ok((rows, _)) = api.my_tracks(account_id, 0, 50).await {
                                    fresh = rows.into_iter().find(|row| {
                                        row.owner_id == account_id
                                            && (Some(row.id) == new_id && audio.matches_copy(row)
                                                || !audio.recording.is_empty()
                                                    && audio.recording == row.recording)
                                    });
                                }
                                if fresh.is_some() {
                                    break;
                                }
                            }
                        }
                        Ok(fresh)
                    }
                    Err(e) => Err(e),
                }
            } else {
                api.delete_audio(audio.owner_id, audio.id)
                    .await
                    .map(|_| None)
            };
            if token.load(Ordering::Acquire) != generation {
                return;
            }
            if let Err(e) = &result
                && e.is_expired()
            {
                let _ = tx.send(BackendEvent::SessionExpired {
                    account_id,
                    generation,
                    message: e.user_message(),
                });
            }
            let _ = tx.send(BackendEvent::LibraryChanged {
                account_id,
                generation,
                id,
                result: result.map_err(|e| e.user_message()),
            });
        });
    }

    pub fn reaction(&self, audio: VkAudio, dislike: bool, on: bool) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result: Result<(), VkError> = if dislike {
                if on {
                    session.music.add_dislike(&audio).await.map(|_| ())
                } else {
                    session.music.remove_dislike(&audio).await.map(|_| ())
                }
            } else if on {
                session.music.add_like(&audio).await
            } else {
                session.music.remove_like(&audio).await
            };
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let ev = match result {
                Ok(()) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: true,
                    message: if dislike {
                        if on {
                            "Больше не будем рекомендовать этот трек".into()
                        } else {
                            "Трек возвращён в рекомендации".into()
                        }
                    } else if on {
                        "Добавлено в избранное VK".into()
                    } else {
                        "Убрано из избранного VK".into()
                    },
                },
                Err(e) if e.is_expired() => BackendEvent::SessionExpired {
                    account_id,
                    generation: gen_id,
                    message: e.user_message(),
                },
                Err(e) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: false,
                    message: e.user_message(),
                },
            };
            let _ = tx.send(ev);
        });
    }

    pub fn create_playlist(&self, title: String, description: String, audio_ids: Vec<String>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session
                .music
                .create_playlist(account_id, &title, &description, &audio_ids)
                .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let ev = match result {
                Ok(_) => BackendEvent::PlaylistSynced {
                    account_id,
                    generation: gen_id,
                },
                Err(e) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: false,
                    message: e.user_message(),
                },
            };
            let _ = tx.send(ev);
        });
    }

    pub fn edit_playlist(
        &self,
        playlist_id: i64,
        owner_id: i64,
        title: String,
        description: String,
        audio_ids: Vec<String>,
    ) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session
                .music
                .edit_playlist(owner_id, playlist_id, &title, &description, &audio_ids)
                .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let ev = match result {
                Ok(()) => BackendEvent::PlaylistSynced {
                    account_id,
                    generation: gen_id,
                },
                Err(e) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: false,
                    message: e.user_message(),
                },
            };
            let _ = tx.send(ev);
        });
    }

    pub fn delete_playlist(&self, owner_id: i64, playlist_id: i64) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session.music.delete_playlist(owner_id, playlist_id).await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let ev = match result {
                Ok(()) => BackendEvent::PlaylistSynced {
                    account_id,
                    generation: gen_id,
                },
                Err(e) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: false,
                    message: e.user_message(),
                },
            };
            let _ = tx.send(ev);
        });
    }

    pub fn follow_playlist(&self, owner_id: i64, playlist_id: i64, access_key: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = session
                .music
                .follow_playlist(owner_id, playlist_id, &access_key)
                .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let ev = match result {
                Ok(()) => BackendEvent::PlaylistSynced {
                    account_id,
                    generation: gen_id,
                },
                Err(e) => BackendEvent::ActionDone {
                    account_id,
                    generation: gen_id,
                    ok: false,
                    message: e.user_message(),
                },
            };
            let _ = tx.send(ev);
        });
    }

    // ------------------------------------------------------------------
    // Offline audio cache (real file download without FFmpeg)
    // ------------------------------------------------------------------

    /// Downloads the direct audio stream into the local offline cache.
    pub fn offline_download(&self, track_id: usize, audio: VkAudio) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let (gen_id, token) = self.generation_token();
        let tx = self.tx.clone();
        let account_id = session.account_id;
        self.rt.spawn(async move {
            let result = async {
                let mut stream = audio.best_stream();
                if stream.is_none() {
                    match session.music.audio_by_id(&[audio.key()]).await {
                        Ok(list) => stream = list.into_iter().next().and_then(|a| a.best_stream()),
                        Err(e) => return Err(e.user_message()),
                    }
                }
                let (kind, url) = stream.ok_or_else(|| "Эта композиция недоступна".to_string())?;
                let ext = match kind.as_str() {
                    "flac" => "flac",
                    "aac" => "m4a",
                    _ => "mp3",
                };
                let dir = data_dir().join("cache").join("audio");
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = dir.join(format!("{}_{}.{}", audio.owner_id, audio.id, ext));
                let resp = session
                    .client
                    .http()
                    .get(&url)
                    .header(reqwest::header::USER_AGENT, crate::vk::USER_AGENT)
                    .send()
                    .await
                    .map_err(|_| "Нет подключения к интернету".to_string())?;
                if !resp.status().is_success() {
                    return Err("Не удалось загрузить композицию".to_string());
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|_| "Не удалось загрузить композицию".to_string())?;
                if bytes.is_empty() || bytes.len() > 300 * 1024 * 1024 {
                    return Err("Не удалось загрузить композицию".to_string());
                }
                let tmp = path.with_extension(format!("{ext}.tmp"));
                std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
                Ok(path.to_string_lossy().to_string())
            }
            .await;
            if token.load(Ordering::Acquire) != gen_id {
                return;
            }
            let _ = tx.send(BackendEvent::DownloadDone {
                account_id,
                generation: gen_id,
                track_id,
                result,
            });
        });
    }

    /// Finds a previously cached offline audio file for a track.
    pub fn cached_audio_file(owner_id: i64, audio_id: i64) -> Option<std::path::PathBuf> {
        let dir = data_dir().join("cache").join("audio");
        let prefix = format!("{owner_id}_{audio_id}.");
        let entries = std::fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) && !name.ends_with(".tmp") {
                let path = entry.path();
                if path.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                    return Some(path);
                }
            }
        }
        None
    }

    pub fn remove_cached_audio(owner_id: i64, audio_id: i64) {
        let dir = data_dir().join("cache").join("audio");
        let prefix = format!("{owner_id}_{audio_id}.");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&prefix) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Native playback bridge
    // ------------------------------------------------------------------

    fn spawn_resolve(
        &mut self,
        gen_id: u64,
        track_id: usize,
        source: &TrackSource,
        meta: TrackMeta,
    ) {
        let Some(session) = self.session.clone() else {
            diagnostics::audio(gen_id, "no_session");
            self.track_error = Some("Требуется вход в аккаунт VK".into());
            self.engine.fail("Требуется вход в аккаунт VK");
            return;
        };
        let key = source.key.clone();
        let url = source.url.clone();
        let owner_id = source.owner_id;
        let audio_id = source.audio_id;
        let tx = self.tx.clone();
        let token = self.generation.clone();
        let account_gen = self.generation.load(Ordering::Acquire);
        if token.load(Ordering::Acquire) != account_gen {
            return;
        }
        self.pending = Some((gen_id, track_id, meta));
        self.rt.spawn(async move {
            // Offline-cached files play without any network access.
            if let Some(path) = Backend::cached_audio_file(owner_id, audio_id) {
                let url = url::Url::from_file_path(&path)
                    .map(|u| u.to_string())
                    .unwrap_or_else(|_| path.to_string_lossy().to_string());
                let _ = tx.send(BackendEvent::StreamResolved {
                    generation: gen_id,
                    track_id,
                    result: Ok(ResolvedStream {
                        url,
                        stream_type: "local".into(),
                    }),
                });
                return;
            }
            let mut resolved: Option<ResolvedStream> = None;
            let mut err_msg: Option<String> = None;
            if !key.is_empty() && owner_id != 0 {
                diagnostics::audio(gen_id, "request_stream");
                match session.music.audio_by_id(std::slice::from_ref(&key)).await {
                    Ok(list) => {
                        if let Some(a) = list.into_iter().find(|a| a.key() == key) {
                            if !a.recording.is_empty() {
                                let _ = tx.send(BackendEvent::Recording {
                                    generation: account_gen,
                                    key: key.clone(),
                                    recording: a.recording.clone(),
                                });
                            }
                            if let Some((t, u)) = a.best_stream() {
                                resolved = Some(ResolvedStream {
                                    url: u,
                                    stream_type: t,
                                });
                            } else {
                                diagnostics::audio(
                                    gen_id,
                                    if a.streams.is_empty() {
                                        "no_stream_url"
                                    } else {
                                        "unsupported_formats"
                                    },
                                );
                                err_msg = Some("Эта композиция недоступна".into());
                            }
                        } else {
                            diagnostics::audio(gen_id, "no_matching_row");
                        }
                    }
                    Err(e) => {
                        diagnostics::audio(gen_id, "stream_request_failed");
                        if e.is_expired() {
                            if token.load(Ordering::Acquire) == account_gen {
                                let _ = tx.send(BackendEvent::SessionExpired {
                                    account_id: session.account_id,
                                    generation: account_gen,
                                    message: e.user_message(),
                                });
                            }
                            err_msg = Some(e.user_message());
                        } else if url.is_none() {
                            err_msg = Some(e.user_message());
                        }
                    }
                }
            }
            if resolved.is_none() && err_msg.is_none() {
                if let Some(u) = url.clone() {
                    resolved = Some(ResolvedStream {
                        url: u,
                        stream_type: "fallback".into(),
                    });
                } else {
                    err_msg = Some("Эта композиция недоступна".into());
                }
            }
            if token.load(Ordering::Acquire) != account_gen {
                return;
            }
            let _ = tx.send(BackendEvent::StreamResolved {
                generation: gen_id,
                track_id,
                result: resolved.ok_or_else(|| {
                    err_msg.unwrap_or_else(|| "Не удалось загрузить композицию".into())
                }),
            });
        });
    }

    /// Loads (or reloads) the current track of the queue using a stable VK source.
    pub fn load_current(&mut self, id: usize, cat: &Catalog) {
        let Some(track) = cat.tracks.get(id) else {
            diagnostics::audio(self.load_gen + 1, "missing_track");
            self.track_error = Some("Трек не найден".into());
            return;
        };
        let Some(source) = track.source.clone() else {
            diagnostics::audio(self.load_gen + 1, "missing_source");
            self.track_error = Some("Этот трек недоступен для воспроизведения".into());
            return;
        };
        self.load_gen += 1;
        let gen_id = self.load_gen;
        diagnostics::audio(gen_id, "selected");
        self.loaded_track = Some(id);
        self.mp3_retry = None;
        self.pending_seek = None;
        self.desired_playing = true;
        self.pending = None;
        self.track_error = None;
        self.engine.pause();
        self.engine
            .mark_resolving(gen_id, id, (track.length as i64) * 1000);
        let meta = TrackMeta {
            title: track.title.clone(),
            artist: cat.artist(id).to_string(),
            album: cat
                .albums
                .get(track.album)
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            cover_url: source.cover_url.clone(),
            duration_ms: (track.length as i64) * 1000,
        };
        self.spawn_resolve(gen_id, id, &source, meta);
    }

    pub fn handle_stream_resolved(
        &mut self,
        generation: u64,
        track_id: usize,
        result: Result<ResolvedStream, String>,
    ) {
        if generation != self.load_gen {
            diagnostics::audio(generation, "superseded");
            return;
        }
        match result {
            Ok(stream) => {
                if let Some((g, id, meta)) = self.pending.take() {
                    if g != generation || id != track_id {
                        return;
                    }
                    diagnostics::record(diagnostics::source(
                        generation,
                        &stream.stream_type,
                        &stream.url,
                    ));
                    if stream.stream_type == "mp3"
                        && stream.url.starts_with("https://")
                        && let Some(session) = &self.session
                    {
                        self.mp3_retry = Some(Mp3Retry {
                            client: session.client.http().clone(),
                            started: std::time::Instant::now(),
                            url: stream.url.clone(),
                            meta: meta.clone(),
                            opened: self.engine.status.opened_seq(),
                            task: None,
                            result: None,
                        });
                    }
                    self.engine.load(generation, track_id, stream.url, meta);
                    if self.resume_pos > 0.5 {
                        self.pending_seek = Some(self.resume_pos);
                    }
                    self.resume_pos = 0.0;
                    // `engine.pause()` was issued while resolving; start playback now if still desired.
                    if self.desired_playing {
                        self.engine.play();
                    }
                }
            }
            Err(msg) => {
                diagnostics::audio(generation, "resolve_failed");
                self.pending = None;
                self.desired_playing = false;
                self.track_error = Some(msg.clone());
                self.engine.fail(&msg);
            }
        }
    }

    pub fn toggle_play(&mut self, play: &mut PlaybackState, cat: &Catalog) {
        let id = play.id();
        if id == 0 {
            diagnostics::audio(self.load_gen, "empty_queue");
            return;
        }
        // A restored queue or the first library page selects a track before
        // Windows has a source. Play() alone cannot start that track.
        if self.loaded_track != Some(id) {
            diagnostics::audio(self.load_gen + 1, "load_from_queue");
            self.load_current(id, cat);
            return;
        }
        let state = self.engine.status.state();
        match state {
            EngineState::Playing => {
                self.desired_playing = false;
                self.engine.pause();
                play.playing = false;
            }
            EngineState::Paused => {
                self.desired_playing = true;
                self.engine.play();
            }
            EngineState::Resolving => {
                // The stream URL is still being resolved: only remember the user's intent.
                self.desired_playing = !self.desired_playing;
                if !self.desired_playing {
                    self.engine.pause();
                }
            }
            EngineState::Loading | EngineState::Buffering | EngineState::Seeking => {
                if self.desired_playing {
                    self.desired_playing = false;
                    self.engine.pause();
                } else {
                    self.desired_playing = true;
                    // Resume playback of the source that is already opening.
                    self.engine.play();
                }
            }
            EngineState::Idle | EngineState::Error => {
                self.set_resume(play.pos as f64);
                self.load_current(id, cat);
            }
            EngineState::Ended => {
                self.set_resume(0.0);
                self.load_current(play.id(), cat);
            }
        }
    }

    pub fn pause(&mut self) {
        self.desired_playing = false;
        self.engine.pause();
    }

    pub fn seek(&mut self, play: &mut PlaybackState, pos: f32) {
        let state = self.engine.status.state();
        if matches!(
            state,
            EngineState::Playing
                | EngineState::Paused
                | EngineState::Buffering
                | EngineState::Seeking
        ) && self.loaded_track == Some(play.id())
        {
            self.engine.seek(pos as f64);
        } else {
            self.resume_pos = pos.max(0.0) as f64;
        }
        play.pos = pos.max(0.0);
    }

    /// Restarts the current track from the beginning (repeat-one on natural end).
    pub fn restart_current(&mut self) {
        self.desired_playing = true;
        self.engine.seek(0.0);
        self.engine.play();
    }

    // Race a slow Windows URL open against one bounded, cancellable HTTP request.
    // The current track owns the retry. Switching tracks drops its receiver and task.
    fn poll_mp3_retry(&mut self) {
        let Some(retry) = self.mp3_retry.as_mut() else {
            return;
        };
        let status = &self.engine.status;
        if status.generation() != self.load_gen
            || status.opened_seq() != retry.opened
            || status.state() != EngineState::Loading
        {
            self.mp3_retry = None;
            return;
        }
        if retry.started.elapsed() < std::time::Duration::from_secs(3) || !self.desired_playing {
            return;
        }
        let play = self.load_gen;
        if let Some(rx) = &retry.result {
            match rx.try_recv() {
                Ok(Some(bytes)) => {
                    let Some(id) = self.loaded_track else { return };
                    let meta = retry.meta.clone();
                    self.mp3_retry = None;
                    diagnostics::audio(play, "memory_retry");
                    self.engine
                        .open(play, id, crate::audio::AudioSource::Mp3(bytes), meta);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.mp3_retry = None
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => (),
            }
        } else {
            let client = retry.client.clone();
            let url = std::mem::take(&mut retry.url);
            let (tx, rx) = std::sync::mpsc::channel();
            diagnostics::audio(play, "media_request");
            retry.result = Some(rx);
            retry.task = Some(self.rt.spawn(async move {
                let _ = tx.send(fetch_mp3(client, url, play).await);
            }));
        }
    }

    /// Polls the native engine and mirrors its real state into `PlaybackState`.
    pub fn sync_playback(&mut self, play: &mut PlaybackState, cat: &Catalog) -> PlaybackTick {
        if (play.volume - self.last_volume).abs() > 0.004 {
            self.last_volume = play.volume.clamp(0.0, 1.0);
            self.engine.set_volume(self.last_volume);
        }
        if play.muted != self.last_muted {
            self.last_muted = play.muted;
            self.engine.set_muted(self.last_muted);
        }
        self.poll_mp3_retry();
        let status = &self.engine.status;
        // Acquire the completion counter before the state it publishes.
        let ended = status.ended_seq();
        let st = status.state();
        let id = play.id();
        let track_len = cat.tracks.get(id).map(|t| t.length as f32).unwrap_or(0.0);
        play.loading = matches!(
            st,
            EngineState::Resolving
                | EngineState::Loading
                | EngineState::Buffering
                | EngineState::Seeking
        );
        match st {
            EngineState::Playing => {
                play.playing = true;
                play.loading = false;
                play.pos = status.position() as f32;
            }
            EngineState::Paused => {
                play.playing = false;
                if self.loaded_track == Some(id) && self.pending.is_none() {
                    play.pos = status.position() as f32;
                }
            }
            EngineState::Seeking => {
                play.playing = self.desired_playing;
                play.pos = status.position() as f32;
            }
            EngineState::Buffering | EngineState::Loading => {
                play.playing = false;
            }
            EngineState::Resolving => {
                play.playing = false;
                if self.loaded_track == Some(id) {
                    play.pos = 0.0;
                }
            }
            EngineState::Error => {
                play.playing = false;
                play.loading = false;
                play.error = status
                    .error()
                    .or_else(|| self.track_error.clone())
                    .or_else(|| Some("Не удалось загрузить композицию".into()));
            }
            EngineState::Ended | EngineState::Idle => {
                play.playing = false;
            }
        }
        if !matches!(st, EngineState::Error) {
            play.error = self.track_error.clone();
        }
        let dur = status.duration();
        if dur > 0.5 && (st == EngineState::Playing || st == EngineState::Paused) {
            play.duration = dur as f32;
        } else if track_len > 0.0 {
            play.duration = track_len;
        }
        if play.pos > play.duration && play.duration > 0.0 {
            play.pos = play.duration;
        }

        if ended != self.seen_ended {
            self.seen_ended = ended;
            if st == EngineState::Ended
                && status.generation() == self.load_gen
                && self.loaded_track == Some(id)
            {
                diagnostics::audio(self.load_gen, "queue_end");
                play.pos = 0.;
                return PlaybackTick::Ended;
            }
        }
        let failed = status.failed_seq();
        if failed != self.seen_failed {
            self.seen_failed = failed;
            self.desired_playing = false;
            let msg = status
                .error()
                .or_else(|| self.track_error.clone())
                .unwrap_or_else(|| "Не удалось загрузить композицию".into());
            play.playing = false;
            play.loading = false;
            play.error = Some(msg.clone());
            return PlaybackTick::Failed(msg);
        }
        let opened = status.opened_seq();
        if opened != self.seen_opened {
            self.seen_opened = opened;
            // A fresh source has been opened: apply a pending resume position.
            if let Some(target) = self.pending_seek.take() {
                self.engine.seek(target);
                play.pos = target as f32;
            }
        }
        PlaybackTick::None
    }

    pub fn take_media_commands(&self) -> Vec<MediaCommand> {
        self.engine.take_media_commands()
    }
}

/// Path for per-account cached state (used by storage and account switching).
pub fn state_path(account_id: i64) -> std::path::PathBuf {
    account_data_dir(account_id).join("state.json")
}

/// Global settings file shared by all accounts.
pub fn global_settings_path() -> std::path::PathBuf {
    data_dir().join("settings.json")
}

/// Saves the protected session for an account and updates `accounts.json`.
pub fn save_session(
    store: &mut AccountStore,
    profile: &VkProfile,
    bundle: &crate::vk::TokenBundle,
) -> Result<(), String> {
    store.upsert(profile);
    store.save().map_err(|e| e.to_string())?;
    let secret = AccountSecret {
        access_token: bundle.access_token.clone(),
        refresh_token: bundle.refresh_token.clone().unwrap_or_default(),
        exchange_token: String::new(),
        saved_at: now_ts(),
        expires_at: crate::vk::client::expiry(now_ts(), bundle.expires_in),
    };
    store_secret(profile.id, &secret)
}

#[test]
#[ignore = "Requires a signed-in Wavely account and network access"]
fn live_catalog_summary() {
    let mut b = Backend::new(false);
    let id = b.store.active().expect("No active account").id;
    assert!(b.activate(id).is_ok());
    let api = &b.session.as_ref().unwrap().music;
    b.rt.block_on(async {
        let catalog = api.audio_catalog(None, None).await.ok().unwrap();
        for section in catalog.sections {
            let feed = api.section(&section.id, None).await.ok().unwrap();
            let count = feed
                .blocks
                .iter()
                .map(|b| b.audios.len() + b.playlists.len() + b.links.len() + b.artists.len())
                .sum::<usize>();
            println!("{}: {} items", section.title, count);
        }
        let v = api
            .client
            .call(
                "video.search",
                &[("q", "алёна швец. клип".into()), ("count", "5".into())],
            )
            .await
            .ok()
            .unwrap();
        let videos = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(crate::vk::music_video)
            .count();
        println!("Search videos {videos}");
        assert!(videos > 0);
        let mix = api.mix_settings("common").await.ok().unwrap();
        assert!(
            mix["settings"]["mix_categories"]
                .as_array()
                .is_some_and(|v| !v.is_empty())
        );
    });
    let seq = b.search("алёна швец.".into());
    let BackendEvent::Search {
        seq: received,
        result: Ok(feed),
        ..
    } =
        b.rx.recv_timeout(std::time::Duration::from_secs(30))
            .unwrap()
    else {
        panic!("search failed")
    };
    assert_eq!(received, seq);
    println!(
        "artists {} tracks {}",
        feed.artists.len(),
        feed.audios.len()
    );
    let artist = feed
        .artists
        .iter()
        .find(|a| a.name.to_lowercase().contains("швец"))
        .unwrap();
    let api = &b.session.as_ref().unwrap().music;
    let page =
        b.rt.block_on(api.artist_page("", &artist.name))
            .map_err(|e| e.user_message())
            .unwrap();
    let row = page
        .blocks
        .iter()
        .find(|r| r.data_type == "music_audios")
        .unwrap();
    let extra =
        b.rt.block_on(api.browse_section(&format!("more:{}", row.id), row.next_from.as_deref()))
            .ok()
            .unwrap();
    println!(
        "artist songs {} + {}, biography {}",
        row.audios.len(),
        extra.audios.len(),
        page.artists.iter().any(|a| !a.bio.is_empty())
    );
    assert!(!extra.audios.is_empty());
    let videos = page
        .blocks
        .iter()
        .flat_map(|b| &b.links)
        .filter(|l| l.destination.starts_with("video:"))
        .count();
    println!("Artist videos {videos}");
    assert!(videos > 0);
    assert!(
        feed.artists
            .iter()
            .any(|a| a.name.to_lowercase().contains("швец"))
    );
}

#[cfg(all(test, any(windows, target_os = "linux")))]
#[test]
#[ignore]
fn delayed_queue_poll() {
    use std::time::{Duration, Instant};
    let mut b = Backend::new(false);
    let cat = Catalog::new();
    let mut play = PlaybackState::empty();
    play.muted = true;
    b.engine.set_muted(true);
    for (generation, source) in [(1, "Поиск"), (2, "Мои треки")] {
        play.queue.ids = vec![3, 1, 2];
        play.queue.index = 1;
        play.queue.source = source.into();
        b.load_gen = generation;
        b.loaded_track = Some(1);
        b.desired_playing = true;
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
        b.engine.open(
            generation,
            1,
            crate::audio::AudioSource::Mp3(frame.repeat(98)),
            TrackMeta::default(),
        );
        b.engine.play();
        let wait = |condition: &dyn Fn() -> bool| {
            let start = Instant::now();
            while !condition() {
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(40));
            }
        };
        wait(&|| b.engine.status.position() > 0.6);
        #[cfg(windows)]
        if generation == 2 {
            b.engine.interrupt_session();
            wait(&|| b.engine.status.state() == EngineState::Paused);
            let saved = b.engine.status.position();
            assert!(saved > 0.5);
            wait(&|| b.engine.status.state() == EngineState::Playing);
            assert!(b.engine.status.position() > saved - 0.25);
        }
        b.pause();
        wait(&|| b.engine.status.state() == EngineState::Paused);
        let pos = b.engine.status.position();
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(b.engine.status.state(), EngineState::Paused);
        b.toggle_play(&mut play, &cat);
        wait(&|| b.engine.status.position() > pos + 0.1);
        wait(&|| b.engine.status.state() == EngineState::Ended);
        std::thread::sleep(Duration::from_millis(700));
        assert!(matches!(
            b.sync_playback(&mut play, &cat),
            PlaybackTick::Ended
        ));
        assert!(matches!(
            b.sync_playback(&mut play, &cat),
            PlaybackTick::None
        ));
        assert_eq!(play.queue.advance(), Some(2));
        assert_eq!(play.queue.advance(), None);
        assert_eq!(play.queue.source, source);
    }
    b.engine.dispose();
}

#[cfg(test)]
#[test]
#[ignore]
fn stalled_uri_uses_memory() {
    diagnostics::set_enabled(true);
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::Duration,
    };
    // Hold the original Windows request open and serve silent MPEG-1 frames
    // only on the retry connection. Neither server needs a VK account.
    let stalled = TcpListener::bind("127.0.0.1:0").unwrap();
    let media = TcpListener::bind("127.0.0.1:0").unwrap();
    let uri = format!("http://{}/stall.mp3", stalled.local_addr().unwrap());
    let url = format!("http://{}/audio.mp3", media.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut client, _) = media.accept().unwrap();
        let mut buf = [0; 4096];
        client.read(&mut buf).unwrap();
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
        let body = frame.repeat(200);
        write!(client,"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
        client.write_all(&body).unwrap();
    });
    let mut b = Backend::new(false);
    b.load_gen = 42;
    b.loaded_track = Some(1);
    b.desired_playing = true;
    b.engine.set_muted(true);
    b.engine.load(42, 1, uri, TrackMeta::default());
    b.engine.play();
    b.mp3_retry = Some(Mp3Retry {
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        started: std::time::Instant::now(),
        url,
        meta: TrackMeta::default(),
        opened: 0,
        task: None,
        result: None,
    });
    for _ in 0..200 {
        b.poll_mp3_retry();
        if b.engine.status.position() > 0.3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let report = diagnostics::report(b.engine.status.state(), 0., true);
    println!("{report}");
    assert!(report.contains("memory_retry") && report.contains("position_advancing"));
    assert!(b.engine.status.position() > 0.3);
    b.engine.dispose();
}

#[cfg(test)]
#[test]
#[ignore]
fn first_play_loads_preselected_track() {
    // No network or active VK session. Reaching no_session proves the first
    // click requested a stream instead of resuming an empty MediaPlayer.
    let mut b = Backend::new(false);
    let mut cat = Catalog::empty();
    let mut track = cat.tracks[0].clone();
    track.source = Some(TrackSource::default());
    cat.tracks.push(track);
    let mut play = PlaybackState::empty();
    b.toggle_play(&mut play, &cat);
    assert_eq!(b.load_gen, 0);
    play.queue.ids = vec![1];
    b.engine.status.set_state(EngineState::Paused);
    b.toggle_play(&mut play, &cat);
    assert_eq!(b.loaded_track, Some(1));
    assert_eq!(b.load_gen, 1);
    assert_eq!(b.engine.status.state(), EngineState::Error);
    b.engine.dispose();
}

#[cfg(test)]
#[test]
#[ignore]
fn live_mix_batches() {
    let b = Backend::new(false);
    let mut b = b;
    let id = b.store.active().unwrap().id;
    assert!(b.activate(id).is_ok());
    let api = &b.session.as_ref().unwrap().music;
    b.rt.block_on(async {
        for name in ["vk_mix", "common"] {
            let mut seen = std::collections::BTreeSet::new();
            for n in 0..3 {
                let r = api
                    .client
                    .call("audio.getStreamMixAudios", &[("mix_id", name.into())])
                    .await;
                match r {
                    Ok(v) => {
                        let tracks = v
                            .as_array()
                            .or_else(|| v["items"].as_array())
                            .or_else(|| v["audios"].as_array());
                        let added = tracks
                            .into_iter()
                            .flatten()
                            .filter_map(crate::vk::VkAudio::from_json)
                            .filter(|a| seen.insert(a.key()))
                            .count();
                        println!("{name} {n} added {added}");
                    }
                    Err(_) => println!("failed {name}"),
                }
                tokio::time::sleep(std::time::Duration::from_millis(450)).await;
            }
        }
    });
}

#[cfg(test)]
#[ignore]
#[test]
fn live_release_titles() {
    let mut b = Backend::new(false);
    let id = b.store.active().unwrap().id;
    assert!(b.activate(id).is_ok());
    let api = &b.session.as_ref().unwrap().music;
    b.rt.block_on(async {
        let artist = api.artist_page("", "плм").await;
        if let Ok(page) = artist {
            println!(
                "releases {} covers {} >256 {}",
                page.playlists.len(),
                page.audios.iter().filter(|a| a.cover_url.is_some()).count(),
                page.audios
                    .iter()
                    .filter(|a| a.cover_url.as_ref().is_some_and(|s| s.len() > 256))
                    .count()
            );
            for a in page
                .audios
                .iter()
                .filter(|a| a.album_title.is_empty())
                .take(2)
            {
                if let (Some(owner), Some(id)) = (a.album_owner_id, a.album_id) {
                    let result = api
                        .client
                        .call(
                            "audio.getPlaylistById",
                            &[
                                ("owner_id", owner.to_string()),
                                ("playlist_id", id.to_string()),
                            ],
                        )
                        .await;
                    println!(
                        "release title resolved {}",
                        result.as_ref().is_ok_and(|v| !crate::vk::release_title(
                            v.get("playlist").unwrap_or(v)
                        )
                        .is_empty())
                    );
                }
            }
        } else {
            println!("artist unavailable");
        }
    });
}

#[test]
#[ignore]
fn live_for_you_summary() {
    let mut b = Backend::new(false);
    let id = b.store.active().unwrap().id;
    assert!(b.activate(id).is_ok());
    let api = &b.session.as_ref().unwrap().music;
    b.rt.block_on(async {
        println!(
            "recommendations {:?}",
            api.browse_section("for-you", None)
                .await
                .ok()
                .map(|a| a.audios.len())
        );
        println!(
            "artist via slug {:?}",
            api.artist("mashaimedved")
                .await
                .ok()
                .map(|a| (a.blocks.len(), a.artists.len()))
        );
        println!(
            "playlist counts {:?}",
            api.playlists(id)
                .await
                .ok()
                .map(|p| (p.len(), p.iter().filter(|x| x.owner_id == id).count()))
        );
        let (a, total) = api.my_tracks(id, 0, 20).await.unwrap();
        println!(
            "library {} first page with dates {}, own {}",
            total,
            a.iter().filter(|a| a.date.is_some()).count(),
            a.iter().filter(|a| a.owner_id == id).count()
        );
    });
}

#[test]
#[ignore = "Uses a local Wavely sign-in. Never logs token values."]
fn live_prepare_renewal() {
    let mut b = Backend::new(false);
    let id = b.store.active().unwrap().id;
    assert!(b.activate(id).is_ok());
    let session = b.session.as_ref().unwrap();
    b.rt.block_on(async {
        session.client.prepare_session().await;
        let prepared = read_secret(id).is_some_and(|s| !s.exchange_token.is_empty());
        println!("Protected renewal key available: {prepared}");
        assert!(prepared);
        assert!(b.auth.profile_with(&session.client, Some(id)).await.is_ok());
    });
}
