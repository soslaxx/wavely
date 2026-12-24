//! Alternative lyrics are looked up only when the lyrics panel is open.
//! This HTTP client never has access to VK session data.
use super::*;
use reqwest::Client;
use serde_json::Value;
use std::sync::mpsc::{Receiver, channel};
const SOURCES: [&str; 7] = [
    "Авто",
    "VK",
    "LRCLIB",
    "NetEase",
    "QQ Music",
    "Genius",
    "Lyrics.ovh",
];
#[derive(Default)]
pub(super) struct Sources {
    pub id: usize,
    choice: usize,
    found: usize,
    pub text: Option<String>,
    requested_vk: bool,
    tried: bool,
    failed: bool,
    rx: Option<Receiver<Option<(usize, String)>>>,
    task: Option<tokio::task::JoinHandle<()>>,
}
impl Drop for Sources {
    fn drop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort()
        }
    }
}
fn normalize(s: &str) -> String {
    s.to_lowercase()
        .replace('ё', "е")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn matches_title(a: &str, b: &str) -> bool {
    !a.is_empty() && normalize(a) == normalize(b)
}
fn matches_artist(a: &str, b: &str) -> bool {
    let name = normalize(a.split(',').next().unwrap_or(a));
    !name.is_empty() && normalize(b).contains(&name)
}
fn timed(s: &str) -> bool {
    has_timing(&crate::lyrics::parse(s))
}
pub(super) fn has_timing(rows: &[crate::lyrics::Cue]) -> bool {
    let mut times = rows
        .iter()
        .filter(|r| !r.text.trim().is_empty())
        .filter_map(|r| r.start);
    let Some(first) = times.next() else {
        return false;
    };
    times.any(|t| t > first)
}
async fn json(req: reqwest::RequestBuilder) -> Option<Value> {
    let bytes = req
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    if bytes.len() > 4_000_000 {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str(text.get(text.find('{')?..=text.rfind('}')?)?).ok()
}
fn str_at<'a>(v: &'a Value, path: &str) -> &'a str {
    v.pointer(path).and_then(|v| v.as_str()).unwrap_or_default()
}
async fn fetch(
    client: &Client,
    index: usize,
    title: &str,
    artist: &str,
    len: u32,
) -> Option<String> {
    let query = format!("{artist} {title}");
    let result = match index {
        2 => {
            let rows = client
                .get("https://lrclib.net/api/search")
                .query(&[("track_name", title), ("artist_name", artist)])
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .json::<Vec<Value>>()
                .await
                .ok()?;
            let best = rows
                .iter()
                .filter(|v| {
                    matches_title(title, str_at(v, "/trackName"))
                        && matches_artist(artist, str_at(v, "/artistName"))
                })
                .filter_map(|v| {
                    let diff =
                        (v["duration"].as_f64().unwrap_or(len as f64) - len as f64).abs() as u32;
                    if len > 0 && diff > 9 {
                        return None;
                    }
                    let synced = str_at(v, "/syncedLyrics");
                    let value = if synced.is_empty() {
                        str_at(v, "/plainLyrics")
                    } else {
                        synced
                    };
                    (!value.is_empty()).then_some(((synced.is_empty(), diff), value))
                })
                .min_by_key(|v| v.0)?;
            best.1.to_string()
        }
        3 => {
            let get = |url: &str| client.get(url).header("Referer", "https://music.163.com/");
            let list = json(get("https://music.163.com/api/search/get").query(&[
                ("s", query.as_str()),
                ("type", "1"),
                ("limit", "8"),
            ]))
            .await?;
            let song = list["result"]["songs"].as_array()?.iter().find(|r| {
                matches_title(title, str_at(r, "/name"))
                    && matches_artist(artist, str_at(r, "/artists/0/name"))
            })?;
            let id = song["id"].as_i64()?.to_string();
            let data = json(get("https://music.163.com/api/song/lyric").query(&[
                ("id", id.as_str()),
                ("lv", "1"),
                ("kv", "1"),
                ("tv", "-1"),
            ]))
            .await?;
            str_at(&data, "/lrc/lyric").to_string()
        }
        4 => {
            let get = |url: &str| client.get(url).header("Referer", "https://y.qq.com/");
            let list = json(
                get("https://c.y.qq.com/soso/fcgi-bin/client_search_cp").query(&[
                    ("w", query.as_str()),
                    ("format", "json"),
                    ("n", "8"),
                ]),
            )
            .await?;
            let song = list["data"]["song"]["list"].as_array()?.iter().find(|r| {
                matches_title(title, str_at(r, "/songname"))
                    && matches_artist(artist, str_at(r, "/singer/0/name"))
            })?;
            let data = json(
                get("https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg").query(&[
                    ("songmid", song["songmid"].as_str()?),
                    ("format", "json"),
                    ("nobase64", "1"),
                ]),
            )
            .await?;
            html_escape::decode_html_entities(data["lyric"].as_str()?).into_owned()
        }
        5 => {
            let data = json(
                client
                    .get("https://genius.com/api/search/multi")
                    .query(&[("q", query)]),
            )
            .await?;
            let song = data["response"]["sections"]
                .as_array()?
                .iter()
                .flat_map(|s| s["hits"].as_array().into_iter().flatten())
                .map(|r| &r["result"])
                .find(|r| {
                    matches_title(title, str_at(r, "/title"))
                        && matches_artist(artist, str_at(r, "/primary_artist/name"))
                })?;
            let url = url::Url::parse(song["url"].as_str()?).ok()?;
            if url.scheme() != "https" || url.host_str() != Some("genius.com") {
                return None;
            }
            let html = client
                .get(url)
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .text()
                .await
                .ok()?;
            let doc =
                scraper::Html::parse_document(&html.replace("<br>", "\n").replace("<br/>", "\n"));
            let sel = scraper::Selector::parse("[data-lyrics-container=true]").ok()?;
            doc.select(&sel)
                .map(|el| el.text().collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        }
        6 => {
            let mut url = url::Url::parse("https://api.lyrics.ovh/v1").ok()?;
            url.path_segments_mut().ok()?.extend([artist, title]);
            json(client.get(url)).await?["lyrics"].as_str()?.to_string()
        }
        _ => return None,
    };
    let trimmed = result.trim();
    (!trimmed.is_empty() && trimmed.len() < 100_000 && trimmed.lines().count() <= 2000)
        .then(|| trimmed.to_owned())
}
async fn lookup(
    choice: usize,
    title: String,
    artist: String,
    len: u32,
    has_plain: bool,
) -> Option<(usize, String)> {
    let client = Client::builder()
        .user_agent(concat!("Wavely/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?;
    let mut fallback = None;
    for i in 2..SOURCES.len() {
        if choice != 0 && i != choice {
            continue;
        }
        if i >= 5 && choice == 0 && (has_plain || fallback.is_some()) {
            break;
        }
        if let Some(text) = fetch(&client, i, &title, &artist, len).await {
            if choice != 0 || timed(&text) {
                return Some((i, text));
            }
            if !has_plain && fallback.is_none() {
                fallback = Some((i, text))
            }
        }
    }
    fallback
}
impl App {
    pub(super) fn provider_row(&mut self, u: &mut Ui, r: Rect) -> Rect {
        let id = self.s.play.id();
        if !self.real && self.review.as_ref().is_some_and(|r| r.source_preview()) {
            source_picker(u, r, &self.providers, true);
            return r.with_min_y(r.top() + 40.);
        }
        if !self.real || id == 0 {
            return r;
        }
        if self.providers.id != id {
            self.providers = Sources::default();
            self.providers.id = id;
            self.sing.source = None;
        }
        let Some(vk) = self.s.lyrics.get(&id) else {
            if !self.providers.requested_vk
                && let Some(src) = self.cat.tracks[id].source.as_ref()
            {
                self.backend.load_lyrics(id, src.lyrics_key());
                self.providers.requested_vk = true;
            }
            return r;
        };
        let p = &mut self.providers;
        if p.found == 1 {
            return r;
        }
        if !p.tried && timed(vk) {
            p.found = 1;
            return r;
        }
        if let Some(rx) = &p.rx {
            match rx.try_recv() {
                Ok(Some((i, text))) => {
                    p.rx = None;
                    p.found = i;
                    p.text = Some(text);
                    self.sing.source = None;
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    p.rx = None;
                    p.failed = true;
                }
                _ => {
                    u.ctx().request_repaint_after(Duration::from_millis(100));
                }
            }
        }
        let selected = source_picker(u, r, p, false);
        let choice = selected.unwrap_or(p.choice);
        if choice != p.choice || !p.tried || (p.failed && selected.is_some()) {
            if let Some(t) = p.task.take() {
                t.abort()
            }
            p.rx = None;
            p.choice = choice;
            p.found = 0;
            p.failed = false;
            p.tried = true;
            p.text = None;
            self.sing.source = None;
            if choice != 1 {
                let (tx, rx) = channel();
                p.rx = Some(rx);
                let title = self.cat.tracks[id].title.clone();
                let artist = self.cat.artist(id).to_string();
                let len = self.cat.tracks[id].length;
                let plain = !vk.trim().is_empty();
                p.task = Some(self.backend.rt.spawn(async move {
                    let _ = tx.send(lookup(choice, title, artist, len, plain).await);
                }));
            } else if vk.is_empty()
                && let Some(src) = self.cat.tracks[id].source.as_ref()
            {
                self.backend.load_lyrics(id, src.lyrics_key());
            }
        }
        r.with_min_y(r.top() + 40.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_estimated_sync() {
        assert!(!timed("первая\nвторая"));
        assert!(!timed("[00:00]one\n[00:00]two"));
        assert!(timed("[00:02]one\n[00:07]two"));
    }
    #[tokio::test]
    #[ignore]
    async fn public_lyrics_smoke() {
        let result = lookup(2, "Lovefool".into(), "The Cardigans".into(), 194, false).await;
        println!(
            "timed response {}",
            result.as_ref().is_some_and(|(_, s)| timed(s))
        );
        assert!(result.is_some());
    }
}

impl Sources {
    pub(super) fn waiting_for_vk(id: usize) -> Self {
        let mut sources = Self::default();
        sources.id = id;
        sources.requested_vk = true;
        sources
    }
    pub(super) fn choice_default(&self) -> bool {
        self.choice == 0
    }
}

pub(super) fn source_picker(u: &mut Ui, r: Rect, p: &Sources, preview: bool) -> Option<usize> {
    let c = accent(u);
    let status = if p.rx.is_some() {
        "Ищем текст…"
    } else if p.failed {
        "Нет совпадения"
    } else if p.found > 1 {
        SOURCES[p.found]
    } else if p.choice == 0 {
        "Авто"
    } else {
        SOURCES[p.choice]
    };
    let title = if p.choice == 0 && p.found > 1 {
        format!("Авто  ·  {status}")
    } else {
        status.to_owned()
    };
    let w = (r.width() - 16.).min(218.);
    let b = rect(r.center().x - w / 2., r.top() + 2., w, 32.);
    let a = hit(u, b);
    let h = hover(u, &a);
    let mut popup = Popup::menu(&a).gap(7.).width(w).frame(
        Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1_f32, glass(22)))
            .corner_radius(14)
            .inner_margin(6),
    );
    if preview {
        popup = popup.open(true);
    }
    let open = popup.is_open();
    fill(
        u,
        b,
        16.,
        glass(if open { 30 } else { 15 + (h * 13.) as u8 }),
    );
    icon(
        u,
        b.left() + 20.,
        b.center().y,
        16.,
        if p.choice == 0 {
            "sparkles"
        } else {
            "audio-lines"
        },
        c,
    );
    mid(u, b.center().x, b.center().y, &title, 13., true, WHITE);
    icon(
        u,
        b.right() - 20.,
        b.center().y,
        16.,
        if open { "chevron-up" } else { "chevron-down" },
        MUTED,
    );
    let mut choice = None;
    popup.show(|v| {
        v.spacing_mut().item_spacing = Vec2::ZERO;
        v.set_width(w - 12.);
        let header = block(v, 32.);
        label(
            v,
            header.left() + 10.,
            header.center().y,
            "Источник текста",
            13.,
            true,
            MUTED,
        );
        ScrollArea::vertical()
            .max_height((v.ctx().content_rect().height() - 110.).max(80.))
            .show(v, |v| {
                for (i, &name) in SOURCES.iter().enumerate() {
                    if i == 1 {
                        let div = block(v, 9.);
                        fill(
                            v,
                            rect(div.left() + 9., div.center().y, div.width() - 18., 1.),
                            0.,
                            glass(20),
                        );
                    }
                    let row = block(v, 36.).shrink2(vec2(0., 1.));
                    let item = hit(v, row);
                    let f = hover(v, &item);
                    let active = p.choice == i;
                    fill(
                        v,
                        row,
                        9.,
                        if active {
                            c.gamma_multiply(0.15)
                        } else {
                            glass((f * 22.) as u8)
                        },
                    );
                    let ink = if active { c } else { WHITE };
                    let y = row.center().y;
                    if i < 2 {
                        icon(
                            v,
                            row.left() + 19.,
                            y,
                            16.,
                            if i == 0 { "sparkles" } else { "vk" },
                            ink,
                        );
                    } else {
                        fill(
                            v,
                            center(row.left() + 19., y, 21.),
                            7.,
                            if active {
                                c.gamma_multiply(0.13)
                            } else {
                                glass(17)
                            },
                        );
                        mid(
                            v,
                            row.left() + 19.,
                            y,
                            ["", "", "L", "N", "Q", "G", "O"][i],
                            11.,
                            true,
                            if active { c } else { MUTED },
                        );
                    }
                    label(
                        v,
                        row.left() + 38.,
                        y,
                        if i == 0 {
                            "Автоматически"
                        } else {
                            name
                        },
                        14.,
                        active,
                        ink,
                    );
                    if active {
                        icon(v, row.right() - 17., y, 16., "check", c);
                    }
                    if item.clicked() {
                        choice = Some(i);
                        v.close();
                    }
                }
            });
    });
    choice
}
