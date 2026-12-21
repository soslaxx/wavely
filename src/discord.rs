//! Local Discord IPC. Only send the public metadata of the current track.
use serde_json::{Value, json};
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::watch,
    time::{sleep, timeout},
};

pub const DEFAULT_ID: &str = "1583850316351283345";
#[derive(Default)]
pub struct Presence {
    worker: Option<watch::Sender<Option<Value>>>,
    status: Arc<AtomicU8>,
    last: Option<(usize, i64, u32, bool, Option<String>)>,
}
fn text(s: &str) -> String {
    let mut value = s.trim().to_owned();
    while value.len() > 125 {
        value.pop();
    }
    if value.chars().count() < 2 {
        value.push_str(" ♪");
    }
    value
}
fn activity(
    title: &str,
    artist: &str,
    start: i64,
    len: u32,
    cover: Option<&str>,
    track: Option<(i64, i64)>,
    english: bool,
) -> Value {
    let mut v =
        json!({"type":2,"details":text(title),"state":text(artist),"timestamps":{"start":start}});
    if len > 0 {
        v["timestamps"]["end"] = json!(start + len as i64);
    }
    if let Some(url) = cover.filter(|s| s.starts_with("https://") && s.len() <= 256) {
        v["assets"] = json!({"large_image":url,"large_text":text(title)});
    }
    let mut buttons = vec![];
    if let Some((owner, id)) = track.filter(|(o, i)| *o != 0 && *i > 0) {
        let url = format!("https://vk.ru/audio{owner}_{id}");
        buttons.push(json!({"label":if english{"Listen on VK"}else{"Слушать в VK"},"url":url}));
    }
    buttons.push(json!({"label":if english{"Wavely on GitHub"}else{"Wavely на GitHub"},"url":"https://github.com/soslaxx/wavely"}));
    v["buttons"] = json!(buttons);
    v
}
impl Presence {
    pub fn status(&self) -> &'static str {
        match self.status.load(Ordering::Relaxed) {
            1 => "Подключение к Discord…",
            2 => "Discord подключён",
            3 => "Статус обновлён",
            4 => "Discord недоступен · повторим подключение",
            5 => "Discord отклонил статус",
            _ => "Статус скрыт",
        }
    }
    pub fn stop(&mut self) {
        if let Some(tx) = self.worker.take() {
            let _ = tx.send(None);
        }
        *self = Self::default();
    }
    pub fn update(
        &mut self,
        rt: &tokio::runtime::Runtime,
        s: &crate::model::Saved,
        cat: &crate::model::Catalog,
    ) {
        if !s.discord_enabled {
            if self.worker.is_some() {
                self.stop()
            }
            return;
        }
        if self.worker.is_none() {
            let (tx, rx) = watch::channel(None);
            self.worker = Some(tx);
            rt.spawn(run(DEFAULT_ID.to_string(), rx, self.status.clone()));
        }
        let id = s.play.id();
        let tx = self.worker.as_ref().unwrap();
        if !s.play.playing || s.play.loading || id == 0 || id >= cat.tracks.len() {
            if self.last.take().is_some() {
                let _ = tx.send(None);
            }
            return;
        }
        let track = &cat.tracks[id];
        // A fixed origin lets Discord advance the clock locally, including while minimized.
        let start = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            - s.play.pos as f64)
            .round() as i64;
        let len = if s.play.duration > 0. {
            s.play.duration.round() as u32
        } else {
            track.length
        };
        let english = s.settings.language == 1;
        let cover = track.source.as_ref().and_then(|v| v.cover_url.as_deref());
        let key = track.source.as_ref().map(|v| (v.owner_id, v.audio_id));
        if self.last.as_ref().is_some_and(|(i, t, d, e, img)| {
            *i == id
                && (start - *t).abs() <= 1
                && *d == len
                && *e == english
                && img.as_deref() == cover
        }) {
            return;
        }
        self.last = Some((id, start, len, english, cover.map(String::from)));
        let _ = tx.send(Some(activity(
            &track.title,
            cat.artist(id),
            start,
            len,
            cover,
            key,
            english,
        )));
    }
}
async fn send(w: &mut (impl AsyncWrite + Unpin), op: u32, v: &Value) -> io::Result<()> {
    let buf = serde_json::to_vec(v)?;
    let mut frame = Vec::with_capacity(buf.len() + 8);
    frame.extend(op.to_le_bytes());
    frame.extend((buf.len() as u32).to_le_bytes());
    frame.extend(buf);
    w.write_all(&frame).await
}
async fn read(r: &mut (impl AsyncRead + Unpin)) -> io::Result<(u32, Value)> {
    let op = r.read_u32_le().await?;
    let len = r.read_u32_le().await?;
    if len > 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut buf = vec![0; len as usize];
    r.read_exact(&mut buf).await?;
    Ok((op, serde_json::from_slice(&buf)?))
}
#[cfg(windows)]
async fn connect(app: &str) -> io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;
    for i in 0..10 {
        if let Ok(mut pipe) = ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{i}")) {
            send(&mut pipe, 0, &json!({"v":1,"client_id":app})).await?;
            let (op, reply) = read(&mut pipe).await?;
            if op == 1 && reply["evt"] == "READY" {
                return Ok(pipe);
            }
        }
    }
    Err(io::ErrorKind::NotConnected.into())
}
fn command(n: usize, v: Option<Value>) -> Value {
    json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":v},"nonce":n.to_string()})
}
#[cfg(target_os = "linux")]
async fn connect(app: &str) -> io::Result<tokio::net::UnixStream> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .ok_or(io::ErrorKind::NotConnected)?;
    connect_in(&base, app).await
}
#[cfg(target_os = "linux")]
async fn connect_in(base: &std::path::Path, app: &str) -> io::Result<tokio::net::UnixStream> {
    for folder in ["", "app/com.discordapp.Discord", "snap.discord"] {
        for i in 0..10 {
            if let Ok(mut pipe) =
                tokio::net::UnixStream::connect(base.join(folder).join(format!("discord-ipc-{i}")))
                    .await
            {
                send(&mut pipe, 0, &json!({"v":1,"client_id":app})).await?;
                let (op, reply) = read(&mut pipe).await?;
                if op == 1 && reply["evt"] == "READY" {
                    return Ok(pipe);
                }
            }
        }
    }
    Err(io::ErrorKind::NotConnected.into())
}
#[cfg(any(windows, target_os = "linux"))]
async fn run(app: String, mut rx: watch::Receiver<Option<Value>>, status: Arc<AtomicU8>) {
    let mut nonce = 0;
    while rx.has_changed().is_ok() {
        status.store(1, Ordering::Relaxed);
        if let Ok(Ok(stream)) = timeout(Duration::from_secs(4), connect(&app)).await {
            let (mut r, mut w) = tokio::io::split(stream);
            status.store(2, Ordering::Relaxed);
            let mut update = rx.borrow().is_some();
            // Keep the frame reader alive across watch updates so a partial header is never lost.
            'client: loop {
                let reply = read(&mut r);
                tokio::pin!(reply);
                loop {
                    if update {
                        nonce += 1;
                        let current = rx.borrow_and_update().clone();
                        if !matches!(
                            timeout(
                                Duration::from_secs(3),
                                send(&mut w, 1, &command(nonce, current))
                            )
                            .await,
                            Ok(Ok(()))
                        ) {
                            break 'client;
                        }
                        update = false;
                    }
                    tokio::select! {
                    changed=rx.changed()=>{if changed.is_err(){let _=send(&mut w,1,&command(nonce+1,None)).await;return}update=true;}
                    msg=&mut reply=>{match msg{
                    Ok((3,v))=>if send(&mut w,4,&v).await.is_err(){break 'client},
                    Ok((1,v))=>{status.store(if v["evt"]=="ERROR"{5}else if v["data"].is_null(){2}else{3},Ordering::Relaxed);},
                    _=>break 'client
                    }break;}
                    }
                }
            }
        }
        status.store(4, Ordering::Relaxed);
        tokio::select! {_=sleep(Duration::from_secs(8))=>{},v=rx.changed()=>if v.is_err(){return}}
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
async fn run(_: String, _: watch::Receiver<Option<Value>>, status: Arc<AtomicU8>) {
    status.store(4, Ordering::Relaxed);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn activity_and_clear() {
        let (mut a, mut b) = tokio::io::duplex(8192);
        for data in [
            Some(activity("Пример", "Артист", 100, 200, None, None, false)),
            None,
        ] {
            let msg = command(1, data.clone());
            send(&mut a, 1, &msg).await.unwrap();
            let (op, v) = read(&mut b).await.unwrap();
            assert_eq!(op, 1);
            if data.is_some() {
                assert_eq!(v["args"]["activity"]["timestamps"]["end"], 300);
            } else {
                assert!(v["args"]["activity"].is_null());
            }
        }
    }
    #[test]
    fn localized_links_and_art() {
        for (en, label) in [(true, "Wavely on GitHub"), (false, "Wavely на GitHub")] {
            let v = activity(
                "Track",
                "Artist",
                100,
                200,
                Some("https://example.org/cover.jpg"),
                Some((-12, 123)),
                en,
            );
            assert_eq!(v["buttons"][0]["url"], "https://vk.ru/audio-12_123");
            assert_eq!(v["buttons"][1]["label"], label);
            assert_eq!(v["assets"]["large_image"], "https://example.org/cover.jpg");
            assert_eq!(v["timestamps"]["start"], 100);
        }
    }
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn linux_discord_handshake() {
        let dir = tempfile::tempdir().unwrap();
        let server = tokio::net::UnixListener::bind(dir.path().join("discord-ipc-1")).unwrap();
        let peer = async {
            let (mut socket, _) = server.accept().await.unwrap();
            let (op, hello) = read(&mut socket).await.unwrap();
            assert_eq!(op, 0);
            assert_eq!(hello["client_id"], DEFAULT_ID);
            send(&mut socket, 1, &json!({"evt":"READY"})).await.unwrap();
        };
        let (client, ()) = tokio::join!(connect_in(dir.path(), DEFAULT_ID), peer);
        client.unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn discord_handshake_only() {
        assert!(matches!(
            timeout(Duration::from_secs(5), connect(DEFAULT_ID)).await,
            Ok(Ok(_))
        ));
    }
}
