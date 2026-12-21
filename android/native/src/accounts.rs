use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct Secret {
    pub access_token: String,
    pub exchange_token: String,
    pub saved_at: i64,
    pub expires_at: i64,
}
pub static STORE: LazyLock<Mutex<HashMap<i64, Secret>>> = LazyLock::new(Default::default);
pub fn now_ts() -> i64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn read_secret(id: i64) -> Option<Secret> {
    STORE.lock().unwrap().get(&id).cloned()
}
pub fn replace_secret(id: i64, prev: &str, s: &Secret) -> Result<bool, String> {
    let mut map = STORE.lock().unwrap();
    if map.get(&id).is_some_and(|k| k.access_token == prev) {
        map.insert(id, s.clone());
        Ok(true)
    } else {
        Ok(false)
    }
}
