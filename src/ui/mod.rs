mod artist;
mod video;
use crate::config::Theme;
mod catalog_ui;
mod discovery;
mod karaoke;
mod kit;
mod library;
mod login;
mod menus;
mod overlays;
use crate::backend::{Backend, BackendEvent, PlaybackTick};
use crate::config::*;
use crate::vk::VkProfile;
mod locale;
mod options;
mod pages;
mod player;
mod providers;
mod review;
mod settings;
mod shell;
mod tracks;
mod update_prompt;
use crate::{
    effects::Shader,
    images::{DEFAULT, Images, Palette},
    model::*,
    playback::*,
    storage::Storage,
};
use eframe::egui::*;
use kit::*;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dialog {
    Mix,
    Edit(Option<usize>),
    Delete(usize),
    Add(usize),
    Devices,
    Details(usize),
    FolderName(Option<usize>, Option<usize>),
    Equalizer,
    Confirm,
}
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
enum Menu {
    Track(usize),
    Sort,
    Tools,
    More,
    Profile,
    Nav,
    Friends,
    Queue,
    Collection(Page),
    Group(usize),
    View,
    Zoom,
    ToList(usize),
    ShareTrack(usize),
    ShareList(Page),
    Folder(usize),
    FolderActions(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Undo {
    Library(usize),
    List(usize, usize, usize),
    Removed(usize),
    None,
}
#[derive(Default)]
struct Filters {
    seconds: u32,
    genre: usize,
    downloaded: bool,
    sort: usize,
    reverse: bool,
    text: String,
    edit: bool,
    anchor: usize,
    selected: BTreeSet<usize>,
    dirty: bool,
    cache: Arc<Vec<usize>>,
    page: Page,
}
type QueueCache = ((usize, usize, usize), Arc<Vec<usize>>);
#[derive(Clone, Default)]
pub(super) struct RealHomeBlock {
    pub more: Option<(String, String)>,
    pub title: String,
    pub data_type: String,
    pub layout: String,
    pub track_ids: Vec<usize>,
    pub playlist_indices: Vec<usize>,
    pub album_indices: Vec<usize>,
    pub artist_indices: Vec<usize>,
    pub mix_ids: Vec<String>,
    pub links: Vec<(usize, crate::vk::CatalogLink)>,
}
#[derive(Default)]
struct LibrarySync {
    linked: Option<(usize, u64, usize)>,
    history_checked: bool,
    order: Vec<usize>,
    seen: BTreeSet<usize>,
    pending: HashMap<usize, bool>,
    restart: bool,
}
mod desktop;
pub struct App {
    desktop: desktop::Desktop,
    providers: providers::Sources,
    bulk: library::LibraryJobs,
    discord: crate::discord::Presence,
    video: Option<video::Player>,
    s: Saved,
    cat: Catalog,
    engine: MockPlaybackService,
    backend: Backend,
    real: bool,
    login: Option<login::LoginUi>,
    storage: Storage,
    images: Images,
    shader: Shader,
    back: Vec<Page>,
    forward: Vec<Page>,
    filters: Filters,
    results: Vec<usize>,
    last_query: String,
    search_tab: usize,
    cursor: usize,
    focus: Option<&'static str>,
    panel: usize,
    last_panel: usize,
    full_tab: usize,

    full: bool,
    mini: usize,
    pinned: bool,
    fs: bool,
    manual: bool,
    lyric: usize,
    device: usize,
    dialog: Option<Dialog>,
    menu: Option<(Menu, Pos2)>,
    popup_state: menus::Popups,
    prefs: settings::Center,
    updates: crate::updates::Updater,
    theme_frame: Option<Theme>,
    previous_theme: usize,
    theme_time: f64,
    theme_from: Theme,
    sing: karaoke::Karaoke,
    home_edit: bool,
    draft: MixPreferences,
    edit: Playlist,
    toast: Option<(String, f64, Undo)>,
    jobs: HashMap<usize, f64>,
    setting: usize,
    binding: Option<usize>,
    lib_filter: usize,
    lib_search: String,
    lib_sort: bool,
    queue_filter: usize,
    queue_cache: Option<QueueCache>,
    stage: usize,
    slides: HashMap<usize, usize>,
    mix_scroll: f32,
    now: f64,
    last_activity: f64,
    page_time: f64,
    last_save: f64,
    last_id: usize,
    old_cover: usize,
    cover_time: f64,
    palette: Palette,
    review: Option<review::Review>,
    exit: bool,
    was_max: bool,
    // Real VK mode state
    search_pending_at: Option<f64>,
    search_loading: bool,
    search_error: Option<String>,
    search_artists: Vec<usize>,
    search_albums: Vec<usize>,
    search_playlists: Vec<usize>,
    browse: catalog_ui::Browse,
    home_blocks: Vec<RealHomeBlock>,
    home_loaded: bool,
    home_error: Option<String>,
    tracks_loading: bool,
    tracks_request_offset: usize,
    lib_error: Option<String>,
    mix_request: u64,
    mix_source: String,
    mix_id: String,
    mix_target: Option<String>,
    mix_retry_at: f64,
    mix_waiting: bool,
    mix_advance_on_append: bool,
    library_sync: LibrarySync,
    catalog_dirty: bool,
    catalog_saved_at: f64,
    account_dialog: bool,
    playlist_pending: BTreeSet<usize>,
    pending_playlist_name: Option<String>,
    account_delete_confirm: Option<i64>,
    artist_pending: BTreeSet<usize>,
    album_pending: BTreeSet<usize>,
    albums_loaded: BTreeSet<usize>,
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, s: Saved, demo: bool) -> Self {
        let c = &cc.egui_ctx;
        crate::instance::set_context(c.clone());
        crate::images::init(c);
        c.set_visuals(Visuals::dark());
        c.options_mut(|o| o.zoom_with_keyboard = false);
        c.style_mut(|v| {
            v.interaction.tooltip_delay = 0.46;
            v.visuals.window_corner_radius = 14.into();
            v.visuals.window_fill = PANEL;
            v.spacing.scroll = style::ScrollStyle::thin();
            v.spacing.scroll.bar_width = 5.;
            v.spacing.scroll.dormant_handle_opacity = 0.;
            v.spacing.scroll.dormant_background_opacity = 0.;
            v.spacing.scroll.active_background_opacity = 0.1;
            v.spacing.scroll.interact_background_opacity = 0.18;
            v.override_font_id = Some(font(14., false));
        });
        let shader = Shader::new(cc.gl.as_ref().unwrap());
        let mut s = s;
        s.settings.migrate();
        if s.page == Page::Unknown {
            s.page = Page::Home
        }
        let mut backend = Backend::new(demo);
        let mut cat = if demo {
            Catalog::new()
        } else {
            Catalog::empty()
        };
        let mut login = None;
        let mut art_urls: Vec<(usize, String)> = Vec::new();
        let mut pending_photo: Option<String> = None;
        if !demo {
            if let Some(acc) = backend.store.active().cloned() {
                if acc.has_session && !acc.needs_reauth {
                    match backend.activate(acc.id) {
                        Ok(()) => {
                            let mut loaded = crate::storage::load_account(acc.id);
                            let mut cached =
                                crate::storage::load_catalog(acc.id).unwrap_or_else(Catalog::empty);
                            cached.real = true;
                            sanitize_catalog(&mut cached);
                            sanitize_state(&mut loaded, &cached);
                            if loaded.user.name.is_empty() {
                                loaded.user.name = acc.name();
                            }
                            art_urls = cached
                                .remote_art
                                .iter()
                                .map(|(url, &id)| (id, url.clone()))
                                .collect();
                            pending_photo = Some(acc.photo.clone());
                            s = loaded;
                            cat = cached;
                        }
                        Err(msg) => {
                            if let Some(a) =
                                backend.store.accounts.iter_mut().find(|a| a.id == acc.id)
                            {
                                a.needs_reauth = true;
                                a.has_session = false;
                            }
                            let _ = backend.store.save();
                            let mut l = login::LoginUi::new(false, &backend.store.device_id);
                            l.set_initial_error(msg);
                            login = Some(l);
                        }
                    }
                } else {
                    let mut l = login::LoginUi::new(false, &backend.store.device_id);
                    l.set_initial_error("Сессия истекла. Войдите в аккаунт повторно");
                    login = Some(l);
                }
            } else {
                login = Some(login::LoginUi::new(false, &backend.store.device_id));
            }
            if login.is_some() {
                // No authenticated session: hide any previous account data behind the login screen.
                let mut base = Saved::empty();
                base.settings = s.settings.clone();
                base.themes = s.themes.clone();
                base.profiles = s.profiles.clone();
                s = base;
                cat = Catalog::empty();
            }
        }
        let panel = s.settings.mode;
        let last_id = s.play.id();
        let images = Images::start(c);
        let storage = Storage::start();
        let mut browse = catalog_ui::Browse::default();
        browse.mix.saved = s.vk_mix_options.clone().unwrap_or_default();
        let mut app = Self {
            providers: Default::default(),
            bulk: Default::default(),
            discord: Default::default(),
            video: None,
            s,
            cat,
            engine: Default::default(),
            backend,
            real: !demo,
            login,
            storage,
            images,
            shader,
            back: vec![],
            forward: vec![],
            filters: Filters {
                dirty: true,
                ..Default::default()
            },
            results: vec![],
            last_query: String::new(),
            search_tab: 0,
            cursor: 0,
            focus: None,
            panel,
            last_panel: panel,
            full_tab: 2,

            full: false,
            mini: 0,
            pinned: false,
            fs: false,
            manual: false,
            lyric: usize::MAX,
            device: 0,
            dialog: None,
            menu: None,
            popup_state: Default::default(),
            prefs: Default::default(),
            updates: crate::updates::Updater::new(!demo, c),
            theme_frame: None,
            previous_theme: usize::MAX,
            theme_time: 0.,
            theme_from: Theme::default(),
            sing: Default::default(),
            home_edit: false,
            draft: Default::default(),
            edit: Playlist {
                name: String::new(),
                desc: String::new(),
                cover: 48,
                tracks: vec![],
                owned: true,
                server_id: None,
                owner_id: None,
                access_key: String::new(),
                total: 0,
                loaded: true,
            },
            toast: None,
            jobs: HashMap::new(),
            setting: 0,
            binding: None,
            lib_filter: 0,
            lib_search: String::new(),
            lib_sort: false,
            queue_filter: 0,
            queue_cache: None,
            stage: 0,
            slides: HashMap::new(),
            mix_scroll: 0.,
            now: 0.,
            last_activity: 0.,
            page_time: -1.,
            last_save: 0.,
            last_id,
            old_cover: 0,
            cover_time: -1.,
            palette: DEFAULT,
            review: demo.then(review::Review::from_args),
            desktop: desktop::Desktop::new(demo,cc),
            exit: false,
            was_max: false,
            search_pending_at: None,
            search_loading: false,
            search_error: None,
            search_artists: vec![],
            search_albums: vec![],
            search_playlists: vec![],
            browse,
            home_blocks: vec![],
            home_loaded: false,
            home_error: None,
            tracks_loading: false,
            tracks_request_offset: 0,
            lib_error: None,
            mix_request: 0,
            mix_source: String::new(),
            mix_id: "common".into(),
            mix_target: None,
            mix_retry_at: 0.,
            mix_waiting: false,
            mix_advance_on_append: false,
            library_sync: Default::default(),
            catalog_dirty: false,
            catalog_saved_at: 0.0,
            account_dialog: false,
            playlist_pending: BTreeSet::new(),
            pending_playlist_name: None,
            account_delete_confirm: None,
            artist_pending: BTreeSet::new(),
            album_pending: BTreeSet::new(),
            albums_loaded: BTreeSet::new(),
        };
        for (id, url) in art_urls {
            app.images.register_url(id, &url);
        }
        if let Some(url) = pending_photo.filter(|u| !u.is_empty()) {
            let art = app.cat.art_for(&mut app.images, Some(&url));
            app.s.user.photo = art;
        }
        if app.real {
            let account = app.active_account_id();
            app.storage.set_account(account);
            if app.login.is_none() {
                if app.s.play.pos > 0.5 {
                    app.backend.set_resume(app.s.play.pos as f64);
                }
                app.tracks_loading = true;
                app.backend.start_sync();
            }
        }
        app
    }

    // ------------------------------------------------------------------
    // Real VK session management
    // ------------------------------------------------------------------

    pub(super) fn active_account_id(&self) -> i64 {
        self.backend
            .session
            .as_ref()
            .map(|s| s.account_id)
            .unwrap_or(0)
    }

    fn apply_vk_profile(&mut self, profile: &VkProfile) {
        self.s.user.name = profile.full_name();
        if !profile.photo.is_empty() {
            let art = self.cat.art_for(&mut self.images, Some(&profile.photo));
            self.s.user.photo = art;
        }
    }

    fn reset_ui_after_account_switch(&mut self) {
        self.providers = Default::default();
        self.bulk = Default::default();
        self.discord.stop();
        self.back.clear();
        self.forward.clear();
        self.filters = Filters {
            dirty: true,
            ..Default::default()
        };
        self.results.clear();
        self.last_query.clear();
        self.search_tab = 0;
        self.cursor = 0;
        self.focus = None;
        self.full = false;
        self.mini = 0;
        self.dialog = None;
        self.menu = None;
        self.panel = 0;
        self.binding = None;
        self.lib_search.clear();
        self.queue_cache = None;
        self.jobs.clear();
        self.sing = Default::default();
        self.lyric = usize::MAX;
        self.manual = false;
        self.last_id = self.s.play.id();
        self.old_cover = self.cat.cover(self.last_id);
        self.cover_time = -1.0;
        self.search_pending_at = None;
        self.search_loading = false;
        self.search_error = None;
        self.search_artists.clear();
        self.search_albums.clear();
        self.search_playlists.clear();
        self.video = None;
        self.browse = Default::default();
        self.browse.mix.saved = self.s.vk_mix_options.clone().unwrap_or_default();
        self.home_blocks.clear();
        self.home_loaded = false;
        self.home_error = None;
        self.tracks_loading = false;
        self.tracks_request_offset = 0;
        self.lib_error = None;
        self.mix_request += 1;
        self.mix_waiting = false;
        self.mix_retry_at = 0.;
        self.mix_target = None;
        self.mix_source.clear();
        self.mix_advance_on_append = false;
        self.library_sync = Default::default();
        self.account_dialog = false;
        self.playlist_pending.clear();
        self.pending_playlist_name = None;
        self.artist_pending.clear();
        self.album_pending.clear();
        self.albums_loaded.clear();
        self.s.play.playing = false;
        self.s.play.loading = false;
        self.s.play.error = None;
        self.backend.set_resume(if self.s.play.pos > 0.5 {
            self.s.play.pos as f64
        } else {
            0.0
        });
        self.s.play.duration = self
            .cat
            .tracks
            .get(self.s.play.id())
            .map(|t| t.length as f32)
            .unwrap_or(0.0);
    }

    fn load_account_into_app(&mut self, account_id: i64) {
        let mut saved = crate::storage::load_account(account_id);
        let mut cached = crate::storage::load_catalog(account_id).unwrap_or_else(Catalog::empty);
        cached.real = true;
        sanitize_catalog(&mut cached);
        sanitize_state(&mut saved, &cached);
        let urls: Vec<(usize, String)> = cached
            .remote_art
            .iter()
            .map(|(url, &id)| (id, url.clone()))
            .collect();
        for (id, url) in urls {
            self.images.register_url(id, &url);
        }
        if saved.user.name.is_empty()
            && let Some(acc) = self.backend.store.get(account_id)
        {
            saved.user.name = acc.name();
        }
        self.s = saved;
        self.cat = cached;
        if let Some(photo) = self
            .backend
            .store
            .get(account_id)
            .map(|a| a.photo.clone())
            .filter(|p| !p.is_empty())
        {
            let art = self.cat.art_for(&mut self.images, Some(&photo));
            self.s.user.photo = art;
        }
        self.reset_ui_after_account_switch();
        self.storage.set_account(account_id);
        self.catalog_dirty = false;
    }

    fn save_catalog_sync(&mut self) {
        if !self.real {
            return;
        }
        let id = self.active_account_id();
        if id > 0 {
            self.catalog_dirty = false;
            let _ = crate::storage::save_catalog(id, &self.cat);
        }
    }

    fn queue_catalog_save(&mut self) {
        if !self.catalog_dirty || !self.real {
            return;
        }
        let id = self.active_account_id();
        if id <= 0 {
            return;
        }
        self.catalog_dirty = false;
        self.catalog_saved_at = self.now;
        let cat = self.cat.clone();
        std::thread::spawn(move || {
            let _ = crate::storage::save_catalog(id, &cat);
        });
    }

    pub(super) fn finish_login(&mut self, profile: VkProfile, bundle: crate::vk::TokenBundle) {
        let adding = self.login.as_ref().map(|l| l.adding).unwrap_or(false);
        self.login = None;
        if adding || self.backend.session.is_some() {
            self.storage.save(&self.s);
            self.save_catalog_sync();
        }
        let id = profile.id;
        if let Err(e) = crate::backend::save_session(&mut self.backend.store, &profile, &bundle) {
            let mut l = login::LoginUi::new(true, &self.backend.store.device_id);
            l.set_initial_error(format!("Не удалось сохранить сессию: {e}"));
            self.login = Some(l);
            return;
        }
        match self.backend.activate(id) {
            Ok(()) => {
                self.load_account_into_app(id);
                self.apply_vk_profile(&profile);
                let first = profile
                    .first_name
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();
                if first.is_empty() {
                    self.notify("Вы вошли в аккаунт VK");
                } else {
                    self.notify(format!("Добро пожаловать, {first}!"));
                }
                self.s.page = Page::Home;
                self.tracks_loading = true;
                self.backend.start_sync();
            }
            Err(e) => {
                self.notify(e);
                let mut l = login::LoginUi::new(true, &self.backend.store.device_id);
                l.set_initial_error("Не удалось сохранить сессию. Попробуйте войти ещё раз");
                self.login = Some(l);
            }
        }
    }

    pub(super) fn switch_account(&mut self, id: i64) {
        if !self.real || id == self.active_account_id() {
            return;
        }
        if self.active_account_id() != 0 {
            self.storage.save(&self.s);
            self.save_catalog_sync();
        }
        match self.backend.activate(id) {
            Ok(()) => {
                self.backend.store.set_active(id);
                let _ = self.backend.store.save();
                self.load_account_into_app(id);
                if let Some(acc) = self.backend.store.get(id).cloned() {
                    let p = VkProfile {
                        id,
                        first_name: acc.first_name.clone(),
                        last_name: acc.last_name.clone(),
                        screen_name: acc.screen_name.clone(),
                        photo: acc.photo.clone(),
                    };
                    self.apply_vk_profile(&p);
                }
                self.s.page = Page::Home;
                self.notify("Аккаунт переключён");
                self.tracks_loading = true;
                self.backend.start_sync();
            }
            Err(e) => {
                self.backend.store.mark_expired(id);
                let _ = self.backend.store.save();
                self.notify(e);
                let mut l = login::LoginUi::new(true, &self.backend.store.device_id);
                l.set_initial_error("Сессия этого аккаунта истекла. Войдите в него повторно");
                self.login = Some(l);
            }
        }
    }

    pub(super) fn open_login(&mut self, adding: bool) {
        self.backend.stop_playback();
        self.s.play.playing = false;
        self.s.play.loading = false;
        self.account_dialog = false;
        self.login = Some(login::LoginUi::new(adding, &self.backend.store.device_id));
    }

    pub(super) fn logout_all_accounts(&mut self) {
        if !self.real {
            return;
        }
        self.storage.save(&self.s);
        self.save_catalog_sync();
        self.backend.stop_playback();
        self.backend.deactivate();
        for acc in self.backend.store.accounts.iter_mut() {
            let _ = crate::accounts::delete_secret(acc.id);
            acc.has_session = false;
            acc.needs_reauth = false;
            acc.active = false;
        }
        self.backend.store.active_id = None;
        let _ = self.backend.store.save();
        self.account_dialog = false;
        self.open_login(false);
    }

    pub(super) fn logout_account(&mut self, id: i64, delete: bool) {
        if !self.real {
            return;
        }
        let current = self.active_account_id();
        if id == current {
            self.storage.save(&self.s);
            self.save_catalog_sync();
            self.backend.stop_playback();
            self.backend.deactivate();
        }
        if delete {
            self.backend.store.remove(id);
            let _ = self.backend.store.save();
        } else {
            let _ = crate::accounts::delete_secret(id);
            if let Some(a) = self.backend.store.accounts.iter_mut().find(|a| a.id == id) {
                a.has_session = false;
                a.needs_reauth = false;
                a.active = false;
            }
            if self.backend.store.active_id == Some(id) {
                self.backend.store.active_id = None;
            }
            let _ = self.backend.store.save();
        }
        if id == current {
            let next = self
                .backend
                .store
                .accounts
                .iter()
                .filter(|a| a.has_session && !a.needs_reauth)
                .max_by_key(|a| a.last_used)
                .map(|a| a.id);
            match next {
                Some(next) => match self.backend.activate(next) {
                    Ok(()) => {
                        self.backend.store.set_active(next);
                        let _ = self.backend.store.save();
                        self.load_account_into_app(next);
                        if let Some(acc) = self.backend.store.get(next).cloned() {
                            let p = VkProfile {
                                id: next,
                                first_name: acc.first_name.clone(),
                                last_name: acc.last_name.clone(),
                                screen_name: acc.screen_name.clone(),
                                photo: acc.photo.clone(),
                            };
                            self.apply_vk_profile(&p);
                        }
                        self.s.page = Page::Home;
                        self.notify("Выполнен вход в другой аккаунт");
                        self.tracks_loading = true;
                        self.backend.start_sync();
                    }
                    Err(_) => self.open_login(false),
                },
                None => self.open_login(false),
            }
        } else {
            self.notify(if delete {
                "Аккаунт удалён"
            } else {
                "Вы вышли из аккаунта"
            });
        }
    }

    fn handle_session_expired(&mut self, account_id: i64, message: String) {
        if !self.real || account_id != self.active_account_id() {
            return;
        }
        self.storage.save(&self.s);
        self.save_catalog_sync();
        self.backend.store.mark_expired(account_id);
        let _ = self.backend.store.save();
        self.backend.deactivate();
        self.s.play.playing = false;
        self.s.play.loading = false;
        let mut l = login::LoginUi::new(false, &self.backend.store.device_id);
        l.set_initial_error(if message.is_empty() {
            "Сессия истекла. Войдите в аккаунт повторно".into()
        } else {
            message
        });
        self.login = Some(l);
    }

    // ------------------------------------------------------------------
    // Backend event processing
    // ------------------------------------------------------------------

    fn upsert_playlist(&mut self, pl: &crate::vk::VkPlaylist) -> usize {
        let account = self.active_account_id();
        if let Some(idx) = self
            .s
            .playlists
            .iter()
            .position(|p| p.server_id == Some(pl.id) && p.owner_id == Some(pl.owner_id))
        {
            let p = &mut self.s.playlists[idx];
            if !crate::vk::unknown_title(&pl.title) {
                p.name = pl.title.clone();
            }
            p.desc = pl.description.clone();
            if !pl.access_key.is_empty() {
                p.access_key = pl.access_key.clone();
            }
            p.total = p.total.max(pl.count);
            p.owned = pl.owner_id == account;
            return idx;
        }
        let cover = self.cat.art_for(&mut self.images, pl.cover_url.as_deref());
        let tracks: Vec<usize> = pl
            .tracks
            .iter()
            .map(|a| self.cat.add_vk_audio(a, &mut self.images))
            .collect();
        let loaded = !tracks.is_empty() && tracks.len() >= pl.count;
        let p = Playlist {
            name: if pl.title.is_empty() {
                "Плейлист".into()
            } else {
                pl.title.clone()
            },
            desc: pl.description.clone(),
            cover,
            tracks,
            owned: pl.owner_id == account,
            server_id: Some(pl.id),
            owner_id: Some(pl.owner_id),
            access_key: pl.access_key.clone(),
            total: pl.count,
            loaded,
        };
        let idx = self.s.playlists.len();
        self.s.playlists.push(p);
        idx
    }

    fn handle_home_feed(&mut self, feed: crate::vk::VkFeed) {
        self.browse.sections = feed.sections.clone();
        self.browse.default_id = feed.default_section.clone().unwrap_or_default();
        self.home_blocks = self.resolve_blocks(feed);
        self.home_loaded = true;
        self.home_error = None;
        self.catalog_dirty = true;
    }
    fn resolve_blocks(&mut self, feed: crate::vk::VkFeed) -> Vec<RealHomeBlock> {
        let mut blocks = Vec::new();
        for b in &feed.blocks {
            if b.audios.is_empty()
                && b.playlists.is_empty()
                && b.artists.is_empty()
                && b.albums.is_empty()
                && b.mixes.is_empty()
                && b.links.is_empty()
            {
                continue;
            }
            let mut rb = RealHomeBlock {
                more: b
                    .next_from
                    .as_ref()
                    .filter(|v| !v.is_empty())
                    .map(|next| (format!("more:{}", b.id), next.clone())),
                title: b.title.clone(),
                data_type: b.data_type.clone(),
                layout: b.layout.clone(),
                ..Default::default()
            };
            for a in &b.audios {
                let id = self.cat.add_vk_audio(a, &mut self.images);
                if id != 0 && !rb.track_ids.contains(&id) {
                    rb.track_ids.push(id);
                }
            }
            for pl in &b.playlists {
                let idx = self.upsert_playlist(pl);
                if !rb.playlist_indices.contains(&idx) {
                    rb.playlist_indices.push(idx);
                }
            }
            for ar in &b.artists {
                let idx = self.cat.add_vk_artist(ar, &mut self.images);
                if idx != 0 && !rb.artist_indices.contains(&idx) {
                    rb.artist_indices.push(idx);
                }
            }
            for al in &b.albums {
                rb.album_indices
                    .push(self.cat.add_vk_album(al, &mut self.images));
            }
            rb.links = b
                .links
                .iter()
                .map(|l| {
                    (
                        self.cat.art_for(&mut self.images, l.image.as_deref()),
                        l.clone(),
                    )
                })
                .collect();
            rb.mix_ids = b
                .mixes
                .iter()
                .filter(|m| m.id != "common")
                .map(|m| m.id.clone())
                .collect();
            if !rb.track_ids.is_empty()
                || !rb.playlist_indices.is_empty()
                || !rb.artist_indices.is_empty()
                || !rb.album_indices.is_empty()
                || !rb.links.is_empty()
                || !rb.mix_ids.is_empty()
            {
                blocks.push(rb);
            }
        }
        // Keep top-level audios/playlists reachable even when VK returned no blocks.
        if blocks.is_empty() && !feed.audios.is_empty() {
            let mut rb = RealHomeBlock {
                title: "Для вас".into(),
                data_type: "music".into(),
                layout: "list".into(),
                ..Default::default()
            };
            for a in &feed.audios {
                let id = self.cat.add_vk_audio(a, &mut self.images);
                if id != 0 && !rb.track_ids.contains(&id) {
                    rb.track_ids.push(id);
                }
            }
            blocks.push(rb);
        }
        let mut rest = RealHomeBlock::default();
        for pl in &feed.playlists {
            let i = self.upsert_playlist(pl);
            if !blocks.iter().any(|b| b.playlist_indices.contains(&i)) {
                rest.playlist_indices.push(i)
            }
        }
        for al in &feed.albums {
            let i = self.cat.add_vk_album(al, &mut self.images);
            if !blocks.iter().any(|b| b.album_indices.contains(&i)) {
                rest.album_indices.push(i)
            }
        }
        for ar in &feed.artists {
            let i = self.cat.add_vk_artist(ar, &mut self.images);
            if i != 0 && !blocks.iter().any(|b| b.artist_indices.contains(&i)) {
                rest.artist_indices.push(i)
            }
        }
        if !rest.playlist_indices.is_empty()
            || !rest.album_indices.is_empty()
            || !rest.artist_indices.is_empty()
        {
            rest.title = "Ещё в разделе".into();
            blocks.push(rest);
        }
        blocks
    }
    fn handle_search_feed(&mut self, feed: crate::vk::VkFeed) {
        self.browse.videos = feed
            .blocks
            .iter()
            .flat_map(|b| &b.links)
            .filter(|l| l.destination.starts_with("video:"))
            .map(|l| {
                (
                    self.cat.art_for(&mut self.images, l.image.as_deref()),
                    l.clone(),
                )
            })
            .collect();

        let mut ids = Vec::new();
        let mut push = |cat: &mut Catalog,
                        images: &mut Images,
                        a: &crate::vk::VkAudio,
                        ids: &mut Vec<usize>| {
            let id = cat.add_vk_audio(a, images);
            if id != 0 && !ids.contains(&id) {
                ids.push(id);
            }
        };
        for a in &feed.audios {
            push(&mut self.cat, &mut self.images, a, &mut ids);
        }
        for b in &feed.blocks {
            for a in &b.audios {
                push(&mut self.cat, &mut self.images, a, &mut ids);
            }
        }
        let mut artists = Vec::new();
        for ar in &feed.artists {
            let i = self.cat.add_vk_artist(ar, &mut self.images);
            if i != 0 && !artists.contains(&i) {
                artists.push(i);
            }
        }
        for b in &feed.blocks {
            for ar in &b.artists {
                let i = self.cat.add_vk_artist(ar, &mut self.images);
                if i != 0 && !artists.contains(&i) {
                    artists.push(i);
                }
            }
        }
        let mut albums = Vec::new();
        for al in &feed.albums {
            let i = self.cat.add_vk_album(al, &mut self.images);
            if !albums.contains(&i) {
                albums.push(i);
            }
        }
        for b in &feed.blocks {
            for al in &b.albums {
                let i = self.cat.add_vk_album(al, &mut self.images);
                if !albums.contains(&i) {
                    albums.push(i);
                }
            }
        }
        let mut playlists = Vec::new();
        for pl in &feed.playlists {
            let i = self.upsert_playlist(pl);
            if !playlists.contains(&i) {
                playlists.push(i);
            }
        }
        for b in &feed.blocks {
            for pl in &b.playlists {
                let i = self.upsert_playlist(pl);
                if !playlists.contains(&i) {
                    playlists.push(i);
                }
            }
        }
        // Fallback: find artists/albums/playlists already known in the catalog by text.
        let q = self.s.query.trim().to_lowercase().replace('ё', "е");
        for (i, a) in self.cat.artists.iter().enumerate().skip(1) {
            if a.name.to_lowercase().replace('ё', "е").contains(&q) && !artists.contains(&i) {
                artists.push(i)
            }
        }
        artists.sort_by_cached_key(|&i| {
            let name = self.cat.artists[i].name.to_lowercase().replace('ё', "е");
            (
                name != q,
                !name.starts_with(&q),
                !name.contains(&q),
                !self.cat.artist_vk.contains_key(&i),
            )
        });
        artists.dedup_by_key(|i| self.cat.artists[*i].name.to_lowercase());
        self.results = ids;
        self.search_artists = artists;
        self.search_albums = albums;
        self.search_playlists = playlists;
        self.search_loading = false;
        self.search_error = None;
        self.catalog_dirty = true;
        self.filters.dirty = true;
    }

    fn tick_search(&mut self) {
        if !self.real || self.s.page != Page::Search {
            return;
        }
        if self.last_query != self.s.query {
            self.last_query = self.s.query.clone();
            self.search_loading = false;
            self.search_error = None;
            self.results.clear();
            self.search_artists.clear();
            self.search_albums.clear();
            self.search_playlists.clear();
            self.search_pending_at = if self.s.query.trim().is_empty() {
                None
            } else {
                Some(self.now)
            };
        }
        if let Some(t) = self.search_pending_at
            && self.now - t >= 0.25
        {
            self.search_pending_at = None;
            let q = self.s.query.trim().to_string();
            if let Some(slug) = crate::vk::artist_link(&q) {
                self.s.query.clear();
                self.last_query.clear();
                self.open_artist_link(slug.clone(), slug, None);
                return;
            }
            if let Some(pl) = crate::vk::album_link(&q) {
                let idx = self.upsert_playlist(&pl);
                self.s.query.clear();
                self.last_query.clear();
                self.go(Page::List(idx));
                return;
            }
            if !q.is_empty() {
                self.search_loading = true;
                self.search_error = None;
                let _ = self.backend.search(q);
            }
        }
    }

    fn poll_backend(&mut self, c: &Context) {
        if !self.real {
            return;
        }
        let gen_id = self.backend.gen_id;
        while let Ok(ev) = self.backend.rx.try_recv() {
            match ev {
                BackendEvent::Profile {
                    account_id,
                    generation,
                    result,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if let Ok(p) = result {
                        self.backend.store.upsert(&p);
                        let _ = self.backend.store.save();
                        self.apply_vk_profile(&p);
                    }
                }
                BackendEvent::SessionExpired {
                    account_id,
                    generation,
                    message,
                } => {
                    if generation == gen_id {
                        self.handle_session_expired(account_id, message);
                        break;
                    }
                }
                BackendEvent::TracksPage {
                    account_id,
                    generation,
                    offset,
                    total,
                    audios,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.tracks_loading = false;
                    if let Some(e) = error {
                        self.restart_library_if_ready();
                        if self.s.library.is_empty() {
                            self.lib_error = Some(e);
                        } else {
                            self.notify(e);
                        }
                        continue;
                    }
                    if offset != 0 && offset != self.backend.synced_tracks {
                        continue;
                    }
                    if offset == 0 {
                        self.backend.tracks_total = total;
                    } else {
                        self.backend.tracks_total = self.backend.tracks_total.max(total);
                    }
                    if offset == 0 {
                        self.library_sync.order.clear();
                        self.library_sync.seen.clear();
                    }
                    if self.library_sync.restart || !self.library_sync.pending.is_empty() {
                        self.library_sync.restart = true;
                        self.restart_library_if_ready();
                        continue;
                    }
                    for a in &audios {
                        let id = self.cat.add_vk_audio(a, &mut self.images);
                        if id == 0 {
                            continue;
                        }
                        if let Some(ts) = a.date.filter(|t| *t > 0) {
                            self.s.library_dates.insert(id, ts);
                        }
                        if self.library_sync.seen.insert(id) {
                            self.library_sync.order.push(id);
                        }
                    }
                    // Never discard cached rows on a partial response or a failed page.
                    if offset + audios.len() >= self.backend.tracks_total {
                        self.s
                            .replace_library(std::mem::take(&mut self.library_sync.order));
                        self.library_sync.seen.clear();
                        self.library_sync.linked = None;
                        if !self.library_sync.history_checked {
                            self.library_sync.history_checked = true;
                            let keys = self
                                .s
                                .history
                                .iter()
                                .take(100)
                                .filter_map(|&id| self.cat.tracks.get(id)?.source.as_ref())
                                .filter(|s| s.owner_id != 0 && s.recording.is_empty())
                                .map(|s| s.key.clone())
                                .collect();
                            self.backend.upgrade_history(keys);
                        }
                    } else {
                        let mut merged = self.library_sync.order.clone();
                        merged.extend(
                            self.s
                                .ordered_library()
                                .into_iter()
                                .filter(|i| !self.library_sync.seen.contains(i)),
                        );
                        self.s
                            .library
                            .extend(self.library_sync.order.iter().copied());
                        self.s.library_order = merged;
                    }
                    self.catalog_dirty = true;
                    self.filters.dirty = true;
                    // Advance the background sync cursor by the number of audios received.
                    self.backend.synced_tracks = offset + audios.len();
                    self.lib_error = None;
                    // Extend a queue started before the other library pages arrived.
                    // Never overwrite a sorted, shuffled or manually edited queue.
                    if self.s.play.queue.source == "Мои треки"
                        && self.s.play.queue.original.is_none()
                        && self.s.play.queue.ids.len() < self.s.library.len()
                    {
                        let library = self.s.ordered_library();
                        if library.starts_with(&self.s.play.queue.ids) {
                            self.s.play.queue.ids = library;
                            self.queue_cache = None;
                        }
                    }
                    // Initial queue: use loaded library if nothing was selected yet.
                    if self.s.play.queue.ids == vec![0] && !self.s.library.is_empty() {
                        let ids = self.s.ordered_library();
                        self.s.play.queue.ids = ids;
                        self.s.play.queue.index = 0;
                        self.s.play.pos = 0.0;
                        self.s.play.duration = self
                            .cat
                            .tracks
                            .get(self.s.play.id())
                            .map(|t| t.length as f32)
                            .unwrap_or(0.0);
                        // Do not record the initial queue track in history until it is played.
                        self.last_id = self.s.play.id();
                        self.old_cover = self.cat.cover(self.last_id);
                        self.cover_time = -1.0;
                    }
                    if self.backend.synced_tracks < self.backend.tracks_total
                        && !audios.is_empty()
                        && self.backend.synced_tracks < 100_000
                    {
                        self.tracks_loading = true;
                        self.backend
                            .load_tracks_page(self.backend.synced_tracks, 200);
                    }
                }
                BackendEvent::Playlists {
                    account_id,
                    generation,
                    playlists,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if let Some(e) = error {
                        if self.s.playlists.is_empty() {
                            self.notify(e);
                        }
                        continue;
                    }
                    self.browse.personal = Some(
                        playlists
                            .iter()
                            .filter(|p| p.owner_id == account_id)
                            .map(|p| p.id)
                            .collect(),
                    );
                    // Feed cards and pending requests refer to stable playlist indices.
                    for pl in &playlists {
                        self.upsert_playlist(pl);
                    }
                    if let Some(name) = self.pending_playlist_name.clone()
                        && let Some(idx) = self
                            .s
                            .playlists
                            .iter()
                            .position(|p| p.owned && p.server_id.is_some() && p.name == name)
                    {
                        self.pending_playlist_name = None;
                        self.go(Page::List(idx));
                        self.notify("Плейлист создан");
                    }
                    if let Page::List(k) = self.s.page
                        && k >= self.s.playlists.len()
                    {
                        self.s.page = Page::Lists;
                    }
                    self.filters.dirty = true;
                    self.catalog_dirty = true;
                }
                BackendEvent::Playlist {
                    account_id,
                    generation,
                    index,
                    playlist,
                    audios,
                    total,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.playlist_pending.remove(&index);
                    if let Some(e) = error {
                        self.notify(e);
                        continue;
                    }
                    if let Some(pl) = playlist
                        && let Some(p) = self.s.playlists.get_mut(index)
                    {
                        if !crate::vk::unknown_title(&pl.title) {
                            p.name = pl.title.clone();
                        }
                        p.desc = pl.description.clone();
                        if !pl.access_key.is_empty() {
                            p.access_key = pl.access_key.clone();
                        }
                        p.total = pl.count.max(total);
                        p.loaded = true;
                        if let Some(cover) = pl.cover_url.as_deref()
                            && let Some(id) = self.cat.remote_art.get(cover).copied()
                        {
                            p.cover = id;
                        }
                    }
                    let ids: Vec<usize> = audios
                        .iter()
                        .map(|a| self.cat.add_vk_audio(a, &mut self.images))
                        .filter(|&id| id != 0)
                        .collect();
                    if let Some(p) = self.s.playlists.get_mut(index) {
                        p.tracks = ids;
                        p.loaded = true;
                        p.total = p.total.max(total);
                    }
                    self.filters.dirty = true;
                    self.catalog_dirty = true;
                }
                BackendEvent::Search {
                    account_id,
                    generation,
                    seq,
                    query,
                    result,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if seq != self.backend.search_seq {
                        continue;
                    }
                    if query != self.s.query.trim() {
                        continue;
                    }
                    match result {
                        Ok(feed) => self.handle_search_feed(feed),
                        Err(e) => {
                            self.search_loading = false;
                            self.search_error = Some(e);
                            self.results.clear();
                            self.search_artists.clear();
                            self.search_albums.clear();
                            self.search_playlists.clear();
                        }
                    }
                }
                BackendEvent::Lyrics {
                    account_id,
                    generation,
                    track_id,
                    lyrics,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    let stored = lyrics.as_ref().map(lyrics_to_store).unwrap_or_default();
                    self.s.lyrics.insert(track_id, stored);
                    if self.providers.id == track_id && self.providers.choice_default() {
                        self.providers = Default::default();
                    }
                    if self.s.play.id() == track_id {
                        self.sing.source = None;
                    }
                }
                BackendEvent::MixSettings { generation, result } => {
                    if generation == gen_id {
                        self.browse
                            .mix
                            .receive(result, self.s.vk_mix_options.as_ref())
                    }
                }
                BackendEvent::Section {
                    generation,
                    id,
                    append,
                    result,
                } => {
                    if generation == gen_id {
                        self.browse.pending.remove(&id);
                        match result {
                            Ok(feed) => {
                                let next = feed.next_from.clone().filter(|s| !s.is_empty());
                                let blocks = self.resolve_blocks(feed);
                                if id == "for-you" || id.starts_with("more:") {
                                    self.filters.dirty = true;
                                }
                                let entry = self.browse.loaded.entry(id).or_default();
                                if !append {
                                    entry.0.clear()
                                }
                                entry.0.extend(blocks);
                                entry.1 = next;
                                self.catalog_dirty = true;
                            }
                            Err(e) => {
                                self.browse.errors.insert(id, e);
                            }
                        }
                    }
                }
                BackendEvent::Home {
                    account_id,
                    generation,
                    feed,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if let Some(e) = error {
                        if !self.home_loaded {
                            self.home_error = Some(e);
                        }
                        continue;
                    }
                    self.handle_home_feed(feed);
                }
                BackendEvent::MixLoaded {
                    account_id,
                    generation,
                    request_id,
                    append,
                    source,
                    audios,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if request_id != self.mix_request {
                        continue;
                    }
                    self.mix_waiting = false;
                    if append && self.s.play.queue.source != source {
                        continue;
                    }
                    if let Some(e) = error {
                        self.mix_retry_at = self.now + 15.;
                        if append && self.mix_advance_on_append {
                            self.mix_advance_on_append = false;
                            self.s.play.playing = false;
                            self.s.play.loading = false;
                        }

                        self.notify(e);
                        continue;
                    }
                    let mut ids = Vec::new();
                    for a in &audios {
                        let id = self.cat.add_vk_audio(a, &mut self.images);
                        if id != 0 && !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                    if ids.is_empty() {
                        self.notify("Микс пока пуст. Попробуйте позже");
                        continue;
                    }
                    self.catalog_dirty = true;
                    if append {
                        let q = &mut self.s.play.queue;
                        if q.index > 500 {
                            let trim = q.index - 200;
                            q.ids.drain(..trim);
                            q.index -= trim;
                        }
                        self.queue_cache = None;
                        self.mix_retry_at = self.now + 0.65;
                        let old_len = self.s.play.queue.ids.len();
                        {
                            let q = &mut self.s.play.queue;
                            for id in ids {
                                if !q.ids.contains(&id) {
                                    q.ids.push(id);
                                }
                            }
                            q.original = None;
                        }
                        if self.mix_advance_on_append && self.s.play.queue.ids.len() > old_len {
                            self.mix_advance_on_append = false;
                            self.s.play.queue.index = old_len;
                            self.backend.set_resume(0.);
                            let id = self.s.play.id();
                            self.s.play.pos = 0.0;
                            self.backend.load_current(id, &self.cat);
                        }
                    } else {
                        let source = if source.is_empty() {
                            "VK Микс".to_string()
                        } else {
                            source
                        };
                        if self.mix_id == "common" {
                            self.browse.mix.restart = false;
                        }
                        self.start(ids, 0, source);
                    }
                }
                BackendEvent::ActionDone {
                    account_id,
                    generation,
                    ok,
                    message,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    if !ok {
                        self.notify(message);
                        // Revert optimistic playlist changes by reloading from the server.
                        self.backend.load_playlists();
                    }
                }
                BackendEvent::PlaylistSynced {
                    account_id,
                    generation,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.backend.load_playlists();
                }
                BackendEvent::LibraryChanged {
                    account_id,
                    generation,
                    id,
                    result,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.library_sync.linked = None;
                    let Some(added) = self.library_sync.pending.remove(&id) else {
                        continue;
                    };
                    match result {
                        Err(e) => {
                            if added {
                                self.s.library.remove(&id);
                                self.s.library_order.retain(|i| *i != id);
                            } else {
                                self.s.library.insert(id);
                            }
                            self.notify(e);
                        }
                        Ok(Some(a)) => {
                            let copy = self.cat.add_vk_audio(&a, &mut self.images);
                            self.s.confirm_like(id, copy, a.date);
                            self.library_sync.restart |= a.date.is_none();
                            self.catalog_dirty = true;
                            self.toast = Some((
                                "Трек добавлен в мою музыку".into(),
                                self.now,
                                Undo::Removed(copy),
                            ));
                        }
                        Ok(None) if added => {
                            self.library_sync.restart = true;
                        }
                        Ok(None) => {
                            self.s.library_order.retain(|i| *i != id);
                            self.s.library_dates.remove(&id);
                            self.s.library_aliases.retain(|_, to| *to != id);
                            self.toast = Some((
                                "Трек удалён из медиатеки".into(),
                                self.now,
                                Undo::Library(id),
                            ));
                        }
                    }
                    self.filters.dirty = true;
                    self.restart_library_if_ready();
                }
                BackendEvent::DownloadDone {
                    account_id,
                    generation,
                    track_id,
                    result,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.jobs.remove(&track_id);
                    match result {
                        Ok(path) => {
                            self.s.downloads.insert(track_id);
                            self.filters.dirty = true;
                            if let Some(t) = self.cat.tracks.get_mut(track_id) {
                                let _ = t;
                            }
                            let _ = path;
                            self.notify("Загрузка завершена");
                        }
                        Err(e) => {
                            self.notify(e);
                        }
                    }
                }
                BackendEvent::ArtistData {
                    account_id,
                    generation,
                    artist_index,
                    feed,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.artist_pending.remove(&artist_index);
                    if let Some(e) = error {
                        self.browse.artist_errors.insert(artist_index, e);
                        continue;
                    }
                    if artist_index >= self.cat.artists.len() {
                        continue;
                    }
                    if let Some(ar) = feed
                        .artists
                        .iter()
                        .find(|ar| self.cat.artist_vk.get(&artist_index) == Some(&ar.id))
                        .or_else(|| feed.artists.first())
                    {
                        self.cat.artist_vk.insert(artist_index, ar.id.clone());
                        self.cat
                            .artist_by_key
                            .insert(format!("id:{}", ar.id), artist_index);
                        self.cat.add_vk_artist(ar, &mut self.images);
                        self.browse.artist_bio.insert(artist_index, ar.bio.clone());
                    }
                    let mut blocks = self.resolve_blocks(feed);
                    blocks.retain(|b| {
                        b.title != "Ещё в разделе"
                            || !b.playlist_indices.is_empty()
                            || !b.album_indices.is_empty()
                    });
                    self.browse.artists.insert(artist_index, blocks);
                    self.catalog_dirty = true;
                    self.filters.dirty = true;
                }
                BackendEvent::AlbumTracks {
                    account_id,
                    generation,
                    album_index,
                    audios,
                    error,
                } => {
                    if generation != gen_id || account_id != self.active_account_id() {
                        continue;
                    }
                    self.album_pending.remove(&album_index);
                    self.albums_loaded.insert(album_index);
                    if let Some(e) = error {
                        self.notify(e);
                        continue;
                    }
                    let mut cover_updated = false;
                    for a in &audios {
                        let id = self.cat.add_vk_audio(a, &mut self.images);
                        if id != 0
                            && let Some(t) = self.cat.tracks.get(id)
                        {
                            // Ensure album index tracks stay grouped.
                            let _ = t.album;
                        }
                        if !cover_updated
                            && let Some(c) = a.cover_url.as_deref()
                            && let Some(art) = self.cat.remote_art.get(c).copied()
                            && let Some(album) = self.cat.albums.get_mut(album_index)
                        {
                            album.cover = art;
                            cover_updated = true;
                        }
                    }
                    self.catalog_dirty = true;
                    self.filters.dirty = true;
                }
                BackendEvent::Recording {
                    generation,
                    key,
                    recording,
                } => {
                    // Upgrade records in the 0.4.0 playback cache without
                    // issuing a separate metadata request for every entry.
                    if generation == gen_id
                        && let Some(&id) = self.cat.by_key.get(&key)
                        && let Some(src) =
                            self.cat.tracks.get_mut(id).and_then(|t| t.source.as_mut())
                        && src.recording != recording
                    {
                        src.recording = recording;
                        self.cat.recording_revision += 1;
                        self.catalog_dirty = true;
                    }
                }
                BackendEvent::StreamResolved {
                    generation,
                    track_id,
                    result,
                } => {
                    self.backend
                        .handle_stream_resolved(generation, track_id, result);
                }
            }
        }
        self.tick_search();
        // Throttled catalog cache persistence.
        if self.catalog_dirty && self.now - self.catalog_saved_at > 4.0 {
            self.queue_catalog_save();
        }
    }

    fn poll_login(&mut self, c: &Context, frame: &eframe::Frame) {
        let Some(login) = self.login.as_mut() else {
            return;
        };
        login.poll(&self.backend);
        if let Some((profile, bundle)) = login.take_success() {
            self.finish_login(profile, bundle);
            return;
        }
        let allow_cancel = login.adding;
        let now = self.now;
        let backend = &self.backend;
        let mut cancel = false;
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(c, |ui| {
                let r = ui.max_rect();
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut v = child(ui, r, "login-screen");
                cancel = login.ui(&mut v, backend, now, allow_cancel, self.shader, frame);
            });
        if cancel {
            self.login = None;
        }
        if let Some(l) = self.login.as_mut() {
            let _ = l.take_cancel();
        }
        c.request_repaint_after(Duration::from_millis(33));
    }

    fn motion(&self) -> bool {
        self.s.settings.motion && !self.s.settings.reduce
    }
    fn bg(&self) -> Color32 {
        self.colors().base()
    }
    fn colors(&self) -> Theme {
        self.theme_frame
            .clone()
            .unwrap_or_else(|| self.s.settings.colors(self.palette))
    }
    fn transition_theme(&mut self, c: &Context) {
        let mut target = self.s.settings.colors(self.palette);
        if self.previous_theme != self.s.settings.theme {
            self.theme_from = self.theme_frame.take().unwrap_or_else(|| target.clone());
            self.theme_time = self.now;
            self.previous_theme = self.s.settings.theme;
        }
        let t = ((self.now - self.theme_time) as f32 / self.duration(0.30)).clamp(0., 1.);
        if t < 1. && self.motion() {
            for (v, from) in target.rgb.iter_mut().zip(self.theme_from.rgb) {
                *v = hex(color(from).lerp_to_gamma(color(*v), t * t * (3. - 2. * t)));
            }
            c.request_repaint();
        }
        self.theme_frame = Some(target);
    }
    fn animation_rate(&self) -> f32 {
        2. * self.s.settings.speed.max(0.25)
    }
    fn close_panel(&mut self) {
        self.panel = 0;
        self.s.settings.auto_panel = false;
    }
    fn duration(&self, seconds: f32) -> f32 {
        if self.motion() {
            seconds / self.animation_rate()
        } else {
            0.001
        }
    }
    fn expand(&mut self) {
        self.full = true;

        self.last_activity = self.now;
        self.manual = false;
        self.lyric = usize::MAX;
        if (1..=4).contains(&self.panel) {
            self.full_tab = self.panel;
        }
    }
    fn open_artist_link(&mut self, slug: String, title: String, image: Option<String>) {
        let index = self.cat.add_vk_artist(
            &crate::vk::VkArtist {
                id: slug,
                name: title,
                photo_url: image,
                ..Default::default()
            },
            &mut self.images,
        );
        self.go(Page::Artist(index));
    }
    fn go(&mut self, p: Page) {
        if p!=Page::Settings && self.guard_settings(desktop::Intent::Go(p)){return}
        self.full = false;
        if p != self.s.page {
            self.back.push(self.s.page);
            self.forward.clear();
            self.change(p);
        }
    }
    fn change(&mut self, p: Page) {
        if p!=Page::Settings {self.desktop.original=None;}
        self.s.page = p;
        self.browse.detail = None;
        self.full = false;
        self.page_time = self.now;
        self.menu = None;
        self.filters.dirty = true;
        self.filters.selected.clear();
        self.filters.edit = false;
        self.binding = None;
        self.ensure_page_data(p);
    }
    /// Lazily requests server data required by a page (playlist tracks, search, etc.).
    fn ensure_page_data(&mut self, p: Page) {
        if !self.real {
            return;
        }
        match p {
            Page::Search => {
                if self.s.query.trim().is_empty() {
                    self.search_pending_at = None;
                    self.results.clear();
                    self.search_loading = false;
                    self.search_error = None;
                } else if self.last_query != self.s.query {
                    self.last_query = self.s.query.clone();
                    self.search_pending_at = Some(self.now);
                    self.search_loading = false;
                    self.results.clear();
                    self.search_artists.clear();
                    self.search_albums.clear();
                    self.search_playlists.clear();
                    self.search_error = None;
                }
            }
            Page::List(k) => {
                if let Some(pl) = self.s.playlists.get(k) {
                    let need =
                        pl.server_id.is_some() && !pl.loaded && !self.playlist_pending.contains(&k);
                    if need {
                        let owner = pl.owner_id.unwrap_or(self.active_account_id());
                        let pid = pl.server_id.unwrap_or(0);
                        let key = pl.access_key.clone();
                        self.playlist_pending.insert(k);
                        self.backend.load_playlist(k, owner, pid, key, 0, 300);
                    }
                }
            }
            Page::Artist(k) | Page::ArtistTracks(k) => {
                if let Some(ar) = self.cat.artists.get(k)
                    && self.artist_pending.insert(k)
                {
                    let vk_id = self
                        .cat
                        .artist_vk
                        .get(&k)
                        .cloned()
                        .or_else(|| {
                            self.cat
                                .tracks
                                .iter()
                                .filter(|t| t.artist == k)
                                .find_map(|t| t.source.as_ref()?.artist_id.clone())
                        })
                        .unwrap_or_default();
                    if !self.browse.artists.contains_key(&k) {
                        let cached = self
                            .cat
                            .tracks
                            .iter()
                            .enumerate()
                            .filter(|(i, t)| *i > 0 && t.artist == k)
                            .map(|(i, _)| i)
                            .collect::<Vec<_>>();
                        self.browse.artist_local.insert(k, cached);
                    }
                    self.browse.artist_errors.remove(&k);
                    self.backend.load_artist_data(k, vk_id, ar.name.clone());
                }
            }
            Page::Album(k) => {
                if k < self.cat.albums.len()
                    && !self.albums_loaded.contains(&k)
                    && !self.album_pending.contains(&k)
                    && let Some(album) = self.cat.albums.get(k)
                    && let (Some(album_id), Some(owner_id)) = (album.vk_id, album.vk_owner_id)
                {
                    self.album_pending.insert(k);
                    self.backend.load_album_tracks(k, owner_id, album_id, None);
                }
            }
            _ => {}
        }
    }
    fn navigate(&mut self, back: bool) {
        if !self.full && self.guard_settings(desktop::Intent::Navigate(back)){return}
        if self.full {
            self.full = false;
            return;
        }
        if back && self.browse.detail.take().is_some() {
            return;
        }
        if back {
            if let Some(p) = self.back.pop() {
                self.forward.push(self.s.page);
                self.change(p)
            } else {
                self.go(Page::Home)
            }
        } else if let Some(p) = self.forward.pop() {
            self.back.push(self.s.page);
            self.change(p)
        }
    }
    fn notify(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), self.now, Undo::None))
    }
    fn popup(&mut self, m: Menu, pos: Pos2) {
        self.menu = Some((m, pos));
        self.popup_state.open(self.now);
    }
    fn share(&mut self, u: &Ui, text: String) {
        u.ctx().copy_text(text);
        self.notify("Ссылка скопирована")
    }
    fn restart_library_if_ready(&mut self) {
        if self.library_sync.restart && !self.tracks_loading && self.library_sync.pending.is_empty()
        {
            self.library_sync.restart = false;
            self.tracks_loading = true;
            self.backend.load_tracks_page(0, 80);
        }
    }
    fn save_track(&mut self, id: usize) {
        if !self.real {
            if self.s.library.remove(&id) {
                self.toast = Some((
                    "Трек удалён из медиатеки".into(),
                    self.now,
                    Undo::Library(id),
                ))
            } else {
                self.s.library.insert(id);
                self.toast = Some((
                    "Трек добавлен в мою музыку".into(),
                    self.now,
                    Undo::Removed(id),
                ))
            }
            self.filters.dirty = true;
            return;
        }
        if self.s.duplicate_likes.contains(&id) {
            self.notify("Есть несколько копий. Выберите нужную в разделе «Мои треки»");
            return;
        }
        let id = self.s.library_id(id);
        if self.library_sync.pending.contains_key(&id) || self.backend.session.is_none() {
            return;
        }
        let Some(audio) = self.cat.vk_audio(id) else {
            self.notify("Эта композиция недоступна");
            return;
        };
        let add = !self.s.library.remove(&id);
        if add {
            self.s.prepend_like(id);
        } else if audio.owner_id != self.active_account_id() {
            self.s.library.insert(id);
            self.library_sync.restart = true;
            self.restart_library_if_ready();
            self.notify("Обновляем медиатеку VK");
            return;
        }
        self.library_sync.pending.insert(id, add);
        self.library_sync.restart |= self.tracks_loading;
        self.backend.library_change(id, audio, add);
        self.filters.dirty = true;
    }
    fn download(&mut self, id: usize) {
        if !self.real {
            self.filters.dirty = true;
            if self.s.downloads.remove(&id) {
                self.notify("Загрузка удалена");
                self.filters.dirty = true;
            } else if self.jobs.remove(&id).is_none() {
                self.jobs.insert(id, self.now);
                self.notify("Загрузка началась");
            }
            return;
        }
        if self.s.downloads.remove(&id) {
            self.filters.dirty = true;
            if self.real
                && let Some(a) = self.cat.vk_audio(id)
            {
                crate::backend::Backend::remove_cached_audio(a.owner_id, a.id);
            }
            self.notify("Загрузка удалена");
        } else if self.jobs.remove(&id).is_none() {
            if let Some(audio) = self.cat.vk_audio(id) {
                self.jobs.insert(id, self.now);
                self.notify("Загрузка началась");
                let req = self.backend.offline_download(id, audio);
                let _ = req;
            } else {
                self.notify("Эта композиция недоступна для загрузки");
            }
        }
    }
    fn start(&mut self, ids: Vec<usize>, index: usize, source: impl Into<String>) {
        if ids.len() <= index {
            self.notify("В подборке нет треков");
            return;
        }
        let source = source.into();
        if self.real && source != self.mix_source && source != "VK Микс" {
            self.mix_source.clear();
            self.mix_target = None;
            self.mix_id = "common".into();
        }
        self.queue_cache = None;
        if self.real {
            let id = ids[index];
            if id == 0 {
                return;
            }
            if self.mix_waiting {
                self.mix_request += 1;
                self.mix_waiting = false;
                self.mix_advance_on_append = false;
            }
            self.s.play.queue = Queue {
                ids,
                index,
                source: source.clone(),
                original: None,
            };
            self.s.play.pos = 0.0;
            self.s.play.error = None;
            self.s.play.playing = false;
            self.s.play.loading = true;
            self.backend.set_resume(0.0);
            self.s.play.duration = self
                .cat
                .tracks
                .get(id)
                .map(|t| t.length as f32)
                .unwrap_or(0.0);
            self.backend.load_current(id, &self.cat);
            if self.s.settings.auto_panel && self.panel == 0 {
                self.panel = 5;
            }
            self.manual = false;
            self.lyric = usize::MAX;
            return;
        }
        let p = &mut self.s.play;
        p.queue = Queue {
            ids,
            index,
            source,
            original: None,
        };
        self.engine.seek(p, 0.);
        p.playing = true;
        if self.s.settings.auto_panel && self.panel == 0 {
            self.panel = 5;
        }
        self.manual = false;
    }
    fn entity_mix(&mut self, source: String, mix_id: &str, key: String) {
        self.mix_request += 1;
        self.mix_source = source.clone();
        self.mix_id = mix_id.to_string();
        self.mix_target = Some(key.clone());
        self.mix_advance_on_append = false;
        self.mix_retry_at = 0.;
        self.mix_waiting = true;
        self.notify("Загружаем микс…");
        self.backend.load_mix(
            self.mix_request,
            source,
            Some(key),
            Some(self.mix_id.clone()),
            false,
            Default::default(),
            None,
        );
    }
    fn mix(&mut self, id: usize, name: impl Into<String>) {
        let name = name.into();
        if self.real {
            let Some(audio) = self.cat.vk_audio(id) else {
                self.notify("Эта композиция недоступна");
                return;
            };
            self.entity_mix(name, "track_mix", audio.key());
            return;
        }
        let mut ids = vec![id];
        let seed = self.s.mix.offset();
        ids.extend(
            (1..80)
                .map(|i| (id + seed + i * 17) % COUNT)
                .filter(|x| !self.s.hidden.contains(x) && *x != id),
        );
        self.start(ids, 0, name);
    }
    fn toggle(&mut self) {
        if self.real {
            self.backend.toggle_play(&mut self.s.play, &self.cat);
            return;
        }
        self.engine.toggle(&mut self.s.play)
    }
    fn step(&mut self, next: bool) {
        if self.real {
            if next
                && self.streaming_mix()
                && self.s.play.queue.index + 1 >= self.s.play.queue.ids.len()
            {
                self.refill_mix(true);
                return;
            }
            self.mix_advance_on_append = false;
            let q = &mut self.s.play.queue;
            let n = q.ids.len();
            if n == 0 {
                return;
            }
            let was_playing =
                self.s.play.playing || self.s.play.loading || self.backend.desired_playing;
            q.index = (q.index + if next { 1 } else { n - 1 }) % n;
            let id = q.ids[q.index];
            self.s.play.pos = 0.0;
            self.s.play.error = None;
            self.backend.set_resume(0.0);
            if was_playing || !self.s.play.loading {
                self.backend.load_current(id, &self.cat);
            }
            self.manual = false;
            self.lyric = usize::MAX;
            return;
        }
        self.engine.step(&mut self.s.play, next);
    }
    fn seek_real(&mut self, pos: f32) {
        if self.real {
            self.backend.seek(&mut self.s.play, pos);
        } else {
            self.engine.seek(&mut self.s.play, pos);
        }
    }
    fn open_edit(&mut self, k: Option<usize>) {
        self.edit = if let Some(i) = k {
            self.s.playlists[i].clone()
        } else {
            Playlist {
                name: String::new(),
                desc: String::new(),
                cover: if self.real {
                    crate::images::NO_ART
                } else {
                    48 + self.s.playlists.len() % 16
                },
                tracks: vec![],
                owned: true,
                server_id: None,
                owner_id: Some(self.active_account_id()),
                access_key: String::new(),
                total: 0,
                loaded: true,
            }
        };
        self.dialog = Some(Dialog::Edit(k));
        self.focus = Some("name");
    }
    fn toggle_fs(&mut self, c: &Context) {
        self.fs = !self.fs;
        c.send_viewport_cmd(ViewportCommand::Fullscreen(self.fs))
    }
    fn visual(&self, u: &Ui, r: Rect, kind: f32, radius: f32, palette: Palette) {
        if !u.is_rect_visible(r) {
            return;
        }
        let d = &self.s.settings.design;
        let speed = if kind == 0. { d.wave } else { 1. };
        let live = speed > 0. && self.motion() && (kind < 1.5 || self.s.settings.dynamic);
        let phase = if live {
            ((self.now * speed as f64) % 24.) as f32 * std::f32::consts::TAU / 24.
        } else {
            0.6
        };
        let on = self.s.play.playing && self.s.play.queue.source.contains("Микс");
        let intensity = u.ctx().animate_bool_with_time(Id::new("mixing"), on, 0.7);
        self.shader.draw(
            u,
            r,
            [phase, kind, intensity, radius],
            palette,
            [
                d.intensity,
                d.vivid,
                d.dim,
                if d.mix_color { 0.36 } else { 0. },
            ],
        );
        if live {
            u.ctx().request_repaint_after(Duration::from_millis(
                if !d.idle_save || u.input(|i| i.focused) {
                    8
                } else {
                    125
                },
            ));
        }
    }
    fn update_state(&mut self, c: &Context) {
        self.now = c.input(|i| i.time);
        if c.input(|i| !i.events.is_empty()) {
            self.last_activity = self.now;
        }
        if self.real {
            // System media keys / SMTC commands captured on the audio thread.
            for cmd in self.backend.take_media_commands() {
                match cmd {
                    crate::audio::MediaCommand::Play => {
                        if !self.s.play.playing && !self.s.play.loading {
                            self.toggle();
                        }
                    }
                    crate::audio::MediaCommand::Pause => {
                        if self.s.play.playing {
                            self.backend.pause();
                            self.s.play.playing = false;
                        }
                    }
                    crate::audio::MediaCommand::Toggle => self.toggle(),
                    crate::audio::MediaCommand::Next => self.step(true),
                    crate::audio::MediaCommand::Previous => self.step(false),
                    crate::audio::MediaCommand::Stop => {
                        self.backend.pause();
                        self.s.play.playing = false;
                        self.s.play.pos = 0.0;
                    }
                }
            }
            let tick = self.backend.sync_playback(&mut self.s.play, &self.cat);
            match tick {
                PlaybackTick::Ended => self.handle_track_ended(),
                PlaybackTick::Failed(msg) => {
                    self.filters.dirty = true;
                    self.notify(msg);
                }
                PlaybackTick::None => {}
            }
        } else {
            self.engine
                .update(&mut self.s.play, &self.cat, self.s.settings.auto);
        }
        let id = self.s.play.id();
        if self.last_id != id {
            self.providers = Default::default();
            self.queue_cache = None;
            self.old_cover = self.cat.cover(self.last_id);
            self.last_id = id;
            self.cover_time = self.now;
            self.manual = false;
            self.lyric = usize::MAX;
            if id != 0 || !self.real {
                self.browse.previous = self.s.history.iter().take(18).copied().collect();
                self.browse.changed = Some(self.now);
                self.s.history.retain(|&x| x != id);
                self.s.history.insert(0, id);
                self.s.history.truncate(500);
                self.filters.dirty |= self.s.page == Page::History;
            }
            if self.real
                && id != 0
                && let Some(track) = self.cat.tracks.get(id)
            {
                if let Some(src) = track.source.clone()
                    && !self.s.lyrics.contains_key(&id)
                {
                    self.providers = providers::Sources::waiting_for_vk(id);
                    self.backend.load_lyrics(id, src.lyrics_key());
                }
                self.s.play.duration = track.length as f32;
            }
        }
        self.images.update(c, self.s.settings.cache);
        let target = self
            .images
            .colors
            .get(&self.cat.cover(id))
            .copied()
            .unwrap_or(DEFAULT);
        let dt = if self.motion() {
            1. - (-c.input(|i| i.stable_dt) * 4.2).exp()
        } else {
            1.
        };
        let mut changing = false;
        for (a, b) in self
            .palette
            .iter_mut()
            .flatten()
            .zip(target.into_iter().flatten())
        {
            *a += (b - *a) * dt;
            changing |= (*a - b).abs() > 0.008;
        }
        if changing && !c.input(|i| i.viewport().minimized.unwrap_or(false)) {
            c.request_repaint_after(Duration::from_millis(16));
        }
        if !self.real && !self.jobs.is_empty() {
            let end = self.now;
            self.jobs.retain(|&i, t| {
                if end - *t > 2.6 {
                    self.s.downloads.insert(i);
                    self.filters.dirty = true;
                    false
                } else {
                    true
                }
            });
            if self.jobs.is_empty() {
                self.notify("Загрузка завершена")
            }
        }
        self.transition_theme(c);
        let s = &self.s.settings;
        c.data_mut(|d| d.insert_temp(Id::new("english"), s.language == 1));
        let zoom = self
            .review
            .as_ref()
            .and_then(|t| t.zoom(c))
            .unwrap_or(ZOOMS[s.design.zoom]);
        if (c.zoom_factor() - zoom).abs() > 0.01 {
            c.set_zoom_factor(zoom);
        }
        c.style_mut(|v| {
            let theme = self.colors();
            v.visuals.hyperlink_color = theme.accent();
            v.visuals.widgets.noninteractive.bg_stroke.color = glass((18. * theme.lines) as u8);
            v.visuals.widgets.active.fg_stroke.color = contrast(color(theme.rgb[7]), theme.base());
            v.visuals.widgets.inactive.fg_stroke.color =
                contrast(color(theme.rgb[8]), theme.base());
            v.visuals.extreme_bg_color = color(theme.rgb[1]).gamma_multiply(theme.opacity);
            v.override_font_id = Some(font(s.design.body, false));
            v.animation_time = self.duration(0.225);
        });
        if self.review.is_none() && self.desktop.original.is_none()
            && self.now - self.last_save > if self.s.play.playing { 12. } else { 5. }
        {
            self.storage.save(&self.s);
            self.last_save = self.now;
        }
        if self.storage.error.try_recv().is_ok() {
            self.notify("Ошибка сохранения настроек")
        }

    }

    pub(super) fn start_mix_id(&mut self, mix_id: String) {
        if !self.real {
            self.start_vk_mix();
            return;
        }
        self.mix_request += 1;
        let req = self.mix_request;
        self.mix_source = "VK Микс".into();
        self.mix_id = mix_id.clone();
        self.mix_target = None;
        self.mix_retry_at = 0.;
        self.mix_waiting = true;
        self.mix_advance_on_append = false;
        self.notify("Загружаем VK Микс…");
        self.backend.load_mix(
            req,
            "VK Микс".into(),
            None,
            Some(mix_id),
            false,
            Default::default(),
            self.browse.mix.options(&self.mix_id),
        );
    }

    pub(super) fn start_vk_mix(&mut self) {
        if !self.real {
            let ids: Vec<usize> = (0..80).map(|i| (i * 17) % COUNT).collect();
            self.start(ids, 0, "VK Микс");
            return;
        }
        self.start_mix_id("common".into());
    }

    fn streaming_mix(&self) -> bool {
        let source = &self.s.play.queue.source;
        source == "VK Микс" || (!self.mix_source.is_empty() && *source == self.mix_source)
    }
    fn refill_mix(&mut self, advance: bool) {
        self.mix_advance_on_append |= advance;
        if self.mix_waiting {
            return;
        }
        let q = &self.s.play.queue;
        let known = q
            .ids
            .iter()
            .filter_map(|&id| {
                self.cat
                    .tracks
                    .get(id)?
                    .source
                    .as_ref()
                    .map(|s| s.key.clone())
            })
            .collect();
        self.mix_request += 1;
        self.mix_waiting = true;
        self.backend.load_mix(
            self.mix_request,
            q.source.clone(),
            self.mix_target.clone(),
            Some(self.mix_id.clone()),
            true,
            known,
            self.browse.mix.options(&self.mix_id),
        );
    }
    fn handle_track_ended(&mut self) {
        if self.s.play.repeat == 2 {
            #[cfg(target_os = "linux")]
            {
                // mpv unloads the file on EOF, so a seek alone cannot repeat it.
                self.s.play.pos = 0.;
                self.backend.set_resume(0.);
                self.backend.load_current(self.s.play.id(), &self.cat);
            }
            #[cfg(not(target_os = "linux"))]
            self.backend.restart_current();
            return;
        }
        let q_len = self.s.play.queue.ids.len();
        if let Some(id) = self.s.play.queue.advance() {
            self.s.play.pos = 0.0;
            self.backend.set_resume(0.0);
            self.backend.load_current(id, &self.cat);
        } else if self.streaming_mix() {
            self.refill_mix(true);
        } else if self.s.play.repeat == 1 && q_len > 0 {
            self.s.play.queue.index = 0;
            let id = self.s.play.id();
            self.s.play.pos = 0.0;
            self.backend.set_resume(0.0);
            if id != 0 {
                self.backend.load_current(id, &self.cat);
            }
        } else {
            self.backend.desired_playing = false;
            self.s.play.playing = false;
            self.s.play.loading = false;
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, c: &Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        {
            for _ in 0..32 {
                if !gtk::events_pending() {
                    break;
                }
                gtk::main_iteration_do(false);
            }
            if self.video.is_some() || self.login.is_some() {
                c.request_repaint_after(Duration::from_millis(16));
            }
        }
        self.now = c.input(|i| i.time);
        self.desktop_frame(c);
        crate::diagnostics::set_enabled(self.s.settings.playback_log);
        if c.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::D)) {
            self.export_log();
        }
        self.poll_files(c);
        self.updates.poll();
        if self.login.is_some() {
            self.bulk = Default::default();
            self.discord.stop();
            self.poll_login(c, frame);
            if self.login.is_some() {
                self.update_prompt(c);
                return;
            }
            self.last_activity = self.now;
        }
        self.poll_titles();
        self.poll_library();
        self.poll_backend(c);
        if self.real && self.library_sync.pending.is_empty() {
            let state = (
                self.cat.tracks.len(),
                self.cat.recording_revision,
                self.s.library.len(),
            );
            if self.library_sync.linked != Some(state) {
                self.s.link_recordings(&self.cat);
                self.library_sync.linked = Some(state);
            }
        }
        self.update_state(c);
        if self.real
            && self.streaming_mix()
            && self.s.play.playing
            && !self.mix_waiting
            && self.now >= self.mix_retry_at
            && self.s.play.queue.index + 6 >= self.s.play.queue.ids.len()
        {
            self.refill_mix(false)
        }
        if self.real {
            self.discord.update(&self.backend.rt, &self.s, &self.cat);
        }
        if self.desktop.hidden || c.input(|i| i.viewport().minimized.unwrap_or(false)) {
            c.request_repaint_after(Duration::from_millis(500));
            return;
        }
        if self.review.is_some() {
            self.review_frame(c)
        }
        if self.review.as_ref().is_some_and(|t| t.login_preview()) {
            CentralPanel::default().frame(Frame::NONE).show(c, |u| {
                let mut screen = login::LoginUi::new(false, "review");
                u.disable();
                u.set_opacity(1.);
                screen.ui(u, &self.backend, self.now, false, self.shader, frame);
            });
            return;
        }
        if let Some(player) = self.video.as_mut() {
            if player.screen(c, frame) {
                self.video = None;
                c.request_repaint();
            }
            return;
        }
        self.keys(c);
        begin_tips(c);
        if !self.full && self.fs && self.mini != 0 {
            self.toggle_fs(c)
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(c, |u| {
                let r = u.max_rect();
                u.spacing_mut().item_spacing = Vec2::ZERO;
                u.scope_builder(UiBuilder::new().max_rect(r).id_salt("app"), |u| {
                    if self.menu.is_some() {
                        u.disable();
                        u.set_opacity(1.);
                    }
                    if self.mini > 0 {
                        self.mini_player(u, r)
                    } else {
                        let t = ease(c.animate_bool_with_time(
                            Id::new("expand-player"),
                            self.full,
                            self.duration(0.62),
                        ));
                        if t < 1. || !self.full {
                            let mut shell = child(u, r, "base-layer");
                            if self.full {
                                shell.disable();
                                shell.set_opacity(1.);
                            }
                            self.shell(&mut shell, r);
                        }
                        if t > 0. || self.full {
                            let mut layer = child(u, r, "full-layer");
                            if !self.full {
                                layer.disable();
                                layer.set_opacity(1.);
                            }
                            self.big_player(&mut layer, r, t);
                        }
                    }
                });
                if self.mini == 0 {
                    self.show_toast(u, r);
                    self.overlays(u, r);
                    if self.account_dialog {
                        self.accounts_modal(u, r);
                    }
                    end_tips(
                        c,
                        self.menu.is_some() || self.popup_state.fading() || self.dialog.is_some(),
                        self.now,
                        self.s.settings.design.tip_delay as f64 / 1000.,
                    );
                }
            });
        if self.dialog.is_none() && !self.account_dialog && self.mini == 0 {
            self.update_prompt(c);
        }
        self.s.settings.mode = self.panel;
        if self.s.play.playing
            || self.s.play.loading
            || self.toast.is_some()
            || !self.jobs.is_empty()
            || self.mix_waiting
            || self.tracks_loading
            || (self.real && self.search_loading)
        {
            c.request_repaint_after(Duration::from_millis(if c.input(|i| i.focused) {
                24
            } else {
                150
            }))
        } else {
            c.request_repaint_after(Duration::from_millis(if self.real { 120 } else { 500 }));
        }
    }
    fn raw_input_hook(&mut self, _: &Context, raw: &mut RawInput) {
        if let Some(test) = &self.review {
            test.events(raw)
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if self.review.is_none() {
            self.storage.save(&self.s)
        }
        if self.real {
            self.save_catalog_sync();
            self.backend.stop_playback();
            self.backend.engine.dispose();
        }
        if let Some(g) = gl {
            self.shader.destroy(g)
        }
    }
}

/// Validates a cached runtime catalog loaded from disk.
pub(super) fn sanitize_catalog(cat: &mut Catalog) {
    cat.real = true;
    for album in &mut cat.albums {
        if crate::vk::unknown_title(&album.name) {
            album.name = "Альбом".into();
        }
    }
    if cat.tracks.is_empty() || cat.artists.is_empty() || cat.albums.is_empty() {
        *cat = Catalog::empty();
    }
    if cat.next_art < 1_000_000 {
        cat.next_art = 1_000_000;
    }
    if cat.by_key.is_empty() {
        for (idx, t) in cat.tracks.iter().enumerate() {
            if let Some(src) = &t.source {
                cat.by_key.insert(src.key.clone(), idx);
            }
        }
    }
}

/// Repairs saved per-account state against the available runtime catalog.
pub(super) fn sanitize_state(s: &mut Saved, cat: &Catalog) {
    let n = cat.tracks.len();
    s.library.retain(|&id| id < n && id != 0);
    let mut seen = BTreeSet::new();
    s.library_order
        .retain(|i| s.library.contains(i) && seen.insert(*i));
    s.library_order.extend(s.library.difference(&seen).copied());
    s.library_aliases
        .retain(|from, to| *from < n && s.library.contains(to));
    s.downloads.retain(|&id| id < n && id != 0);
    s.hidden.retain(|&id| id < n && id != 0);
    s.history.retain(|&id| id < n && id != 0);
    for p in &mut s.playlists {
        if crate::vk::unknown_title(&p.name) {
            p.name = "Плейлист".into();
        }
        p.tracks.retain(|&id| id < n && id != 0);
    }
    let original_ok;
    {
        let q = &mut s.play.queue;
        q.ids.retain(|&id| id < n && id != 0);
        if q.ids.is_empty() {
            q.ids = vec![0];
            q.index = 0;
            q.original = None;
        }
        if q.index >= q.ids.len() {
            q.index = 0;
        }
        if let Some(o) = &mut q.original {
            o.retain(|&id| id < n && id != 0);
        }
        original_ok = q
            .original
            .as_ref()
            .is_some_and(|o| !o.is_empty() && o.len() == q.ids.len());
        if !original_ok {
            q.original = None;
        }
    }
    s.play.pos = if s.play.pos.is_finite() {
        s.play.pos.max(0.0)
    } else {
        0.0
    };
    s.play.playing = false;
    s.play.loading = false;
    s.play.error = None;
    s.play.duration = cat
        .tracks
        .get(s.play.id())
        .map(|t| t.length as f32)
        .unwrap_or(0.0);
    if s.play.duration > 0.0 && s.play.pos > s.play.duration {
        s.play.pos = 0.0;
    }
    s.play.volume = s.play.volume.clamp(0.0, 1.0);
    if s.play.repeat > 2 {
        s.play.repeat = 0;
    }
    match s.page {
        Page::Artist(k) | Page::ArtistTracks(k) if k >= cat.artists.len() => s.page = Page::Home,
        Page::Album(k) if k >= cat.albums.len() => s.page = Page::Home,
        Page::List(k) if k >= s.playlists.len() => s.page = Page::Lists,
        Page::Shelf(_) | Page::Station(_) | Page::Genre(_) | Page::Pair(_) | Page::Friends
            if cat.real && s.page != Page::Shelf(1) =>
        {
            s.page = Page::Home
        }
        Page::Shelf(i) if i >= SHELVES.len() => s.page = Page::Home,
        Page::Genre(k) if k >= 20 => s.page = Page::Home,
        Page::Pair(k) if k >= 6 => s.page = Page::Home,
        Page::Station(k) if k >= 100 => s.page = Page::Home,
        _ => {}
    }
    s.folders.retain(|&id, _| id < s.playlists.len());
    s.offsets.retain(|&id, _| id < n);
    s.marks.retain(|&id, _| id < n);
}

/// Converts VK lyrics into the stored Wavely formats (timed JSON cues or plain text).
pub(super) fn lyrics_to_store(lyrics: &crate::vk::VkLyrics) -> String {
    use crate::lyrics::Cue;
    if !lyrics.timestamps.is_empty() {
        let cues: Vec<Cue> = lyrics
            .timestamps
            .iter()
            .map(|t| Cue {
                text: t.line.clone(),
                start: Some(t.begin_ms as f32 / 1000.0),
                end: if t.end_ms > t.begin_ms {
                    Some(t.end_ms as f32 / 1000.0)
                } else {
                    None
                },
                anchors: Default::default(),
            })
            .collect();
        serde_json::to_string(&cues).unwrap_or_default()
    } else {
        lyrics.text.join("\n")
    }
}

#[cfg(test)]
mod provider_tests {
    use super::*;

    #[test]
    fn vk_lyrics_convert_to_timed_cues_and_plain_text() {
        let timed = crate::vk::VkLyrics {
            text: vec!["fallback".into()],
            timestamps: vec![crate::vk::VkLyricTimestamp {
                begin_ms: 1500,
                end_ms: 3200,
                line: "Первая строка".into(),
            }],
        };
        let stored = lyrics_to_store(&timed);
        let cues = crate::lyrics::parse(&stored);
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].text, "Первая строка");
        assert!((cues[0].start.unwrap() - 1.5).abs() < 0.001);
        assert!((cues[0].end.unwrap() - 3.2).abs() < 0.001);
        let plain = crate::vk::VkLyrics {
            text: vec!["line one".into(), "line two".into()],
            timestamps: vec![],
        };
        assert_eq!(lyrics_to_store(&plain), "line one\nline two");
    }

    #[test]
    fn demo_and_real_state_validation() {
        let mut demo = Saved::default();
        assert!(demo.valid());
        demo.play.queue.index = demo.play.queue.ids.len();
        assert!(!demo.valid());
        let real = Saved::empty();
        assert!(real.valid());
        assert!(real.library.is_empty() && real.playlists.is_empty());
    }
}
