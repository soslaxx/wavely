//! In-memory diagnostics. Never store request/response bodies, backend error
//! messages, user input, URLs, paths, track keys or account identifiers here.
use crate::audio::EngineState;
use std::{
    collections::VecDeque,
    fmt::Write,
    sync::{LazyLock, Mutex},
    time::Instant,
};

const LIMIT: usize = 512;
use std::sync::atomic::{AtomicBool, Ordering};
static ENABLED: AtomicBool = AtomicBool::new(false);
static LOG: LazyLock<Mutex<Log>> = LazyLock::new(|| Mutex::new(Log::new()));

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Start,
    Api {
        method: &'static str,
        attempt: u32,
        http: u16,
        vk: i64,
        result: &'static str,
        ms: u128,
    },
    MediaHttp {
        play: u64,
        http: u16,
        bytes: usize,
        result: &'static str,
    },
    Library {
        offset: usize,
        received: usize,
        total: usize,
    },
    Audio {
        play: u64,
        stage: &'static str,
    },
    Source {
        play: u64,
        kind: &'static str,
        transport: &'static str,
    },
    State {
        play: u64,
        state: EngineState,
    },
    Windows {
        play: u64,
        stage: &'static str,
        category: i32,
        hresult: u32,
    },
}

impl Event {
    fn line(self) -> String {
        match self {
            Self::Start => "logging enabled".into(),
            Self::Api {
                method,
                attempt,
                http,
                vk,
                result,
                ms,
            } => format!(
                "api {method} attempt={attempt} http={http} vk={vk} {result} duration={ms}ms"
            ),
            Self::MediaHttp {
                play,
                http,
                bytes,
                result,
            } => format!("play#{play} media_http={http} bytes={bytes} {result}"),
            Self::Library {
                offset,
                received,
                total,
            } => format!("library offset={offset} rows={received} total={total}"),
            Self::Audio { play, stage } => format!("play#{play} {stage}"),
            Self::Source {
                play,
                kind,
                transport,
            } => format!("play#{play} source={kind} transport={transport}"),
            Self::State { play, state } => format!("play#{play} state={}", state.label()),
            Self::Windows {
                play,
                stage,
                category,
                hresult,
            } => format!("play#{play} windows.{stage} category={category} HRESULT=0x{hresult:08X}"),
        }
    }
}

struct Log {
    start: Instant,
    events: VecDeque<(u128, Event)>,
    dropped: u64,
}
impl Log {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            events: VecDeque::with_capacity(LIMIT),
            dropped: 0,
        }
    }
    fn push(&mut self, event: Event) {
        if self.events.len() == LIMIT {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events
            .push_back((self.start.elapsed().as_millis(), event));
    }
    fn render(&self, state: EngineState, volume: f32, muted: bool, build: u16) -> String {
        let mut out = format!(
            "Wavely {} | {} {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
        );
        if cfg!(target_os = "linux") {
            out.push_str(" | mpv\n");
        } else {
            let _ = writeln!(out, " | Windows build {build}");
        }
        let _ = writeln!(
            out,
            "Playback diagnostics v1 | state={} volume={:.0}% muted={muted}",
            state.label(),
            volume.clamp(0., 1.) * 100.
        );
        let _ = writeln!(
            out,
            "Session +{}ms | {} events | {} older events dropped\n",
            self.start.elapsed().as_millis(),
            self.events.len(),
            self.dropped
        );
        for (ms, event) in &self.events {
            let _ = writeln!(out, "+{ms:>9}ms  {}", event.line());
        }
        out
    }
}
pub fn set_enabled(enabled: bool) {
    if ENABLED.load(Ordering::Acquire) == enabled {
        return;
    }
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    *log = Log::new();
    if enabled {
        log.push(Event::Start);
    }
    ENABLED.store(enabled, Ordering::Release);
}

pub fn record(event: Event) {
    if ENABLED.load(Ordering::Acquire) {
        let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
        if ENABLED.load(Ordering::Acquire) {
            log.push(event);
        }
    }
}
pub fn clear() {
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Log::new();
}
pub fn report(state: EngineState, volume: f32, muted: bool) -> String {
    #[cfg(windows)]
    let build = windows::System::Profile::AnalyticsInfo::VersionInfo()
        .and_then(|v| v.DeviceFamilyVersion())
        .ok()
        .and_then(|v| v.to_string().parse::<u64>().ok())
        .map_or(0, |v| (v >> 16) as u16);
    #[cfg(not(windows))]
    let build = 0;
    LOG.lock()
        .unwrap_or_else(|e| e.into_inner())
        .render(state, volume, muted, build)
}
pub fn audio(play: u64, stage: &'static str) {
    record(Event::Audio { play, stage })
}
pub fn windows_error(play: u64, stage: &'static str, category: i32, hresult: i32) {
    record(Event::Windows {
        play,
        stage,
        category,
        hresult: hresult as u32,
    });
}
pub fn source(play: u64, kind: &str, url: &str) -> Event {
    let kind = match kind {
        "mp3" => "mp3",
        "aac" => "aac",
        "flac" => "flac",
        "local" => "local",
        "fallback" => "fallback",
        _ => "other",
    };
    let transport = if url.starts_with("https://") {
        "https"
    } else if url.starts_with("http://") {
        "http"
    } else if url.starts_with("file:") {
        "file"
    } else {
        "unknown"
    };
    Event::Source {
        play,
        kind,
        transport,
    }
}

// Only fixed labels may leave this module, even if a method includes a query.
pub fn method(raw: &str) -> &'static str {
    match raw.split('?').next().unwrap_or("") {
        "audio.get" => "audio.get",
        "audio.getById" => "audio.getById",
        "audio.getStreamMixAudios" => "audio.getStreamMixAudios",
        "audio.getPlaylists" => "audio.getPlaylists",
        "audio.search" => "audio.search",
        "auth.refreshTokens" => "auth.refreshTokens",
        "execute.getUserInfo" => "execute.getUserInfo",
        "users.get" => "users.get",
        "catalog.getAudio" => "catalog.getAudio",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_omits_external_strings() {
        let mut log = Log::new();
        log.push(source(
            7,
            "private-title",
            "https://private-host/track?access_token=secret",
        ));
        log.push(source(
            7,
            "local",
            "file:///Users/private-user/Music/private-title.mp3",
        ));
        log.push(Event::Api {
            method: method("audio.getById?token=secret"),
            attempt: 1,
            http: 200,
            vk: 15,
            result: "rejected",
            ms: 15,
        });
        log.push(Event::Windows {
            play: 7,
            stage: "failed",
            category: 3,
            hresult: 0xC00D36C4,
        });
        let text = log.render(EngineState::Error, 0.5, false, 0);
        for marker in ["secret", "private", "token", "Users", "?"] {
            assert!(!text.contains(marker));
        }
        assert!(
            text.contains("audio.getById")
                && text.contains("vk=15")
                && text.contains("HRESULT=0xC00D36C4")
        );
        assert_eq!(method("private-method"), "other");
    }
    #[test]
    fn logging_is_opt_in_and_disabling_discards_history() {
        assert!(!crate::model::AppSettings::default().playback_log);
        let sample = || report(EngineState::Idle, 0., false);
        audio(91, "disabled");
        assert!(!sample().contains("play#91"));
        set_enabled(true);
        audio(92, "enabled");
        assert!(sample().contains("play#92"));
        set_enabled(false);
        audio(93, "disabled");
        assert!(sample().contains("| 0 events |"));
    }

    #[test]
    fn bounded_buffer_keeps_most_recent_events() {
        let mut log = Log::new();
        for n in 0..LIMIT + 3 {
            log.push(Event::Audio {
                play: n as u64,
                stage: "start",
            });
        }
        assert_eq!(log.dropped, 3);
        assert_eq!(log.events.len(), LIMIT);
        assert_eq!(log.events[0].1.line(), "play#3 start");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires Windows Media Player"]
    fn verify_native_failure_log() {
        set_enabled(true);
        use crate::audio::{NativeAudioEngine, TrackMeta};
        let engine = NativeAudioEngine::start();
        let file = std::env::temp_dir().join(format!(
            "wavely-private-filename-{}.wav",
            std::process::id()
        ));
        assert!(!file.exists());
        let url = url::Url::from_file_path(file).unwrap().to_string();
        record(source(42, "local", &url));
        engine.load(
            42,
            123,
            url,
            TrackMeta {
                title: "PrivateTitle".into(),
                artist: "PrivateArtist".into(),
                ..Default::default()
            },
        );
        engine.play();
        for _ in 0..100 {
            if engine.status.state() == EngineState::Error {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        // A subsequent Windows poll must not overwrite the error with Buffering.
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert_eq!(engine.status.state(), EngineState::Error);
        engine.mark_resolving(43, 124, 0);
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert_eq!(engine.status.state(), EngineState::Resolving);
        let text = report(engine.status.state(), 0.5, false);
        engine.dispose();
        assert!(!text.contains("private-filename"));
        assert!(!text.contains("PrivateTitle"));
        assert!(!text.contains("PrivateArtist"));
        println!("{text}");
        assert!(text.contains("play#42 windows.") && text.contains("HRESULT="));
    }
}
