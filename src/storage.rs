use crate::accounts::{account_data_dir, data_dir, migrate_legacy_data};
use crate::model::Saved;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, mpsc};

fn legacy_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("VKMusicDemo")
        .join("state.json")
}

fn global_path() -> PathBuf {
    data_dir().join("settings.json")
}

fn account_path(account_id: i64) -> PathBuf {
    account_data_dir(account_id).join("state.json")
}

/// Global (account-independent) fields: appearance, hotkeys, window, profiles.
fn global_copy(s: &Saved) -> Saved {
    let mut g = Saved::empty();
    g.settings = s.settings.clone();
    g.themes = s.themes.clone();
    g.profiles = s.profiles.clone();
    g.folders = s.folders.clone();
    g.folder_names = s.folder_names.clone();
    g
}

fn merge_global(s: &mut Saved, g: &Saved) {
    s.settings = g.settings.clone();
    s.themes = g.themes.clone();
    s.profiles = g.profiles.clone();
    s.folders = g.folders.clone();
    s.folder_names = g.folder_names.clone();
    s.settings.migrate();
}

fn read_state(path: &PathBuf) -> Option<Saved> {
    let bytes = fs::read(path).ok()?;
    let state = decode(&bytes)?;
    state.valid().then_some(state)
}

/// Review/demo mode keeps the original legacy demo state for UI regression tests.
pub fn load_demo() -> Saved {
    read_state(&legacy_path()).unwrap_or_default()
}

/// Loads the global preferences (migrating legacy settings once).
pub fn load_initial() -> Saved {
    migrate_legacy_data();
    let mut state = Saved::empty();
    if let Some(g) = read_state(&global_path()) {
        merge_global(&mut state, &g);
    } else if let Some(legacy) = read_state(&legacy_path()) {
        let g = global_copy(&legacy);
        let _ = fs::create_dir_all(data_dir());
        if fs::write(global_path(), serde_json::to_vec(&g).unwrap_or_default()).is_ok() {
            merge_global(&mut state, &g);
        }
    }
    state
}

fn catalog_path(account_id: i64) -> PathBuf {
    account_data_dir(account_id).join("catalog.json")
}

/// Loads the cached runtime catalog of an account (for instant startup and offline use).
pub fn load_catalog(account_id: i64) -> Option<crate::model::Catalog> {
    let bytes = fs::read(catalog_path(account_id)).ok()?;
    let cat: crate::model::Catalog = serde_json::from_slice(&bytes).ok()?;
    Some(cat)
}

/// Saves the runtime catalog of an account.
pub fn save_catalog(account_id: i64, cat: &crate::model::Catalog) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(cat)?;
    write_atomic(&catalog_path(account_id), &bytes)
}

/// Loads the isolated state of an account, merged with global preferences.
pub fn load_account(account_id: i64) -> Saved {
    let global = read_state(&global_path());
    let mut state = read_state(&account_path(account_id)).unwrap_or_else(Saved::empty);
    if let Some(g) = global {
        merge_global(&mut state, &g);
    }
    state
}

enum Msg {
    Save { account: i64, state: Saved },
    Flush,
}

pub struct Storage {
    tx: mpsc::Sender<Msg>,
    worker: Option<std::thread::JoinHandle<()>>,
    account: Arc<AtomicI64>,
    pub error: mpsc::Receiver<String>,
}

fn write_atomic(path: &PathBuf, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)
}

impl Storage {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<Msg>();
        let (err, error) = mpsc::channel();
        let account = Arc::new(AtomicI64::new(0));
        let worker_account = account.clone();
        let worker = std::thread::spawn(move || {
            let mut last_global = Vec::new();
            let mut last_account: Vec<(i64, Vec<u8>)> = Vec::new();
            while let Ok(msg) = rx.recv() {
                match msg {
                    Msg::Flush => break,
                    Msg::Save { account, state } => {
                        let mut save = || -> std::io::Result<()> {
                            let g = global_copy(&state);
                            let gb = serde_json::to_vec(&g)?;
                            if gb != last_global {
                                write_atomic(&global_path(), &gb)?;
                                last_global = gb;
                            }
                            if account > 0 {
                                let ab = serde_json::to_vec(&state)?;
                                let known = last_account
                                    .iter()
                                    .any(|(id, b)| *id == account && *b == ab);
                                if !known {
                                    write_atomic(&account_path(account), &ab)?;
                                    last_account.retain(|(id, _)| *id != account);
                                    last_account.push((account, ab));
                                }
                            }
                            Ok(())
                        };
                        if let Err(e) = save() {
                            let _ = err.send(e.to_string());
                        }
                    }
                }
            }
            let _ = worker_account.load(Ordering::Relaxed);
        });
        Self {
            tx,
            worker: Some(worker),
            account,
            error,
        }
    }
    pub fn set_account(&self, account_id: i64) {
        self.account.store(account_id, Ordering::Relaxed);
    }
    pub fn account(&self) -> i64 {
        self.account.load(Ordering::Relaxed)
    }
    pub fn save(&self, s: &Saved) {
        let _ = self.tx.send(Msg::Save {
            account: self.account.load(Ordering::Relaxed),
            state: s.clone(),
        });
    }
}
impl Drop for Storage {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Flush);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
    }
}
fn decode(bytes: &[u8]) -> Option<Saved> {
    let mut root: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    if let Some(settings) = root.get_mut("settings") {
        let legacy = settings.get("layout_version").is_none();
        // Deserialize each suspect field in isolation, including collections and option types.
        // On the normal path the entire configuration is decoded in one pass.
        if serde_json::from_value::<crate::model::AppSettings>(settings.clone()).is_err() {
            fn recover<T: serde::de::DeserializeOwned>(obj: &mut serde_json::Value) {
                if let Some(fields) = obj.as_object_mut() {
                    fields.retain(|name, v| {
                        serde_json::from_value::<T>(serde_json::json!({(name): v})).is_ok()
                    });
                }
            }
            if let Some(d) = settings.get_mut("design") {
                recover::<crate::config::Design>(d);
            }
            recover::<crate::model::AppSettings>(settings);
            if !settings.is_object() {
                *settings = serde_json::json!({});
            }
        }
        if legacy {
            settings["layout_version"] = 0.into();
        }
    }
    let mut state: Saved = match serde_json::from_value(root.clone()) {
        Ok(s) => s,
        Err(_) => {
            let obj = root.as_object_mut()?;
            for name in [
                "themes",
                "profiles",
                "lyrics",
                "marks",
                "offsets",
                "folders",
                "folder_names",
            ] {
                if let Some(field) = obj.get(name)
                    && serde_json::from_value::<Saved>(serde_json::json!({(name):field})).is_err()
                {
                    obj.remove(name);
                }
            }
            serde_json::from_value(root).ok()?
        }
    };
    state.offsets.retain(|_, t| (-100..=100).contains(t));
    state
        .folders
        .retain(|&id, name| id < state.playlists.len() && state.folder_names.contains(name));
    state.themes.retain(|t| t.valid());
    state.settings.migrate();
    Some(state)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_and_closed_panel_migrate_once() {
        let mut s = Saved::default().settings;
        s.layout_version = 2;
        s.speed = 2.;
        s.mode = 0;
        s.migrate();
        assert_eq!(s.speed, 1.);
        assert!(!s.auto_panel);
        s.speed = 2.;
        s.auto_panel = true;
        s.migrate();
        assert_eq!(s.speed, 2.);
        assert!(s.auto_panel);
    }
    #[test]
    fn roundtrip() {
        let mut s = Saved::default();
        s.library.remove(&0);
        s.playlists[0].name = "Рок".into();
        let other: Saved = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(other.valid());
        assert_eq!(other.library.len(), 4641);
        assert_eq!(other.playlists[0].name, "Рок");
    }

    #[test]
    fn settings_survive_upgrade_and_bad_value() {
        let mut json = serde_json::to_value(Saved::default()).unwrap();
        let s = &mut json["settings"];
        s["layout_version"] = 1.into();
        s["scale"] = 3.into();
        s["design"]["size"] = 1000.into();
        s["design"]["nav"] = 2.into();
        s["design"]["glow"] = "broken".into();
        s["design"]["gap"] = 9.into();
        s["design"]["chosen"] = "oops".into();
        s["design"]["lyric_colors"] = serde_json::json!([1, "bad"]);
        let saved = decode(&serde_json::to_vec(&json).unwrap()).unwrap();
        let restored = decode(&serde_json::to_vec(&saved).unwrap()).unwrap();
        let d = restored.settings.design;
        assert_eq!(d.size, 38.);
        assert_eq!(d.zoom, 5);
        assert!(d.glow);
        assert_eq!(d.gap, 9.);
        assert_eq!(d.nav, 2);
    }
}
