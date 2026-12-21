//! Check once at startup. Only explicit confirmation can start an installation.
use eframe::egui::Context;
use reqwest::{blocking::Client, redirect::Policy};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/soslaxx/wavely/releases/latest";
const ROOT: &str = "https://github.com/soslaxx/wavely/releases/download";
#[cfg(target_os = "linux")]
fn asset() -> &'static str {
    if std::env::var_os("APPIMAGE").is_some() {
        "Wavely-x86_64.AppImage"
    } else if std::path::Path::new("/etc/arch-release").exists() {
        "wavely-x86_64.pkg.tar.zst"
    } else if std::path::Path::new("/etc/debian_version").exists() {
        "wavely-amd64.deb"
    } else {
        "wavely-x86_64.rpm"
    }
}
#[cfg(not(target_os = "linux"))]
fn asset() -> &'static str {
    ASSET
}
#[cfg(any(test, not(target_os = "linux")))]
const ASSET: &str = if cfg!(target_arch = "aarch64") {
    "Wavely-Setup-arm64.exe"
} else {
    "Wavely-Setup-x64.exe"
};
const NETWORK: &str = "Не удалось проверить обновления";
const INVALID: &str = "Не удалось проверить файл обновления";
const SAVE: &str = "Не удалось сохранить обновление";
const DOWNLOAD: &str = "Не удалось скачать обновление";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}
#[derive(Clone, Debug)]
pub struct Update {
    pub version: Version,
    url: String,
    size: u64,
    digest: String,
}

fn select(release: Release, current: &Version, asset: &str) -> Result<Option<Update>> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = release.tag_name;
    let version = Version::parse(tag.strip_prefix('v').ok_or(INVALID)?).map_err(|_| INVALID)?;
    if !version.pre.is_empty() || !version.build.is_empty() || version <= *current {
        return Ok(None);
    }
    let a = release
        .assets
        .into_iter()
        .find(|a| a.name == asset)
        .ok_or("Нет сборки для этого компьютера")?;
    let url = format!("{ROOT}/{tag}/{asset}");
    let digest = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or(INVALID)?;
    if a.browser_download_url != url
        || !(1..=128 * 1024 * 1024).contains(&a.size)
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID);
    }
    Ok(Some(Update {
        version,
        url,
        size: a.size,
        digest: digest.to_ascii_lowercase(),
    }))
}

fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("Wavely/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(8))
        .redirect(Policy::custom(|p| {
            if p.previous().len() < 5
                && p.url().scheme() == "https"
                && matches!(
                    p.url().host_str(),
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                p.follow()
            } else {
                p.stop()
            }
        }))
        .build()
        .map_err(|_| NETWORK)
}
fn check(current: &Version) -> Result<Option<Update>> {
    let resp = client()?
        .get(API)
        .timeout(Duration::from_secs(15))
        .send()
        .map_err(|_| NETWORK)?;
    if !resp.status().is_success() {
        return Err(NETWORK);
    }
    let release: Release = serde_json::from_reader(resp.take(1024 * 1024)).map_err(|_| NETWORK)?;
    #[cfg(target_os = "linux")]
    if !release.assets.iter().any(|a| a.name == asset()) {
        return Ok(None);
    }
    select(release, current, asset())
}

fn copy_verified(mut input: impl Read, mut out: impl Write, u: &Update) -> Result<()> {
    let mut sha = Sha256::new();
    let mut total = 0;
    let mut buf = [0u8; 65536];
    loop {
        let n = input.read(&mut buf).map_err(|_| DOWNLOAD)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > u.size {
            return Err(INVALID);
        }
        sha.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|_| SAVE)?;
    }
    if total != u.size || format!("{:x}", sha.finalize()) != u.digest {
        return Err(INVALID);
    }
    Ok(())
}
fn path(version: &Version) -> PathBuf {
    crate::accounts::data_dir()
        .join("updates")
        .join(format!("{version}-{}", asset()))
}
fn download(u: &Update, dest: PathBuf) -> Result<PathBuf> {
    let dir = dest.parent().ok_or(SAVE)?;
    if !dir.is_absolute() {
        return Err(SAVE);
    }
    std::fs::create_dir_all(dir).map_err(|_| SAVE)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| SAVE)?;
    let response = client()?
        .get(&u.url)
        .timeout(Duration::from_secs(150))
        .send()
        .map_err(|_| DOWNLOAD)?;
    if response.status() != 200 {
        return Err(DOWNLOAD);
    }
    copy_verified(response, &mut tmp, u)?;
    tmp.as_file().sync_all().map_err(|_| SAVE)?;
    tmp.persist(&dest).map_err(|_| SAVE)?;
    Ok(dest)
}

#[cfg(windows)]
fn install(u: &Update) -> Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};
    use windows_sys::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        core::w,
    };
    let exe = download(u, path(&u.version))?;
    // Deny writes and replacement while checking and opening the installer.
    let mut lock = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&exe)
        .map_err(|_| SAVE)?;
    copy_verified(&mut lock, std::io::sink(), u)?;
    let file: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: all non-null strings are NUL-terminated UTF-16 and live through this call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("open"),
            file.as_ptr(),
            w!("/SP- /SILENT /NORESTART /WAVELYUPDATE=1"),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("Установка не запущена");
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn install(u: &Update) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let file = download(u, path(&u.version))?;
    if file.extension().is_some_and(|s| s == "AppImage") {
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| SAVE)?;
    }
    std::process::Command::new("xdg-open")
        .arg(file.parent().ok_or(SAVE)?)
        .status()
        .map_err(|_| SAVE)?
        .success()
        .then_some(())
        .ok_or("Не удалось открыть папку обновлений")
}
#[cfg(not(any(windows, target_os = "linux")))]
fn install(_: &Update) -> Result<()> {
    Err("Только для Windows")
}

#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Update),
    Installing,
    Launched,
    Error(&'static str),
}
#[derive(Default)]
pub struct Updater {
    pub state: State,
    pub prompt: bool,
    pending: Option<Receiver<Result<State>>>,
}
impl Updater {
    pub fn new(enabled: bool, ctx: &Context) -> Self {
        let mut this = Self::default();
        if enabled {
            this.check_now(ctx)
        }
        this
    }
    fn run(&mut self, ctx: &Context, job: impl FnOnce() -> Result<State> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("wavely-release".into())
            .spawn(move || {
                let _ = tx.send(job());
                ctx.request_repaint();
            });
    }
    pub fn check_now(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        self.state = State::Checking;
        self.run(ctx, || {
            let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| INVALID)?;
            let old = path(&current);
            if old.is_absolute() {
                let _ = std::fs::remove_file(old);
            }
            Ok(check(&current)?.map_or(State::Current, State::Available))
        })
    }
    pub fn accept(&mut self, ctx: &Context) {
        let State::Available(u) = &self.state else {
            return;
        };
        let u = u.clone();
        self.state = State::Installing;
        self.run(ctx, move || {
            install(&u)?;
            Ok(State::Launched)
        })
    }
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(NETWORK),
        };
        self.pending = None;
        self.prompt =
            matches!(result, Ok(State::Available(_))) || matches!(self.state, State::Installing);
        self.state = result.unwrap_or_else(State::Error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TEST_PACKAGES: [&str; 6] = [
        "Wavely-Setup-x64.exe",
        "Wavely-Setup-arm64.exe",
        "wavely-amd64.deb",
        "wavely-x86_64.rpm",
        "wavely-x86_64.pkg.tar.zst",
        "Wavely-x86_64.AppImage",
    ];
    fn sample(tag: &str) -> Release {
        let assets = TEST_PACKAGES
            .map(|name| Asset {
                name: name.into(),
                size: 3,
                digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
                browser_download_url: format!("{ROOT}/{tag}/{name}"),
            })
            .into();
        Release {
            tag_name: tag.into(),
            prerelease: false,
            draft: false,
            assets,
        }
    }
    #[test]
    fn stable_newer_only() {
        let v = Version::new(0, 4, 9);
        for tag in ["v0.4.8", "v0.4.9", "v0.4.10-beta.1"] {
            assert!(select(sample(tag), &v, ASSET).unwrap().is_none())
        }
        let mut draft = sample("v1.0.0");
        draft.draft = true;
        assert!(select(draft, &v, ASSET).unwrap().is_none());
        for a in TEST_PACKAGES {
            let update = select(sample("v0.4.10"), &v, a).unwrap().unwrap();
            assert!(update.url.ends_with(a));
            assert!(copy_verified(&b"abc"[..], std::io::sink(), &update).is_ok());
            for bad in ["abcd", "abd", "ab"] {
                assert!(copy_verified(bad.as_bytes(), std::io::sink(), &update).is_err())
            }
        }
    }
    #[test]
    fn refuses_wrong_url_or_missing_digest() {
        let mut r = sample("v1.0.0");
        r.assets[0].browser_download_url = "https://example.org/setup.exe".into();
        r.assets[1].digest = None;
        assert!(select(r, &Version::new(0, 4, 4), ASSET).is_err());
    }
    #[test]
    fn declining_never_installs_or_reopens() {
        let mut service = Updater::default();
        let (tx, rx) = mpsc::channel();
        service.pending = Some(rx);
        let u = select(sample("v1.0.0"), &Version::new(0, 4, 4), ASSET)
            .unwrap()
            .unwrap();
        tx.send(Ok(State::Available(u))).unwrap();
        service.poll();
        assert!(service.prompt);
        service.prompt = false;
        service.poll();
        assert!(
            !service.prompt
                && service.pending.is_none()
                && matches!(service.state, State::Available(_))
        );
    }
    #[test]
    #[ignore = "downloads the latest public Windows installer without launching it"]
    fn verify_public_installer() {
        let u = check(&Version::new(0, 0, 0)).unwrap().unwrap();
        let dir = tempfile::tempdir().unwrap();
        download(&u, dir.path().join(ASSET)).unwrap();
        println!("{} {}", u.version, u.size);
    }
}
