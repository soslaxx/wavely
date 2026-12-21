use super::*;
use std::collections::HashMap;
use zbus::zvariant::{OwnedValue, Str};
type Meta = Arc<Mutex<(usize, TrackMeta)>>;
struct Controls {
    status: Arc<AudioStatus>,
    meta: Meta,
}
struct Root;
#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Wavely"
    }
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
}
#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Controls {
    fn play_pause(&self) {
        self.status.push_media_command(MediaCommand::Toggle)
    }
    fn play(&self) {
        self.status.push_media_command(MediaCommand::Play)
    }
    fn pause(&self) {
        self.status.push_media_command(MediaCommand::Pause)
    }
    fn stop(&self) {
        self.status.push_media_command(MediaCommand::Stop)
    }
    fn next(&self) {
        self.status.push_media_command(MediaCommand::Next)
    }
    fn previous(&self) {
        self.status.push_media_command(MediaCommand::Previous)
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        (self.status.position() * 1_000_000.) as i64
    }
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        match self.status.state() {
            EngineState::Playing => "Playing",
            EngineState::Idle | EngineState::Ended | EngineState::Error => "Stopped",
            _ => "Paused",
        }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let data = self.meta.lock().unwrap();
        let (id, t) = &*data;
        let mut map = HashMap::new();
        if *id == 0 {
            return map;
        }
        if let Some(url) = t
            .cover_url
            .as_ref()
            .filter(|url| url.starts_with("https://"))
        {
            map.insert("mpris:artUrl".into(), Str::from(url.clone()).into());
        }
        map.insert("xesam:title".into(), Str::from(t.title.clone()).into());
        map.insert("xesam:album".into(), Str::from(t.album.clone()).into());
        map.insert("mpris:length".into(), (t.duration_ms * 1000).into());
        if let Ok(path) =
            zbus::zvariant::ObjectPath::try_from(format!("/org/mpris/MediaPlayer2/track/{id}"))
        {
            map.insert("mpris:trackid".into(), path.into());
        }
        if let Ok(artists) =
            OwnedValue::try_from(zbus::zvariant::Value::from(vec![t.artist.clone()]))
        {
            map.insert("xesam:artist".into(), artists);
        }
        map
    }
}
pub(super) fn start(status: &Arc<AudioStatus>) -> Meta {
    let meta = Arc::new(Mutex::new((0, TrackMeta::default())));
    let metadata = meta.clone();
    let audio = status.clone();
    std::thread::spawn(move || {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            let _ = rt.block_on(serve(audio, metadata));
        }
    });
    meta
}
async fn serve(status: Arc<AudioStatus>, meta: Meta) -> zbus::Result<()> {
    let path = "/org/mpris/MediaPlayer2";
    let conn = zbus::connection::Builder::session()?
        .name(format!(
            "org.mpris.MediaPlayer2.wavely.instance{}",
            std::process::id()
        ))?
        .serve_at(path, Root)?
        .serve_at(
            path,
            Controls {
                status: status.clone(),
                meta: meta.clone(),
            },
        )?
        .build()
        .await?;
    let object = conn.object_server().interface::<_, Controls>(path).await?;
    let mut last = (EngineState::Idle, 0);
    while Arc::strong_count(&meta) > 2 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        let next = (status.state(), meta.lock().unwrap().0);
        if next.0 != last.0 {
            object
                .get()
                .await
                .playback_status_changed(object.signal_emitter())
                .await?;
        }
        if next.1 != last.1 {
            object
                .get()
                .await
                .metadata_changed(object.signal_emitter())
                .await?;
        }
        last = next;
    }
    Ok(())
}
