//! Native Windows audio engine built on `Windows.Media.Playback.MediaPlayer`.
//!
//! No FFmpeg or external processes are involved: VK stream URLs are opened by
//! `MediaSource.CreateFromUri` + `MediaPlaybackItem.Create` and decoded by the
//! system media stack. A dedicated thread owns the `MediaPlayer`; the UI talks to
//! it through commands and reads lock-free status atomics.

use crate::diagnostics;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum EngineState {
    Idle = 0,
    Resolving = 1,
    Loading = 2,
    Buffering = 3,
    Playing = 4,
    Paused = 5,
    Seeking = 6,
    Ended = 7,
    Error = 8,
}

impl EngineState {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Resolving,
            2 => Self::Loading,
            3 => Self::Buffering,
            4 => Self::Playing,
            5 => Self::Paused,
            6 => Self::Seeking,
            7 => Self::Ended,
            8 => Self::Error,
            _ => Self::Idle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Resolving => "Resolving",
            Self::Loading => "Loading",
            Self::Buffering => "Buffering",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Seeking => "Seeking",
            Self::Ended => "Ended",
            Self::Error => "Error",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaCommand {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
}

#[derive(Clone, Debug, Default)]
pub struct TrackMeta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration_ms: i64,
}

pub enum AudioSource {
    Uri(String),
    Mp3(Vec<u8>),
}

enum AudioCmd {
    Load {
        generation: u64,
        track_id: usize,
        source: AudioSource,
        meta: TrackMeta,
    },
    Play,
    Pause,
    Stop,
    #[cfg(test)]
    InterruptSession,
    Seek(f64),
    SetVolume(f32),
    SetMuted(bool),
    Equalizer([f32; 5]),
    Dispose,
}

/// Lock-free status shared between the audio thread and the UI.
pub struct AudioStatus {
    state: AtomicU8,
    position_ms: AtomicI64,
    duration_ms: AtomicI64,
    generation: AtomicU64,
    track_id: AtomicU64,
    ended_seq: AtomicU64,
    failed_seq: AtomicU64,
    opened_seq: AtomicU64,
    error: Mutex<Option<String>>,
    media_cmds: Mutex<VecDeque<MediaCommand>>,
}

impl Default for AudioStatus {
    fn default() -> Self {
        Self {
            state: AtomicU8::new(EngineState::Idle as u8),
            position_ms: AtomicI64::new(0),
            duration_ms: AtomicI64::new(0),
            generation: AtomicU64::new(0),
            track_id: AtomicU64::new(0),
            ended_seq: AtomicU64::new(0),
            failed_seq: AtomicU64::new(0),
            opened_seq: AtomicU64::new(0),
            error: Mutex::new(None),
            media_cmds: Mutex::new(VecDeque::new()),
        }
    }
}

impl AudioStatus {
    pub fn state(&self) -> EngineState {
        EngineState::from_u8(self.state.load(Ordering::Acquire))
    }
    pub fn position(&self) -> f64 {
        self.position_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }
    pub fn duration(&self) -> f64 {
        self.duration_ms.load(Ordering::Relaxed) as f64 / 1000.0
    }
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
    pub fn track_id(&self) -> usize {
        self.track_id.load(Ordering::Acquire) as usize
    }
    pub fn ended_seq(&self) -> u64 {
        self.ended_seq.load(Ordering::Acquire)
    }
    pub fn failed_seq(&self) -> u64 {
        self.failed_seq.load(Ordering::Acquire)
    }
    pub fn opened_seq(&self) -> u64 {
        self.opened_seq.load(Ordering::Acquire)
    }
    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }
    pub fn take_media_commands(&self) -> Vec<MediaCommand> {
        self.media_cmds
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }
    pub fn push_media_command(&self, cmd: MediaCommand) {
        if let Ok(mut q) = self.media_cmds.lock() {
            if q.len() < 16 {
                q.push_back(cmd);
            }
        }
    }
    pub fn set_state(&self, state: EngineState) {
        if self.state.swap(state as u8, Ordering::AcqRel) != state as u8 {
            diagnostics::record(diagnostics::Event::State {
                play: self.generation(),
                state,
            });
        }
    }
}

#[derive(Clone)]
pub struct NativeAudioEngine {
    tx: mpsc::Sender<AudioCmd>,
    pub status: Arc<AudioStatus>,
}

impl NativeAudioEngine {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let status = Arc::new(AudioStatus::default());
        let thread_status = status.clone();
        if std::thread::Builder::new()
            .name("wavely-audio".into())
            .spawn(move || engine_thread(rx, thread_status))
            .is_err()
        {
            diagnostics::audio(0, "audio_thread_unavailable");
        }
        Self { tx, status }
    }

    pub fn load(&self, generation: u64, track_id: usize, url: String, meta: TrackMeta) {
        self.open(generation, track_id, AudioSource::Uri(url), meta);
    }

    pub fn open(&self, generation: u64, track_id: usize, source: AudioSource, meta: TrackMeta) {
        self.status.generation.store(generation, Ordering::Release);
        self.status.set_state(EngineState::Loading);
        self.status
            .track_id
            .store(track_id as u64, Ordering::Release);
        self.status.position_ms.store(0, Ordering::Relaxed);
        self.status
            .duration_ms
            .store(meta.duration_ms, Ordering::Relaxed);
        if let Ok(mut e) = self.status.error.lock() {
            *e = None;
        }
        let _ = self.tx.send(AudioCmd::Load {
            generation,
            track_id,
            source,
            meta,
        });
    }

    pub fn status(&self) -> &Arc<AudioStatus> {
        &self.status
    }

    /// Marks a new load request as resolving before the stream URL is known.
    pub fn mark_resolving(&self, generation: u64, track_id: usize, duration_ms: i64) {
        self.status.generation.store(generation, Ordering::Release);
        self.status.set_state(EngineState::Resolving);
        self.status
            .track_id
            .store(track_id as u64, Ordering::Release);
        self.status.position_ms.store(0, Ordering::Relaxed);
        self.status
            .duration_ms
            .store(duration_ms.max(0), Ordering::Relaxed);
        if let Ok(mut e) = self.status.error.lock() {
            *e = None;
        }
    }

    /// Reports a resolution/load error without touching the player.
    pub fn fail(&self, message: &str) {
        if let Ok(mut e) = self.status.error.lock() {
            *e = Some(message.to_string());
        }
        self.status.set_state(EngineState::Error);
    }

    pub fn play(&self) {
        let _ = self.tx.send(AudioCmd::Play);
    }
    #[cfg(test)]
    pub fn interrupt_session(&self) {
        self.tx.send(AudioCmd::InterruptSession).unwrap();
    }
    pub fn pause(&self) {
        let _ = self.tx.send(AudioCmd::Pause);
    }
    pub fn stop(&self) {
        let _ = self.tx.send(AudioCmd::Stop);
    }
    pub fn seek(&self, seconds: f64) {
        let _ = self.tx.send(AudioCmd::Seek(seconds.max(0.0)));
    }
    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(AudioCmd::SetVolume(v.clamp(0.0, 1.0)));
    }
    pub fn set_muted(&self, muted: bool) {
        let _ = self.tx.send(AudioCmd::SetMuted(muted));
    }
    pub fn equalizer(&self, bands: [f32; 5]) {
        let _ = self.tx.send(AudioCmd::Equalizer(bands));
    }
    pub fn dispose(&self) {
        let _ = self.tx.send(AudioCmd::Dispose);
    }

    pub fn take_media_commands(&self) -> Vec<MediaCommand> {
        self.status.take_media_commands()
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
    use windows::Media::Core::MediaSource;
    use windows::Media::Playback::{
        MediaCommandEnablingRule, MediaPlaybackCommandManager,
        MediaPlaybackCommandManagerNextReceivedEventArgs,
        MediaPlaybackCommandManagerPauseReceivedEventArgs,
        MediaPlaybackCommandManagerPlayReceivedEventArgs,
        MediaPlaybackCommandManagerPreviousReceivedEventArgs, MediaPlaybackItem,
        MediaPlaybackState, MediaPlayer, MediaPlayerAudioCategory, MediaPlayerFailedEventArgs,
    };
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    };
    use windows::Storage::Streams::RandomAccessStreamReference;
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    use windows::core::{HSTRING, IInspectable};

    use windows::Media::Audio::{
        AudioGraph, AudioGraphSettings, EqualizerEffectDefinition, MediaSourceAudioInputNode,
    };
    struct Filter {
        graph: AudioGraph,
        input: MediaSourceAudioInputNode,
        effect: EqualizerEffectDefinition,
        ended: Arc<std::sync::atomic::AtomicBool>,
    }
    impl Drop for Filter {
        fn drop(&mut self) {
            let _ = self.graph.Stop();
            let _ = self.graph.Close();
        }
    }
    impl Filter {
        fn create(source: &MediaSource, eq: [f32; 5], gain: f64) -> windows::core::Result<Self> {
            let settings =
                AudioGraphSettings::Create(windows::Media::Render::AudioRenderCategory::Media)?;
            let graph = AudioGraph::CreateAsync(&settings)?.get()?.Graph()?;
            let out = graph
                .CreateDeviceOutputNodeAsync()?
                .get()?
                .DeviceOutputNode()?;
            let input = graph
                .CreateMediaSourceAudioInputNodeAsync(source)?
                .get()?
                .Node()?;
            input.AddOutgoingConnection(&out)?;
            input.SetOutgoingGain(gain)?;
            let effect = EqualizerEffectDefinition::Create(&graph)?;
            let ended = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let done = ended.clone();
            input.MediaSourceCompleted(&TypedEventHandler::<
                MediaSourceAudioInputNode,
                IInspectable,
            >::new(move |_, _| {
                done.store(true, Ordering::Release);
                Ok(())
            }))?;
            let filter = Self {
                graph,
                input,
                effect,
                ended,
            };
            filter.adjust(eq)?;
            use windows::core::Interface;
            let def: windows::Media::Effects::IAudioEffectDefinition = filter.effect.cast()?;
            filter.input.EffectDefinitions()?.Append(&def)?;
            Ok(filter)
        }
        fn adjust(&self, eq: [f32; 5]) -> windows::core::Result<()> {
            let bands = self.effect.Bands()?;
            for (i, hz) in [100., 600., 3000., 10000.].into_iter().enumerate() {
                let band = bands.GetAt(i as u32)?;
                band.SetFrequencyCenter(hz)?;
                band.SetBandwidth(1.5)?;
                band.SetGain(10f64.powf(eq[i].clamp(-12., 12.) as f64 / 20.))?;
            }
            Ok(())
        }
        fn seek(&self, seconds: f64) {
            self.ended.store(false, Ordering::Release);
            let _ = self.input.Seek(TimeSpan {
                Duration: (seconds * 1e7) as i64,
            });
        }
    }

    #[test]
    #[ignore = "requires a Windows output device"]
    fn graph_equalizer_plays_and_seeks() {
        use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.unwrap();
        let stream = InMemoryRandomAccessStream::new().unwrap();
        let writer = DataWriter::new().unwrap();
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x64]);
        writer.WriteBytes(&frame.repeat(150)).unwrap();
        stream
            .WriteAsync(&writer.DetachBuffer().unwrap())
            .unwrap()
            .get()
            .unwrap();
        stream.Seek(0).unwrap();
        let source = MediaSource::CreateFromStream(&stream, &HSTRING::from("audio/mpeg")).unwrap();
        let f = Filter::create(&source, [-12., 0., 6., 12., 0.], 0.).unwrap();
        f.graph.Start().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        assert!(now_ms(f.input.Position().unwrap()) > 20);
        f.adjust([0.; 5]).unwrap();
        f.seek(1.7);
        std::thread::sleep(std::time::Duration::from_millis(450));
        assert!(now_ms(f.input.Position().unwrap()) > 1400);
    }
    struct Events {
        opened: Arc<AtomicU64>,
        ended: Arc<AtomicU64>,
        failed: Arc<AtomicU64>,
        status: Arc<AudioStatus>,
    }

    struct PlayerCtx {
        player: MediaPlayer,
        smtc: Option<SystemMediaTransportControls>,
        last_smtc_status: i32,
        opened_seen: u64,
        ended_seen: u64,
        failed_seen: u64,
        opened: Arc<AtomicU64>,
        ended: Arc<AtomicU64>,
        failed: Arc<AtomicU64>,
        awaiting_open: bool,
        load_generation: u64,
        volume: f32,
        muted: bool,
        seek_target: Option<f64>,
    }

    fn now_ms(t: TimeSpan) -> i64 {
        (t.Duration / 10_000).max(0)
    }

    fn setup_events(
        player: &MediaPlayer,
        status: &Arc<AudioStatus>,
    ) -> (Arc<AtomicU64>, Arc<AtomicU64>, Arc<AtomicU64>) {
        let opened = Arc::new(AtomicU64::new(0));
        let ended = Arc::new(AtomicU64::new(0));
        let failed = Arc::new(AtomicU64::new(0));
        {
            let ev = Events {
                opened: opened.clone(),
                ended: ended.clone(),
                failed: failed.clone(),
                status: status.clone(),
            };
            let _ = player.MediaOpened(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
                move |_sender, _args| {
                    ev.opened.fetch_add(1, Ordering::Release);
                    Ok(())
                },
            ));
        }
        {
            let ev = Events {
                opened: opened.clone(),
                ended: ended.clone(),
                failed: failed.clone(),
                status: status.clone(),
            };
            let _ = player.MediaEnded(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
                move |_sender, _args| {
                    ev.ended.fetch_add(1, Ordering::Release);
                    Ok(())
                },
            ));
        }
        {
            let ev = Events {
                opened: opened.clone(),
                ended: ended.clone(),
                failed: failed.clone(),
                status: status.clone(),
            };
            let _ = player.MediaFailed(
                &TypedEventHandler::<MediaPlayer, MediaPlayerFailedEventArgs>::new(
                    move |_sender, args| {
                        let detail = args.as_ref();
                        let category = detail.and_then(|a| a.Error().ok()).map_or(-1, |e| e.0);
                        let code = detail
                            .and_then(|a| a.ExtendedErrorCode().ok())
                            .map_or(0, |e| e.0);
                        diagnostics::windows_error(
                            ev.status.generation(),
                            "media_failed",
                            category,
                            code,
                        );
                        let msg = detail
                            .and_then(|a| a.ErrorMessage().ok())
                            .map(|m| m.to_string())
                            .unwrap_or_default();
                        if let Ok(mut slot) = ev.status.error.lock() {
                            *slot = Some(if msg.is_empty() {
                                "Не удалось воспроизвести композицию".into()
                            } else {
                                format!("Не удалось воспроизвести композицию: {msg}")
                            });
                        }
                        ev.failed.fetch_add(1, Ordering::Release);
                        Ok(())
                    },
                ),
            );
        }
        (opened, ended, failed)
    }

    fn setup_media_controls(
        player: &MediaPlayer,
        status: &Arc<AudioStatus>,
    ) -> Option<SystemMediaTransportControls> {
        let st1 = status.clone();
        if let Ok(cm) = player.CommandManager() {
            let _ = cm.SetIsEnabled(true);
            for behavior in [
                cm.NextBehavior().ok(),
                cm.PreviousBehavior().ok(),
                cm.PlayBehavior().ok(),
                cm.PauseBehavior().ok(),
            ]
            .into_iter()
            .flatten()
            {
                let _ = behavior.SetEnablingRule(MediaCommandEnablingRule::Always);
            }
            let s = st1.clone();
            let _ = cm.NextReceived(&TypedEventHandler::<
                MediaPlaybackCommandManager,
                MediaPlaybackCommandManagerNextReceivedEventArgs,
            >::new(move |_sender, args| {
                let _ = args.unwrap().SetHandled(true);
                s.push_media_command(MediaCommand::Next);
                Ok(())
            }));
            let s = st1.clone();
            let _ = cm.PreviousReceived(&TypedEventHandler::<
                MediaPlaybackCommandManager,
                MediaPlaybackCommandManagerPreviousReceivedEventArgs,
            >::new(move |_sender, args| {
                let _ = args.unwrap().SetHandled(true);
                s.push_media_command(MediaCommand::Previous);
                Ok(())
            }));
            let s = st1.clone();
            let _ = cm.PlayReceived(&TypedEventHandler::<
                MediaPlaybackCommandManager,
                MediaPlaybackCommandManagerPlayReceivedEventArgs,
            >::new(move |_sender, args| {
                let _ = args.unwrap().SetHandled(true);
                s.push_media_command(MediaCommand::Play);
                Ok(())
            }));
            let s = st1.clone();
            let _ = cm.PauseReceived(&TypedEventHandler::<
                MediaPlaybackCommandManager,
                MediaPlaybackCommandManagerPauseReceivedEventArgs,
            >::new(move |_sender, args| {
                let _ = args.unwrap().SetHandled(true);
                s.push_media_command(MediaCommand::Pause);
                Ok(())
            }));
        }
        let smtc = player.SystemMediaTransportControls().ok();
        if let Some(s) = &smtc {
            let _ = s.SetIsEnabled(true);
            let _ = s.SetIsPlayEnabled(true);
            let _ = s.SetIsPauseEnabled(true);
            let _ = s.SetIsNextEnabled(true);
            let _ = s.SetIsPreviousEnabled(true);
            let _ = s.SetIsStopEnabled(true);
            if let Ok(updater) = s.DisplayUpdater() {
                let _ = updater.SetType(MediaPlaybackType::Music);
                let _ = updater.SetAppMediaId(&HSTRING::from("Wavely"));
            }
            let st = status.clone();
            let _ = s.ButtonPressed(&TypedEventHandler::<
                SystemMediaTransportControls,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >::new(move |_sender, args| {
                if let Ok(btn) = args.unwrap().Button() {
                    let cmd = match btn {
                        SystemMediaTransportControlsButton::Play => MediaCommand::Play,
                        SystemMediaTransportControlsButton::Pause => MediaCommand::Pause,
                        SystemMediaTransportControlsButton::Next => MediaCommand::Next,
                        SystemMediaTransportControlsButton::Previous => MediaCommand::Previous,
                        SystemMediaTransportControlsButton::Stop => MediaCommand::Stop,
                        _ => return Ok(()),
                    };
                    st.push_media_command(cmd);
                }
                Ok(())
            }));
        }
        smtc
    }

    fn update_smtc_meta(ctx: &mut PlayerCtx, meta: &TrackMeta) {
        let Some(s) = &ctx.smtc else { return };
        let Ok(updater) = s.DisplayUpdater() else {
            return;
        };
        let _ = updater.SetType(MediaPlaybackType::Music);
        if let Ok(props) = updater.MusicProperties() {
            let _ = props.SetTitle(&HSTRING::from(meta.title.as_str()));
            let _ = props.SetArtist(&HSTRING::from(meta.artist.as_str()));
            let _ = props.SetAlbumArtist(&HSTRING::from(meta.artist.as_str()));
            let _ = props.SetAlbumTitle(&HSTRING::from(meta.album.as_str()));
        }
        if let Some(url) = meta.cover_url.as_deref().filter(|u| u.starts_with("http"))
            && let Ok(uri) = Uri::CreateUri(&HSTRING::from(url))
            && let Ok(thumb) = RandomAccessStreamReference::CreateFromUri(&uri)
        {
            let _ = updater.SetThumbnail(&thumb);
        }
        let _ = updater.Update();
    }

    fn restore_position(c: &PlayerCtx, status: &AudioStatus) {
        let saved = status.position_ms.load(Ordering::Relaxed);
        if saved > 500
            && let Ok(session) = c.player.PlaybackSession()
            && session.Position().map(now_ms).is_ok_and(|pos| pos == 0)
        {
            diagnostics::audio(c.load_generation, "restore_position");
            let _ = session.SetPosition(TimeSpan {
                Duration: saved * 10_000,
            });
        }
    }

    enum Event {
        Cmd(AudioCmd),
        Tick,
    }

    pub fn run(rx: mpsc::Receiver<AudioCmd>, status: Arc<AudioStatus>) {
        if let Err(e) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
            diagnostics::windows_error(0, "winrt_init", -1, e.code().0);
        }
        let mut opening_since = None;
        let mut opening_warned = false;
        let mut awaiting_progress = false;
        let mut interrupted = None;
        let mut retry_pause = true;
        let mut ctx: Option<PlayerCtx> = None;
        let mut eq = [0f32; 5];
        let mut filter: Option<Filter> = None;
        let mut last_uri: Option<String> = None;
        let mut last_stream: Option<windows::Storage::Streams::InMemoryRandomAccessStream> = None;
        let mut desired_playing = false;
        loop {
            let ev = if ctx.is_some() {
                match rx.recv_timeout(std::time::Duration::from_millis(45)) {
                    Ok(cmd) => Event::Cmd(cmd),
                    Err(mpsc::RecvTimeoutError::Timeout) => Event::Tick,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match rx.recv() {
                    Ok(cmd) => Event::Cmd(cmd),
                    Err(_) => break,
                }
            };
            match ev {
                Event::Cmd(AudioCmd::Dispose) => break,
                Event::Cmd(cmd) => {
                    // Lazily create the MediaPlayer on the audio thread.
                    if ctx.is_none() {
                        match MediaPlayer::new() {
                            Ok(player) => {
                                diagnostics::audio(0, "windows_player_ready");
                                let _ = player.SetAutoPlay(false);
                                let _ = player.SetAudioCategory(MediaPlayerAudioCategory::Media);
                                let (opened, ended, failed) = setup_events(&player, &status);
                                let smtc = setup_media_controls(&player, &status);
                                ctx = Some(PlayerCtx {
                                    player,
                                    smtc,
                                    last_smtc_status: 0,
                                    opened_seen: 0,
                                    ended_seen: 0,
                                    failed_seen: 0,
                                    opened,
                                    ended,
                                    failed,
                                    awaiting_open: false,
                                    load_generation: 0,
                                    volume: 1.0,
                                    muted: false,
                                    seek_target: None,
                                });
                            }
                            Err(e) => {
                                diagnostics::windows_error(
                                    status.generation(),
                                    "create_player",
                                    -1,
                                    e.code().0,
                                );
                                if let Ok(mut slot) = status.error.lock() {
                                    *slot =
                                        Some(format!("Системный проигрыватель недоступен: {e}"));
                                }
                                status.set_state(EngineState::Error);
                                continue;
                            }
                        }
                    }
                    let Some(c) = ctx.as_mut() else { continue };
                    if let AudioCmd::Equalizer(bands) = &cmd {
                        eq = *bands;
                        if let Some(f) = &filter {
                            let _ = f.adjust(eq);
                        } else if (last_uri.is_some() || last_stream.is_some())
                            && eq[..4] != [0.; 4]
                            && matches!(status.state(), EngineState::Playing | EngineState::Paused)
                        {
                            let start = || -> windows::core::Result<Filter> {
                                let source = if let Some(stream) = &last_stream {
                                    let copy = stream.CloneStream()?;
                                    copy.Seek(0)?;
                                    MediaSource::CreateFromStream(
                                        &copy,
                                        &HSTRING::from("audio/mpeg"),
                                    )?
                                } else {
                                    let uri = Uri::CreateUri(&HSTRING::from(
                                        last_uri.as_deref().unwrap_or_default(),
                                    ))?;
                                    MediaSource::CreateFromUri(&uri)?
                                };
                                Filter::create(
                                    &source,
                                    eq,
                                    if c.muted { 0. } else { c.volume as f64 },
                                )
                            };
                            if let Ok(f) = start() {
                                let _ = c.player.Pause();
                                f.seek(status.position());
                                if desired_playing {
                                    let _ = f.graph.Start();
                                }
                                filter = Some(f);
                            } else {
                                diagnostics::audio(c.load_generation, "eq_unavailable");
                            }
                        }
                        continue;
                    }
                    if let Some(f) = &filter {
                        match &cmd {
                            AudioCmd::Play => {
                                desired_playing = true;
                                let _ = f.graph.Start();
                                status.set_state(EngineState::Playing);
                                continue;
                            }
                            AudioCmd::Pause => {
                                desired_playing = false;
                                let _ = f.graph.Stop();
                                status.set_state(EngineState::Paused);
                                continue;
                            }
                            AudioCmd::Seek(pos) => {
                                f.seek(*pos);
                                status
                                    .position_ms
                                    .store((*pos * 1000.) as i64, Ordering::Relaxed);
                                status.set_state(if desired_playing {
                                    EngineState::Playing
                                } else {
                                    EngineState::Paused
                                });
                                continue;
                            }
                            AudioCmd::SetVolume(v) => {
                                let _ =
                                    f.input
                                        .SetOutgoingGain(if c.muted { 0. } else { *v as f64 });
                            }
                            AudioCmd::SetMuted(v) => {
                                let _ =
                                    f.input
                                        .SetOutgoingGain(if *v { 0. } else { c.volume as f64 });
                            }
                            AudioCmd::Stop => {
                                filter = None;
                                last_uri = None;
                                last_stream = None;
                            }
                            _ => {}
                        }
                    }
                    match cmd {
                        AudioCmd::Equalizer(_) => {}
                        AudioCmd::Dispose => break,
                        AudioCmd::Load {
                            generation,
                            track_id,
                            source,
                            meta,
                        } => {
                            if generation != status.generation() {
                                continue;
                            }
                            interrupted = None;
                            retry_pause = true;
                            let _ = c.player.Pause();
                            filter = None;
                            last_stream = None;
                            last_uri = match &source {
                                AudioSource::Uri(s) => Some(s.clone()),
                                _ => None,
                            };
                            c.load_generation = generation;
                            diagnostics::audio(generation, "open_requested");
                            opening_since = Some(std::time::Instant::now());
                            opening_warned = false;
                            awaiting_progress = true;
                            c.awaiting_open = true;
                            c.seek_target = None;
                            c.opened_seen = c.opened.load(Ordering::Acquire);
                            c.ended_seen = c.ended.load(Ordering::Acquire);
                            c.failed_seen = c.failed.load(Ordering::Acquire);
                            status.track_id.store(track_id as u64, Ordering::Release);
                            status.position_ms.store(0, Ordering::Relaxed);
                            status
                                .duration_ms
                                .store(meta.duration_ms.max(0), Ordering::Relaxed);
                            if let Ok(mut e) = status.error.lock() {
                                *e = None;
                            }
                            update_smtc_meta(c, &meta);
                            let mut stage = "uri";
                            let result = (|| -> windows::core::Result<()> {
                                let source = match source {
                                    AudioSource::Uri(url) => {
                                        let uri = Uri::CreateUri(&HSTRING::from(url.as_str()))?;
                                        stage = "create_source";
                                        MediaSource::CreateFromUri(&uri)?
                                    }
                                    AudioSource::Mp3(bytes) => {
                                        use windows::Storage::Streams::{
                                            DataWriter, InMemoryRandomAccessStream,
                                        };
                                        stage = "memory_write";
                                        let stream = InMemoryRandomAccessStream::new()?;
                                        let writer = DataWriter::new()?;
                                        writer.WriteBytes(&bytes)?;
                                        drop(bytes);
                                        stream.WriteAsync(&writer.DetachBuffer()?)?.get()?;
                                        stream.Seek(0)?;
                                        stage = "memory_source";
                                        last_stream = Some(stream.clone());
                                        MediaSource::CreateFromStream(
                                            &stream,
                                            &HSTRING::from("audio/mpeg"),
                                        )?
                                    }
                                };
                                if eq[..4] != [0.; 4] {
                                    match Filter::create(
                                        &source,
                                        eq,
                                        if c.muted { 0. } else { c.volume as f64 },
                                    ) {
                                        Ok(f) => {
                                            filter = Some(f);
                                            return Ok(());
                                        }
                                        Err(_) => diagnostics::audio(generation, "eq_unavailable"),
                                    }
                                }
                                stage = "create_item";
                                let item = MediaPlaybackItem::Create(&source)?;
                                stage = "set_source";
                                c.player.SetSource(&item)?;
                                stage = "initial_position";
                                c.player
                                    .PlaybackSession()?
                                    .SetPosition(TimeSpan { Duration: 0 })?;
                                Ok(())
                            })();
                            match result {
                                Ok(()) => {
                                    if let Some(f) = &filter {
                                        if desired_playing {
                                            let _ = f.graph.Start();
                                        }
                                        c.awaiting_open = false;
                                        status.opened_seq.fetch_add(1, Ordering::Release);
                                        status.set_state(if desired_playing {
                                            EngineState::Playing
                                        } else {
                                            EngineState::Paused
                                        });
                                        continue;
                                    }
                                    status.set_state(EngineState::Loading);
                                    if desired_playing {
                                        if let Err(e) = c.player.Play() {
                                            diagnostics::windows_error(
                                                c.load_generation,
                                                "play",
                                                -1,
                                                e.code().0,
                                            );
                                        }
                                    }
                                }
                                Err(e) => {
                                    diagnostics::windows_error(generation, stage, -1, e.code().0);
                                    if let Ok(mut slot) = status.error.lock() {
                                        *slot = Some(format!("Не удалось открыть композицию: {e}"));
                                    }
                                    status.set_state(EngineState::Error);
                                    c.awaiting_open = false;
                                    status.failed_seq.fetch_add(1, Ordering::Release);
                                }
                            }
                        }
                        AudioCmd::Play => {
                            interrupted = None;
                            retry_pause = true;
                            desired_playing = true;
                            if status.state() == EngineState::Paused {
                                restore_position(c, &status);
                            }
                            if let Err(e) = c.player.Play() {
                                diagnostics::windows_error(
                                    c.load_generation,
                                    "play",
                                    -1,
                                    e.code().0,
                                );
                            }
                        }
                        #[cfg(test)]
                        AudioCmd::InterruptSession => {
                            // Emulate a system interruption without sending user Pause.
                            c.player.Pause().unwrap();
                            c.player
                                .PlaybackSession()
                                .unwrap()
                                .SetPosition(TimeSpan { Duration: 0 })
                                .unwrap();
                        }
                        AudioCmd::Pause => {
                            desired_playing = false;
                            let _ = c.player.Pause();
                        }
                        AudioCmd::Stop => {
                            desired_playing = false;
                            let _ = c.player.Pause();
                            if let Ok(session) = c.player.PlaybackSession() {
                                let _ = session.SetPosition(TimeSpan { Duration: 0 });
                            }
                            status.position_ms.store(0, Ordering::Relaxed);
                            status.set_state(EngineState::Idle);
                        }
                        AudioCmd::Seek(sec) => {
                            if let Ok(session) = c.player.PlaybackSession() {
                                let target = (sec * 10_000_000.0) as i64;
                                let _ = session.SetPosition(TimeSpan { Duration: target });
                                status
                                    .position_ms
                                    .store((sec * 1000.0) as i64, Ordering::Relaxed);
                                c.seek_target = Some(sec);
                                status.set_state(EngineState::Seeking);
                            }
                        }
                        AudioCmd::SetVolume(v) => {
                            c.volume = v;
                            let _ = c.player.SetVolume(v as f64);
                        }
                        AudioCmd::SetMuted(m) => {
                            c.muted = m;
                            let _ = c.player.SetIsMuted(m);
                        }
                    }
                }
                Event::Tick => {
                    let Some(c) = ctx.as_mut() else { continue };
                    // Setting the volume creates a MediaPlayer before any Load.
                    // Polling an empty or stopped session would turn Idle into Paused.
                    // Ended must outlive the Windows transition to Paused, even if the UI
                    // is minimized. Seek (repeat), stop or a new load releases it.
                    if matches!(status.state(), EngineState::Idle | EngineState::Ended)
                        || c.load_generation != status.generation()
                    {
                        continue;
                    }
                    // The Windows session can still describe the previous source
                    // or report None after failure. Only a new load can retry it.
                    if matches!(status.state(), EngineState::Resolving | EngineState::Error) {
                        continue;
                    }
                    if let Some(f) = &filter {
                        if let Ok(pos) = f.input.Position() {
                            status.position_ms.store(now_ms(pos), Ordering::Relaxed);
                        }
                        if f.ended.swap(false, Ordering::AcqRel) {
                            status.set_state(EngineState::Ended);
                            status.ended_seq.fetch_add(1, Ordering::Release);
                        }
                        continue;
                    }
                    let opened_now = c.opened.load(Ordering::Acquire);
                    let ended_now = c.ended.load(Ordering::Acquire);
                    let failed_now = c.failed.load(Ordering::Acquire);
                    let opened_new = opened_now > c.opened_seen;
                    let ended_new = ended_now > c.ended_seen;
                    let failed_new = failed_now > c.failed_seen;
                    c.opened_seen = opened_now;
                    c.ended_seen = ended_now;
                    c.failed_seen = failed_now;

                    if c.awaiting_open {
                        if failed_new || status.state() == EngineState::Error {
                            c.awaiting_open = false;
                            if status.state() != EngineState::Error {
                                if let Ok(mut slot) = status.error.lock() {
                                    *slot = Some("Не удалось воспроизвести композицию".into());
                                }
                                status.set_state(EngineState::Error);
                            }
                            status.failed_seq.fetch_add(1, Ordering::Release);
                            continue;
                        }
                        if opened_new {
                            diagnostics::audio(c.load_generation, "media_opened");
                            c.awaiting_open = false;
                            status.opened_seq.fetch_add(1, Ordering::Release);
                            if let Ok(session) = c.player.PlaybackSession() {
                                let d = session.NaturalDuration().map(now_ms).unwrap_or(0);
                                if d > 0 {
                                    status.duration_ms.store(d, Ordering::Relaxed);
                                }
                            }
                        } else {
                            if opening_since.is_some_and(|t| t.elapsed().as_secs() >= 30) {
                                diagnostics::audio(c.load_generation, "open_timeout");
                                c.awaiting_open = false;
                                let _ = c.player.Pause();
                                if let Ok(mut slot) = status.error.lock() {
                                    *slot = Some(
                                        "Истекло время загрузки трека. Повторите попытку".into(),
                                    );
                                }
                                status.set_state(EngineState::Error);
                                status.failed_seq.fetch_add(1, Ordering::Release);
                            } else if opening_since.is_some_and(|t| t.elapsed().as_secs() >= 12)
                                && !opening_warned
                            {
                                diagnostics::audio(c.load_generation, "opening_over_12s");
                                opening_warned = true;
                            }
                            continue;
                        }
                    }

                    if ended_new && !c.awaiting_open {
                        desired_playing = false;
                        interrupted = None;
                        status.position_ms.store(0, Ordering::Relaxed);
                        status.set_state(EngineState::Ended);
                        if let Some(s) = &c.smtc {
                            let _ = s.SetPlaybackStatus(MediaPlaybackStatus::Paused);
                        }
                        status.ended_seq.fetch_add(1, Ordering::Release);
                        continue;
                    }
                    if failed_new && !c.awaiting_open {
                        status.set_state(EngineState::Error);
                        status.failed_seq.fetch_add(1, Ordering::Release);
                        continue;
                    }

                    if let Ok(session) = c.player.PlaybackSession() {
                        let Ok(position) = session.Position() else {
                            continue;
                        };
                        let pos = now_ms(position);
                        let dur = session.NaturalDuration().map(now_ms).unwrap_or(0);
                        let Ok(ps) = session.PlaybackState() else {
                            continue;
                        };
                        // A suspended session can temporarily report zero. Explicit seeks
                        // already update position_ms, including a seek back to zero.
                        if pos > 0 || ps == MediaPlaybackState::Playing {
                            status.position_ms.store(pos, Ordering::Relaxed);
                        }
                        if ps == MediaPlaybackState::Paused
                            && desired_playing
                            && retry_pause
                            && !awaiting_progress
                            && status.position() > 0.5
                            && (dur == 0 || status.position() + 1.0 < dur as f64 / 1000.)
                        {
                            let since = interrupted.get_or_insert_with(std::time::Instant::now);
                            if since.elapsed().as_millis() >= 900 {
                                retry_pause = false;
                                diagnostics::audio(c.load_generation, "resume_interrupted");
                                restore_position(c, &status);
                                let _ = c.player.Play();
                            }
                        } else {
                            interrupted = None;
                        }
                        if dur > 0 {
                            status.duration_ms.store(dur, Ordering::Relaxed);
                        }

                        if awaiting_progress && ps == MediaPlaybackState::Playing && pos > 0 {
                            diagnostics::audio(c.load_generation, "position_advancing");
                            awaiting_progress = false;
                        }
                        let next = match ps {
                            MediaPlaybackState::Playing => {
                                c.seek_target = None;
                                EngineState::Playing
                            }
                            MediaPlaybackState::Paused => {
                                c.seek_target = None;
                                EngineState::Paused
                            }
                            MediaPlaybackState::Buffering => EngineState::Buffering,
                            MediaPlaybackState::Opening => EngineState::Loading,
                            MediaPlaybackState::None => {
                                if desired_playing {
                                    EngineState::Buffering
                                } else {
                                    EngineState::Paused
                                }
                            }
                            _ => status.state(),
                        };
                        if next != status.state() {
                            status.set_state(next);
                            if let Some(s) = &c.smtc {
                                let sm = match next {
                                    EngineState::Playing => MediaPlaybackStatus::Playing,
                                    EngineState::Paused
                                    | EngineState::Ended
                                    | EngineState::Idle => MediaPlaybackStatus::Paused,
                                    EngineState::Error => MediaPlaybackStatus::Stopped,
                                    _ => MediaPlaybackStatus::Changing,
                                };
                                let _ = s.SetPlaybackStatus(sm);
                                c.last_smtc_status = sm.0;
                            }
                        }
                    }
                }
            }
        }
        if let Some(c) = ctx.take() {
            let _ = c.player.Pause();
            if let Some(s) = c.smtc {
                let _ = s.SetIsEnabled(false);
                let _ = s.SetPlaybackStatus(MediaPlaybackStatus::Closed);
            }
        }
        let _ = unsafe { RoUninitialize() };
    }
}

#[cfg(windows)]
fn engine_thread(rx: mpsc::Receiver<AudioCmd>, status: Arc<AudioStatus>) {
    platform::run(rx, status);
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::run as engine_thread;

#[cfg(not(any(windows, target_os = "linux")))]
fn engine_thread(_rx: mpsc::Receiver<AudioCmd>, status: Arc<AudioStatus>) {
    status.set_state(EngineState::Error);
    if let Ok(mut e) = status.error.lock() {
        *e = Some("Нативное воспроизведение доступно только в Windows".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn idle_player_stays_idle_after_volume_change() {
        let engine = NativeAudioEngine::start();
        engine.set_volume(0.08);
        std::thread::sleep(std::time::Duration::from_millis(450));
        assert_eq!(engine.status.state(), EngineState::Idle);
        engine.stop();
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(engine.status.state(), EngineState::Idle);
        engine.dispose();
    }

    #[test]
    #[ignore]
    fn probe_native_engine_with_public_stream() {
        let engine = NativeAudioEngine::start();
        let meta = TrackMeta {
            title: "Probe".into(),
            artist: "Test".into(),
            album: "Probe album".into(),
            cover_url: None,
            duration_ms: 0,
        };
        engine.load(
            1,
            42,
            "https://samplelib.com/lib/preview/mp3/sample-6s.mp3".into(),
            meta,
        );
        engine.play();
        engine.set_volume(0.25);
        let mut saw_playing = false;
        let mut max_pos = 0.0f64;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(25);
        while std::time::Instant::now() < deadline {
            let st = engine.status.state();
            let pos = engine.status.position();
            if pos > max_pos {
                max_pos = pos;
            }
            if st == EngineState::Playing {
                saw_playing = true;
            }
            if saw_playing && pos > 1.2 {
                break;
            }
            if st == EngineState::Error {
                panic!("engine error: {:?}", engine.status.error());
            }
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        assert!(
            saw_playing,
            "engine never reached Playing (state {:?}, err {:?})",
            engine.status.state(),
            engine.status.error()
        );
        assert!(max_pos > 0.8, "position did not advance: {max_pos}");
        engine.seek(4.0);
        std::thread::sleep(std::time::Duration::from_millis(900));
        let p = engine.status.position();
        assert!(p >= 3.4, "seek landed at {p}");
        engine.pause();
        std::thread::sleep(std::time::Duration::from_millis(600));
        let p_paused = engine.status.position();
        assert_eq!(engine.status.state(), EngineState::Paused);
        std::thread::sleep(std::time::Duration::from_millis(700));
        let p_paused2 = engine.status.position();
        assert!(
            (p_paused2 - p_paused).abs() < 0.5,
            "position moved while paused: {p_paused} -> {p_paused2}"
        );
        engine.dispose();
        println!(
            "native engine ok: playing={saw_playing} max_pos={max_pos:.2} seek={p:.2} paused_at={p_paused2:.2}"
        );
    }
}
