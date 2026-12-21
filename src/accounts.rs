//! Multi-account storage. Only profile metadata goes in accounts.json.
//! Tokens use Windows Credential Manager or Linux Secret Service.

use crate::vk::VkProfile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME")).join(".local/share")
        })
        .join("wavely")
}

#[cfg(not(target_os = "linux"))]
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default();
    base.join("Wavely")
}

pub fn account_data_dir(id: i64) -> PathBuf {
    data_dir().join("accounts").join(id.to_string())
}

/// Copies legacy `VKMusicDemo` state into the new `Wavely` directory once.
pub fn migrate_legacy_data() {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let old = base.join("VKMusicDemo");
    let new = data_dir();
    if !old.exists() || new.join("state.json").exists() {
        return;
    }
    if fs::create_dir_all(&new).is_ok()
        && let Ok(bytes) = fs::read(old.join("state.json"))
    {
        let _ = fs::write(new.join("state.json"), bytes);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AccountInfo {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub screen_name: String,
    pub photo: String,
    pub last_login: i64,
    pub last_used: i64,
    pub active: bool,
    pub needs_reauth: bool,
    pub has_session: bool,
}

impl AccountInfo {
    pub fn name(&self) -> String {
        let n = format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_string();
        if n.is_empty() {
            format!("Аккаунт {}", self.id)
        } else {
            n
        }
    }

    pub fn handle(&self) -> String {
        if !self.screen_name.is_empty() {
            format!("@{}", self.screen_name)
        } else {
            format!("id{}", self.id)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct AccountSecret {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub exchange_token: String,
    #[serde(default)]
    pub saved_at: i64,
    #[serde(default)]
    pub expires_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AccountStore {
    pub active_id: Option<i64>,
    pub device_id: String,
    pub accounts: Vec<AccountInfo>,
}

impl AccountStore {
    pub fn load() -> Self {
        let path = data_dir().join("accounts.json");
        let mut store: Self = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if store.device_id.is_empty() {
            store.device_id = generate_device_id();
            let _ = store.save();
        }
        store
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        let path = dir.join("accounts.json");
        let tmp = dir.join(format!("accounts.json.{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        fs::rename(&tmp, &path)
    }

    pub fn active(&self) -> Option<&AccountInfo> {
        self.active_id
            .and_then(|id| self.accounts.iter().find(|a| a.id == id))
            .or_else(|| self.accounts.first())
    }

    pub fn get(&self, id: i64) -> Option<&AccountInfo> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn upsert(&mut self, profile: &VkProfile) -> &mut AccountInfo {
        let now = now_ts();
        let idx = match self.accounts.iter().position(|a| a.id == profile.id) {
            Some(i) => {
                let a = &mut self.accounts[i];
                a.first_name = profile.first_name.clone();
                a.last_name = profile.last_name.clone();
                a.screen_name = profile.screen_name.clone();
                if !profile.photo.is_empty() {
                    a.photo = profile.photo.clone();
                }
                a.last_used = now;
                i
            }
            None => {
                self.accounts.push(AccountInfo {
                    id: profile.id,
                    first_name: profile.first_name.clone(),
                    last_name: profile.last_name.clone(),
                    screen_name: profile.screen_name.clone(),
                    photo: profile.photo.clone(),
                    last_login: now,
                    last_used: now,
                    active: false,
                    needs_reauth: false,
                    has_session: false,
                });
                self.accounts.len() - 1
            }
        };
        for (i, acc) in self.accounts.iter_mut().enumerate() {
            acc.active = i == idx;
        }
        let a = &mut self.accounts[idx];
        a.last_login = now;
        a.last_used = now;
        a.needs_reauth = false;
        a.has_session = true;
        self.active_id = Some(a.id);
        a
    }

    pub fn set_active(&mut self, id: i64) -> bool {
        if !self.accounts.iter().any(|a| a.id == id) {
            return false;
        }
        self.active_id = Some(id);
        let now = now_ts();
        for a in &mut self.accounts {
            a.active = a.id == id;
            if a.active {
                a.last_used = now;
            }
        }
        true
    }

    pub fn mark_expired(&mut self, id: i64) {
        if let Some(a) = self.accounts.iter_mut().find(|a| a.id == id) {
            a.needs_reauth = true;
            a.has_session = false;
        }
    }

    pub fn remove(&mut self, id: i64) {
        self.accounts.retain(|a| a.id != id);
        if self.active_id == Some(id) {
            self.active_id = self
                .accounts
                .iter()
                .max_by_key(|a| a.last_used)
                .map(|a| a.id);
            let active = self.active_id;
            for a in &mut self.accounts {
                a.active = Some(a.id) == active;
            }
        }
        let _ = delete_secret(id);
        let _ = fs::remove_file(account_data_dir(id).join("state.json"));
        let _ = fs::remove_dir_all(account_data_dir(id));
    }

    pub fn touch(&mut self, id: i64) {
        if let Some(a) = self.accounts.iter_mut().find(|a| a.id == id) {
            a.last_used = now_ts();
        }
    }
}

pub fn generate_device_id() -> String {
    use rand::RngCore;
    let mut rng = rand::rng();
    let a = rng.next_u64();
    let mut b = [0u8; 16];
    rng.fill_bytes(&mut b);
    let hex_b: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{a:016x}:{hex_b}")
}

fn cred_target(id: i64) -> String {
    format!("Wavely/account/{id}")
}

static CREDENTIAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub fn store_secret(id: i64, secret: &AccountSecret) -> Result<(), String> {
    let _guard = CREDENTIAL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    write_secret(id, secret)
}
/// Never recreate a logged-out account or overwrite a newer sign-in.
pub fn replace_secret(id: i64, expected: &str, secret: &AccountSecret) -> Result<bool, String> {
    let _guard = CREDENTIAL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !read_secret(id).is_some_and(|s| s.access_token == expected) {
        return Ok(false);
    }
    write_secret(id, secret)?;
    Ok(true)
}
fn write_secret(id: i64, secret: &AccountSecret) -> Result<(), String> {
    let json = serde_json::to_string(secret).map_err(|e| e.to_string())?;
    cred_write(&cred_target(id), &json)
}

pub fn read_secret(id: i64) -> Option<AccountSecret> {
    let raw = cred_read(&cred_target(id))?;
    serde_json::from_str(&raw).ok()
}

pub fn delete_secret(id: i64) -> Result<(), String> {
    let _guard = CREDENTIAL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    cred_delete(&cred_target(id))
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn cred_write(target: &str, secret: &str) -> Result<(), String> {
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredWriteW,
    };
    use windows::core::PWSTR;
    let mut target_w = wide(target);
    let mut user_w = wide("wavely");
    let mut blob = secret.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Flags: Default::default(),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target_w.as_mut_ptr()),
        Comment: PWSTR(std::ptr::null_mut()),
        LastWritten: Default::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: PWSTR(std::ptr::null_mut()),
        UserName: PWSTR(user_w.as_mut_ptr()),
    };
    unsafe { CredWriteW(&cred, 0) }.map_err(|e| format!("Credential Manager: {e}"))
}

#[cfg(windows)]
fn cred_read(target: &str) -> Option<String> {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredFree, CredReadW};
    use windows::core::PCWSTR;
    let target_w = wide(target);
    let mut pcred: *mut windows::Win32::Security::Credentials::CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(
            PCWSTR(target_w.as_ptr()),
            CRED_TYPE_GENERIC,
            None,
            &mut pcred,
        )
        .ok()?;
    }
    if pcred.is_null() {
        return None;
    }
    let out = unsafe {
        let cred = &*pcred;
        let slice =
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
        let s = String::from_utf8_lossy(slice).to_string();
        CredFree(pcred as *const std::ffi::c_void);
        s
    };
    Some(out)
}

#[cfg(windows)]
fn cred_delete(target: &str) -> Result<(), String> {
    use windows::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
    use windows::core::PCWSTR;
    let target_w = wide(target);
    unsafe { CredDeleteW(PCWSTR(target_w.as_ptr()), CRED_TYPE_GENERIC, None) }
        .map_err(|e| format!("Credential Manager: {e}"))
}

#[cfg(target_os = "linux")]
fn cred_write(target: &str, secret: &str) -> Result<(), String> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let msg = "Не удалось сохранить вход. Проверьте secret-tool и разблокируйте связку ключей.";
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=Wavely VK",
            "application",
            "wavely",
            "account",
            target,
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| msg)?;
    let sent = child.stdin.take().unwrap().write_all(secret.as_bytes());
    if child.wait().is_ok_and(|s| s.success()) && sent.is_ok() {
        Ok(())
    } else {
        Err(msg.into())
    }
}
#[cfg(target_os = "linux")]
fn cred_read(target: &str) -> Option<String> {
    let out = std::process::Command::new("secret-tool")
        .args(["lookup", "application", "wavely", "account", target])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}
#[cfg(target_os = "linux")]
fn cred_delete(target: &str) -> Result<(), String> {
    let out = std::process::Command::new("secret-tool")
        .args(["clear", "application", "wavely", "account", target])
        .output();
    if out.is_ok_and(|o| o.status.success()) {
        Ok(())
    } else {
        Err("Не удалось удалить ключ Wavely".into())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn cred_write(_target: &str, _secret: &str) -> Result<(), String> {
    Err("Windows Credential Manager недоступен".into())
}
#[cfg(not(any(windows, target_os = "linux")))]
fn cred_read(_target: &str) -> Option<String> {
    None
}
#[cfg(not(any(windows, target_os = "linux")))]
fn cred_delete(_target: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn probe_windows_credential_manager_roundtrip() {
        let target = "Wavely/test/probe";
        let payload = r#"{"access_token":"probe-token","saved_at":1}"#;
        cred_write(target, payload).expect("cred write");
        let read = cred_read(target).expect("cred read");
        assert_eq!(read, payload);
        cred_delete(target).expect("cred delete");
        assert!(cred_read(target).is_none());
        println!("credential manager roundtrip ok");
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires an unlocked test keyring"]
fn linux_keyring_roundtrip() {
    let key = format!("wavely-test-{}", std::process::id());
    cred_write(&key, "test-value").unwrap();
    assert_eq!(cred_read(&key).as_deref(), Some("test-value"));
    cred_delete(&key).unwrap();
    assert!(cred_read(&key).is_none());
}
