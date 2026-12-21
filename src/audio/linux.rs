//! mpv has a private socket pair. The signed stream URL never appears in argv.
use super::*;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Command, Stdio},
    time::Duration,
};

mod mpris;
struct Player {
    child: Child,
    socket: UnixStream,
    events: mpsc::Receiver<Value>,
    _file: Option<tempfile::NamedTempFile>,
    generation: u64,
    advancing: bool,
    opened: bool,
    playing: bool,
}
impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Player {
    fn send(&mut self, v: Value) -> std::io::Result<()> {
        writeln!(self.socket, "{}", json!({"command":v}))
    }
    fn open(
        source: AudioSource,
        generation: u64,
        volume: f32,
        mute: bool,
        playing: bool,
    ) -> std::io::Result<Self> {
        let (socket, peer) = UnixStream::pair()?;
        socket.set_write_timeout(Some(Duration::from_secs(2)))?;
        let (url, file) = match source {
            AudioSource::Uri(s) => (s, None),
            AudioSource::Mp3(bytes) => {
                let mut f = tempfile::Builder::new().suffix(".mp3").tempfile()?;
                f.write_all(&bytes)?;
                (f.path().to_string_lossy().into_owned(), Some(f))
            }
        };
        let mut cmd = Command::new("mpv");
        cmd.args([
            "--no-config",
            "--idle=yes",
            "--no-video",
            "--no-terminal",
            "--no-ytdl",
            "--no-input-default-bindings",
            "--no-input-terminal",
            "--no-resume-playback",
            "--audio-display=no",
            "--network-timeout=20",
            "--input-ipc-client=fd://0",
        ]);
        #[cfg(test)]
        cmd.arg("--ao=null");
        let reader = socket.try_clone()?;
        let child = cmd
            .stdin(Stdio::from(OwnedFd::from(peer)))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let (tx, events) = mpsc::channel();
        let mut p = Self {
            child,
            socket,
            events,
            _file: file,
            generation,
            advancing: false,
            opened: false,
            playing,
        };
        std::thread::Builder::new()
            .name("mpv-events".into())
            .spawn(move || {
                for line in BufReader::new(reader).lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str::<Value>(&line)
                        && tx.send(v).is_err()
                    {
                        break;
                    }
                }
            })?;
        for (idx, key) in ["time-pos", "duration", "paused-for-cache"]
            .iter()
            .enumerate()
        {
            p.send(json!(["observe_property", idx + 1, key]))?;
        }
        p.send(json!(["set_property", "volume", volume * 100.]))?;
        p.send(json!(["set_property", "mute", mute]))?;
        p.send(json!(["set_property", "pause", !playing]))?;
        p.send(json!(["loadfile", url, "replace"]))?;
        Ok(p)
    }
    fn poll(&mut self, s: &AudioStatus) -> std::io::Result<()> {
        if s.generation() != self.generation
            || matches!(s.state(), EngineState::Ended | EngineState::Error)
        {
            return Ok(());
        }
        while let Ok(e) = self.events.try_recv() {
            let normal = if self.playing {
                EngineState::Playing
            } else {
                EngineState::Paused
            };
            match e["event"].as_str() {
                Some("file-loaded") => {
                    self.opened = true;
                    s.opened_seq.fetch_add(1, Ordering::Release);
                    s.set_state(normal);
                    diagnostics::audio(self.generation, "media_opened");
                }
                Some("playback-restart") if self.opened => s.set_state(normal),
                Some("property-change") if self.opened => match e["name"].as_str() {
                    Some("time-pos") => {
                        if let Some(sec) = e["data"].as_f64() {
                            if sec > 0. && !self.advancing {
                                self.advancing = true;
                                diagnostics::audio(self.generation, "position_advancing");
                            }
                            s.position_ms.store((sec * 1000.) as i64, Ordering::Relaxed);
                        }
                    }
                    Some("duration") => {
                        if let Some(sec) = e["data"].as_f64() {
                            s.duration_ms.store((sec * 1000.) as i64, Ordering::Relaxed);
                        }
                    }
                    Some("paused-for-cache") if self.playing => s.set_state(if e["data"] == true {
                        EngineState::Buffering
                    } else {
                        normal
                    }),
                    _ => {}
                },
                Some("end-file") if e["reason"] == "eof" => {
                    s.position_ms.store(0, Ordering::Relaxed);
                    s.set_state(EngineState::Ended);
                    s.ended_seq.fetch_add(1, Ordering::Release);
                    break;
                }
                Some("end-file" | "shutdown") => return Err(std::io::Error::other("mpv stopped")),
                _ => {}
            }
        }
        if self.child.try_wait()?.is_some() {
            return Err(std::io::Error::other("mpv exited"));
        }
        Ok(())
    }
}
pub(super) fn run(rx: mpsc::Receiver<AudioCmd>, s: Arc<AudioStatus>) {
    let media = mpris::start(&s);
    let mut eq = String::new();
    let mut player: Option<Player> = None;
    let (mut volume, mut mute, mut playing) = (1., false, false);
    loop {
        let cmd = match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(AudioCmd::Dispose) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(cmd) => Some(cmd),
            Err(_) => None,
        };
        let result = match cmd {
            Some(AudioCmd::Load {
                generation,
                track_id,
                source,
                meta,
            }) => {
                if generation != s.generation() {
                    continue;
                }
                player = None;
                *media.lock().unwrap() = (track_id, meta);
                Player::open(source, generation, volume, mute, playing).map(|mut p| {
                    if !eq.is_empty() {
                        let _ = p.send(json!(["set_property", "af", eq]));
                    }
                    player = Some(p)
                })
            }
            Some(AudioCmd::Stop) => {
                player = None;
                playing = false;
                *media.lock().unwrap() = (0, TrackMeta::default());
                s.position_ms.store(0, Ordering::Relaxed);
                s.set_state(EngineState::Idle);
                Ok(())
            }
            Some(cmd) => {
                let v = match cmd {
                    AudioCmd::Equalizer(bands) => {
                        eq = [100, 600, 3000, 10000]
                            .into_iter()
                            .zip(bands)
                            .filter(|(_, db)| db.abs() > 0.01)
                            .map(|(f, db)| format!("lavfi=[equalizer=f={f}:t=o:w=1.5:g={db}]"))
                            .collect::<Vec<_>>()
                            .join(",");
                        json!(["set_property", "af", eq])
                    }
                    AudioCmd::SetVolume(n) => {
                        volume = n;
                        json!(["set_property", "volume", 100. * n])
                    }
                    AudioCmd::SetMuted(m) => {
                        mute = m;
                        json!(["set_property", "mute", m])
                    }
                    AudioCmd::Play | AudioCmd::Pause => {
                        playing = matches!(cmd, AudioCmd::Play);
                        if let Some(p) = player.as_mut() {
                            p.playing = playing;
                            if p.opened
                                && s.generation() == p.generation
                                && matches!(
                                    s.state(),
                                    EngineState::Paused
                                        | EngineState::Playing
                                        | EngineState::Buffering
                                )
                            {
                                s.set_state(if playing {
                                    EngineState::Playing
                                } else {
                                    EngineState::Paused
                                });
                            }
                        }
                        json!(["set_property", "pause", !playing])
                    }
                    AudioCmd::Seek(pos) => {
                        s.position_ms.store((pos * 1000.) as i64, Ordering::Relaxed);
                        json!(["seek", pos, "absolute+exact"])
                    }
                    _ => continue,
                };
                player.as_mut().map_or(Ok(()), |p| p.send(v))
            }
            None => player.as_mut().map_or(Ok(()), |p| p.poll(&s)),
        };
        if result.is_err() {
            player = None;
            if s.state() == EngineState::Resolving {
                continue;
            }
            *s.error.lock().unwrap() = Some(
                "Не удалось воспроизвести трек. Проверьте mpv и устройство вывода звука.".into(),
            );
            s.set_state(EngineState::Error);
            s.failed_seq.fetch_add(1, Ordering::Release);
        }
    }
}

#[test]
fn mpv_transport() {
    let audio = NativeAudioEngine::start();
    let status = audio.status();
    let wait = |check: &dyn Fn() -> bool| {
        for _ in 0..150 {
            if check() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        panic!(
            "mpv {:?} at {} {:?}",
            status.state(),
            status.position(),
            status.error()
        );
    };
    let mut frame = vec![0; 417];
    frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
    for id in 1..=2 {
        audio.open(
            id,
            id as usize,
            AudioSource::Mp3(frame.repeat(200)),
            TrackMeta::default(),
        );
        audio.play();
        wait(&|| status.state() == EngineState::Playing && status.position() > 0.1);
        audio.pause();
        wait(&|| status.state() == EngineState::Paused);
        audio.seek(4.5);
        wait(&|| status.position() > 4.);
        audio.play();
        wait(&|| status.ended_seq() == id);
    }
    assert_eq!(status.failed_seq(), 0);
    audio.dispose();
}
