use super::client::{VkClient, VkError};
use super::models::{
    CatalogLink, VkAlbum, VkArtist, VkAudio, VkBlock, VkFeed, VkLyrics, VkPlaylist, pick_photo,
    val_bool, val_i64, val_str,
};
use serde_json::Value;

#[derive(Clone)]
pub struct VkMusic {
    pub client: VkClient,
    pub user_id: i64,
}

fn items_of(v: &Value) -> Vec<VkAudio> {
    let list = v
        .get("items")
        .and_then(Value::as_array)
        .or_else(|| v.as_array())
        .or_else(|| v.get("audios").and_then(Value::as_array));
    list.map(|a| a.iter().filter_map(VkAudio::from_json).collect())
        .unwrap_or_default()
}

fn count_of(v: &Value, fallback: usize) -> usize {
    val_i64(v, "count")
        .map(|c| c.max(0) as usize)
        .unwrap_or(fallback)
}

impl VkMusic {
    pub fn new(client: VkClient, user_id: i64) -> Self {
        Self { client, user_id }
    }

    fn p<'a>(pairs: &[(&'a str, String)]) -> Vec<(&'a str, String)> {
        pairs.to_vec()
    }

    /// Returns a page of the user's "My music" audio library.
    pub async fn my_tracks(
        &self,
        owner_id: i64,
        offset: usize,
        count: usize,
    ) -> Result<(Vec<VkAudio>, usize), VkError> {
        let params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("offset", offset.to_string()),
            ("count", count.to_string()),
        ]);
        let v = self.client.call("audio.get", &params).await?;
        let items = items_of(&v);
        let total = count_of(&v, offset + items.len());
        Ok((items, total))
    }

    /// Loads a page of tracks from a VK album / playlist by numeric id.
    pub async fn album_tracks(
        &self,
        owner_id: i64,
        album_id: i64,
        access_key: Option<&str>,
        offset: usize,
        count: usize,
    ) -> Result<Vec<VkAudio>, VkError> {
        let mut params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("album_id", album_id.to_string()),
            ("offset", offset.to_string()),
            ("count", count.to_string()),
        ]);
        if let Some(k) = access_key {
            params.push(("access_key", k.to_string()));
        }
        let v = self.client.call("audio.get", &params).await?;
        Ok(items_of(&v))
    }

    /// Re-resolves fresh stream URLs for known audio ids (`audio.getById`).
    pub async fn audio_by_id(&self, keys: &[String]) -> Result<Vec<VkAudio>, VkError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let params = Self::p(&[("audios", keys.join(","))]);
        let v = self.client.call("audio.getById", &params).await?;
        Ok(items_of(&v))
    }

    pub async fn audio_catalog(
        &self,
        url: Option<&str>,
        owner_id: Option<i64>,
    ) -> Result<VkFeed, VkError> {
        let mut params: Vec<(&str, String)> = vec![("extended", "1".to_string())];
        if let Some(url) = url {
            params.push(("url", url.to_string()));
        }
        if let Some(owner) = owner_id {
            params.push(("owner_id", owner.to_string()));
        }
        let v = self.client.call("catalog.getAudio", &params).await?;
        Ok(VkFeed::from_response(&v))
    }

    pub async fn section(
        &self,
        section_id: &str,
        start_from: Option<&str>,
    ) -> Result<VkFeed, VkError> {
        let mut params: Vec<(&str, String)> = vec![
            ("extended", "1".to_string()),
            ("section_id", section_id.to_string()),
            ("need_blocks", "1".to_string()),
        ];
        if let Some(s) = start_from {
            params.push(("start_from", s.to_string()));
        }
        let v = self.client.call("catalog.getSection", &params).await?;
        Ok(VkFeed::from_response(&v))
    }

    pub async fn browse_section(&self, id: &str, cursor: Option<&str>) -> Result<VkFeed, VkError> {
        if let Some(url) = id
            .strip_prefix("catalog:")
            .filter(|url| super::catalog_route(url).is_some())
        {
            if let Some(cursor) = cursor
                && let Some(section) = url::Url::parse(url).ok().and_then(|u| {
                    u.query_pairs()
                        .find(|(k, _)| k == "section_id")
                        .map(|(_, v)| v.into_owned())
                })
            {
                return self.section(&section, Some(cursor)).await;
            }
            let mut feed = self.audio_catalog(Some(url), None).await?;
            feed.next_from = None;
            if feed.audios.is_empty()
                && feed.blocks.is_empty()
                && feed.playlists.is_empty()
                && let Some(key) = feed.default_section.as_deref()
            {
                return self.section(key, cursor).await;
            }
            return Ok(feed);
        }
        if let Some(key) = id.strip_prefix("audio:") {
            return Ok(VkFeed {
                audios: self.audio_by_id(&[key.to_owned()]).await?,
                ..Default::default()
            });
        }
        if id == "for-you" {
            let audios = self.recommendations(None, 100, 0).await?;
            if audios.is_empty() {
                return Err(VkError::Parse("VK пока не вернул рекомендации".into()));
            }
            return Ok(VkFeed {
                audios,
                ..Default::default()
            });
        }
        if let Some(block_id) = id.strip_prefix("more:") {
            let cursor = cursor.unwrap_or_default();
            let v = self
                .client
                .call(
                    "catalog.getBlockItems",
                    &[
                        ("block_id", block_id.to_owned()),
                        ("start_from", cursor.into()),
                        ("count", "100".into()),
                        ("extended", "1".into()),
                    ],
                )
                .await?;
            let mut feed = VkFeed::from_response(&v);
            feed.next_from = val_str(&v["block"], "next_from").into();
            if feed.next_from.as_deref() == Some(cursor) {
                feed.next_from = None;
            }
            return Ok(feed);
        }
        if let Some(query) = id.strip_prefix("clips:") {
            let offset = cursor
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or_default();
            let v = self
                .client
                .call(
                    "video.search",
                    &[
                        ("q", format!("{} клип", query.trim())),
                        ("count", "24".into()),
                        ("offset", offset.to_string()),
                        ("adult", "0".into()),
                    ],
                )
                .await?;
            let rows = v["items"].as_array().cloned().unwrap_or_default();
            let end = offset + rows.len();
            let links = rows.iter().filter_map(super::music_video).collect();
            return Ok(VkFeed {
                blocks: vec![VkBlock {
                    data_type: "videos".into(),
                    title: "Музыкальные видео".into(),
                    links,
                    ..Default::default()
                }],
                next_from: (!rows.is_empty() && end < count_of(&v, end)).then(|| end.to_string()),
                ..Default::default()
            });
        }
        if let Some(peer) = id.strip_prefix("peer:").and_then(|s| s.parse::<i64>().ok()) {
            let mut p = vec![
                ("peer_id", peer.to_string()),
                ("media_type", "audio".into()),
                ("count", "50".into()),
            ];
            if let Some(c) = cursor {
                p.push(("start_from", c.to_string()))
            }
            let v = self
                .client
                .call("messages.getHistoryAttachments", &p)
                .await?;
            let audios = v["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| VkAudio::from_json(&x["attachment"]["audio"]))
                .collect();
            return Ok(VkFeed {
                audios,
                next_from: v["next_from"].as_str().map(str::to_string),
                ..Default::default()
            });
        }
        if let Some(user) = id
            .strip_prefix("friend:")
            .and_then(|s| s.parse::<i64>().ok())
        {
            let offset = cursor
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or_default();
            let v = self
                .client
                .call(
                    "audio.get",
                    &[
                        ("owner_id", user.to_string()),
                        ("count", "100".into()),
                        ("offset", offset.to_string()),
                    ],
                )
                .await?;
            let audios = items_of(&v);
            let next = offset + audios.len();
            return Ok(VkFeed {
                audios,
                next_from: (next > offset && next < count_of(&v, next)).then(|| next.to_string()),
                ..Default::default()
            });
        }
        if matches!(id, "dialogs" | "friends") {
            let friends = id == "friends";
            let offset = cursor
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or_default();
            let mut p = vec![
                ("count", "50".to_string()),
                ("offset", offset.to_string()),
                ("fields", "photo_200".to_string()),
            ];
            if !friends {
                p.push(("extended", "1".into()))
            }
            let v = self
                .client
                .call(
                    if friends {
                        "friends.get"
                    } else {
                        "messages.getConversations"
                    },
                    &p,
                )
                .await?;
            let mut b = VkBlock {
                title: if friends {
                    "Музыка друзей"
                } else {
                    "Аудиозаписи из диалогов"
                }
                .into(),
                ..Default::default()
            };
            let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
            for entry in items {
                let dialog = &entry["conversation"];
                let Some(i) = (if friends {
                    val_i64(entry, "id")
                } else {
                    val_i64(&dialog["peer"], "id")
                }) else {
                    continue;
                };
                let person = if friends {
                    entry
                } else {
                    v["profiles"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|p| val_i64(p, "id") == Some(i))
                        .unwrap_or(&dialog["chat_settings"])
                };
                let mut title = format!(
                    "{} {}",
                    val_str(person, "first_name"),
                    val_str(person, "last_name")
                )
                .trim()
                .to_string();
                if title.is_empty() {
                    title = val_str(person, "title")
                }
                if title.is_empty() {
                    continue;
                }
                let prefix = if friends { "friend" } else { "peer" };
                b.links.push(CatalogLink {
                    title,
                    subtitle: if friends {
                        "Музыка"
                    } else {
                        "Вложения"
                    }
                    .into(),
                    image: pick_photo(person),
                    destination: format!("{prefix}:{i}"),
                });
            }
            let next = offset + items.len();
            return Ok(VkFeed {
                blocks: vec![b],
                next_from: (next > offset && next < count_of(&v, next)).then(|| next.to_string()),
                ..Default::default()
            });
        }
        self.section(id, cursor).await
    }
    pub async fn block_items(&self, block_id: &str) -> Result<VkFeed, VkError> {
        let params = Self::p(&[
            ("extended", "1".to_string()),
            ("block_id", block_id.to_string()),
        ]);
        let v = self.client.call("catalog.getBlockItems", &params).await?;
        Ok(VkFeed::from_response(&v))
    }

    /// Global VK music search (`catalog.getAudioSearch`).
    pub async fn search(&self, query: &str, context: Option<&str>) -> Result<VkFeed, VkError> {
        let mut params: Vec<(&str, String)> = vec![("extended", "1".to_string())];
        let q = query.trim();
        if q.is_empty() {
            params.push(("need_blocks", "1".to_string()));
        } else {
            params.push(("query", q.to_string()));
        }
        if let Some(c) = context {
            params.push(("context", c.to_string()));
        }
        let v = self.client.call("catalog.getAudioSearch", &params).await?;
        let mut feed = VkFeed::from_response(&v);
        // The search response may expose `audios` directly without blocks.
        if feed.audios.is_empty() {
            feed.audios = items_of(&v);
        }
        Ok(feed)
    }

    /// Classic audio search, used as a secondary source of playable tracks.
    pub async fn audio_search(
        &self,
        query: &str,
        offset: usize,
        count: usize,
    ) -> Result<Vec<VkAudio>, VkError> {
        let params = Self::p(&[
            ("q", query.trim().to_string()),
            ("auto_complete", "1".into()),
            ("sort", "0".into()),
            ("count", count.to_string()),
            ("offset", offset.to_string()),
        ]);
        let v = self.client.call("audio.search", &params).await?;
        Ok(items_of(&v))
    }

    pub async fn artist_page(&self, id: &str, name: &str) -> Result<VkFeed, VkError> {
        if !id.is_empty()
            && let Ok(feed) = self.artist(id).await
            && feed
                .blocks
                .iter()
                .any(|b| !b.audios.is_empty() || !b.playlists.is_empty() || !b.links.is_empty())
        {
            return Ok(feed);
        }
        let primary = name.split([',', '&']).next().unwrap_or(name).trim();
        let normalize = |s: &str| {
            s.trim()
                .trim_end_matches('.')
                .to_lowercase()
                .replace('ё', "е")
        };
        for q in [name, primary] {
            let mut candidates = self.search(q, None).await?;
            if let Some(sec) = candidates.default_section.clone()
                && let Ok(all) = self.section(&sec, None).await
            {
                candidates.merge_from(all)
            }
            if let Some(ar) = candidates
                .artists
                .iter()
                .find(|a| normalize(&a.name) == normalize(q))
                && let Ok(feed) = self.artist(&ar.id).await
            {
                return Ok(feed);
            }
            if let Ok(r) = self
                .client
                .call(
                    "audio.searchArtists",
                    &[("q", q.into()), ("count", "10".into())],
                )
                .await
                && let Some(found) = r["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|a| normalize(&val_str(a, "name")) == normalize(q))
            {
                let key = val_str(found, "id");
                if !key.is_empty() {
                    return self.artist(&key).await;
                }
            }
            if name == primary {
                break;
            }
        }
        Err(VkError::Parse("VK не нашёл страницу этого артиста".into()))
    }
    pub async fn artist(&self, artist_id: &str) -> Result<VkFeed, VkError> {
        let params = Self::p(&[
            ("extended", "1".to_string()),
            ("need_blocks", "1".to_string()),
            ("artist_id", artist_id.to_string()),
        ]);
        let v = self.client.call("catalog.getAudioArtist", &params).await?;
        let mut feed = VkFeed::from_response(&v);
        if feed.blocks.is_empty()
            && let Some(id) = feed
                .default_section
                .clone()
                .or_else(|| feed.sections.first().map(|s| s.id.clone()))
        {
            feed.merge_from(self.section(&id, None).await?);
        }
        Ok(feed)
    }

    pub async fn user_audio(&self, owner_id: i64) -> Result<VkFeed, VkError> {
        self.audio_catalog(None, Some(owner_id)).await
    }

    pub async fn playlists(&self, owner_id: i64) -> Result<Vec<VkPlaylist>, VkError> {
        let mut out = Vec::new();
        let mut keys = std::collections::BTreeSet::new();
        let mut offset = 0;
        loop {
            let params = [
                ("owner_id", owner_id.to_string()),
                ("count", "100".into()),
                ("offset", offset.to_string()),
            ];
            let v = self.client.call("audio.getPlaylists", &params).await?;
            let list = v["items"]
                .as_array()
                .or_else(|| v["playlists"].as_array())
                .or_else(|| v.as_array())
                .ok_or_else(|| VkError::Parse("Не удалось прочитать список плейлистов".into()))?;
            let prev = out.len();
            out.extend(
                list.iter()
                    .filter_map(VkPlaylist::from_json)
                    .filter(|p| keys.insert((p.owner_id, p.id))),
            );
            offset += list.len();
            if out.len() == prev || offset >= count_of(&v, offset) {
                break;
            }
        }
        Ok(out)
    }

    /// Loads the full playlist descriptor including its tracks.
    pub async fn playlist(
        &self,
        owner_id: i64,
        playlist_id: i64,
        access_key: &str,
        offset: usize,
        count: usize,
    ) -> Result<(VkPlaylist, Vec<VkAudio>, usize), VkError> {
        let mut params = vec![
            ("v".to_string(), super::API_VERSION.to_string()),
            ("lang".to_string(), "ru".to_string()),
            ("audio_count".to_string(), count.to_string()),
            ("need_playlist".to_string(), "1".to_string()),
            ("owner_id".to_string(), owner_id.to_string()),
            ("func_v".to_string(), "10".to_string()),
            ("id".to_string(), playlist_id.to_string()),
            ("audio_offset".to_string(), offset.to_string()),
            ("count".to_string(), "10".to_string()),
            ("need_owner".to_string(), "0".to_string()),
        ];
        if !access_key.is_empty() {
            params.push(("access_key".to_string(), access_key.to_string()));
        }
        let v = self.client.call_s("execute.getPlaylist", &params).await?;
        let playlist_val = v.get("playlist").cloned().unwrap_or(Value::Null);
        let playlist = VkPlaylist::from_json(&playlist_val).unwrap_or(VkPlaylist {
            id: playlist_id,
            owner_id,
            access_key: access_key.to_string(),
            ..Default::default()
        });
        let mut tracks = playlist.tracks.clone();
        let direct = items_of(&v);
        for a in direct {
            if !tracks
                .iter()
                .any(|x| x.id == a.id && x.owner_id == a.owner_id)
            {
                tracks.push(a);
            }
        }
        if tracks.is_empty() {
            // Fallback to `audio.get` with the playlist id.
            let mut params = vec![
                ("playlist_id".to_string(), playlist_id.to_string()),
                ("owner_id".to_string(), owner_id.to_string()),
                ("offset".to_string(), offset.to_string()),
                ("count".to_string(), count.to_string()),
            ];
            if !access_key.is_empty() {
                params.push(("access_key".to_string(), access_key.to_string()));
            }
            if let Ok(v) = self.client.call_s("audio.get", &params).await {
                tracks = items_of(&v);
            }
        }
        let total = if playlist.count > 0 {
            playlist.count
        } else {
            offset + tracks.len()
        };
        Ok((playlist, tracks, total))
    }

    pub async fn add_audio(&self, audio: &VkAudio) -> Result<Option<i64>, VkError> {
        let mut params = vec![
            ("audio_id".to_string(), audio.id.to_string()),
            ("owner_id".to_string(), audio.owner_id.to_string()),
        ];
        if !audio.access_key.is_empty() {
            params.push(("access_key".to_string(), audio.access_key.clone()));
        }
        let p: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        let answer = self.client.call("audio.add", &p).await?;
        Ok(answer
            .as_i64()
            .or_else(|| answer.as_str()?.parse().ok())
            .or_else(|| val_i64(&answer, "audio_id"))
            .or_else(|| val_i64(&answer, "id"))
            .filter(|id| *id > 0))
    }

    pub async fn delete_audio(&self, owner_id: i64, audio_id: i64) -> Result<(), VkError> {
        let params = Self::p(&[
            ("audio_id", audio_id.to_string()),
            ("owner_id", owner_id.to_string()),
        ]);
        self.client.call("audio.delete", &params).await?;
        Ok(())
    }

    pub async fn add_like(&self, audio: &VkAudio) -> Result<(), VkError> {
        let params = Self::p(&[("audio_ids", audio.key())]);
        self.client.call("audio.addLike", &params).await?;
        Ok(())
    }

    pub async fn remove_like(&self, audio: &VkAudio) -> Result<(), VkError> {
        let params = Self::p(&[("audio_ids", audio.key())]);
        self.client.call("audio.removeLike", &params).await?;
        Ok(())
    }

    pub async fn add_dislike(&self, audio: &VkAudio) -> Result<bool, VkError> {
        let params = Self::p(&[("audio_ids", audio.key())]);
        let v = self.client.call("audio.addDislike", &params).await?;
        Ok(val_i64(&v, "response").unwrap_or_else(|| v.as_i64().unwrap_or(1)) != 0)
    }

    pub async fn remove_dislike(&self, audio: &VkAudio) -> Result<bool, VkError> {
        let params = Self::p(&[("audio_ids", audio.key())]);
        let v = self.client.call("audio.removeDislike", &params).await?;
        Ok(val_i64(&v, "response").unwrap_or_else(|| v.as_i64().unwrap_or(1)) != 0)
    }

    pub async fn add_to_playlist(
        &self,
        owner_id: i64,
        playlist_id: i64,
        audio_ids: &[String],
    ) -> Result<(), VkError> {
        let params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("playlist_id", playlist_id.to_string()),
            ("audio_ids", audio_ids.join(",")),
        ]);
        self.client.call("audio.addToPlaylist", &params).await?;
        Ok(())
    }

    pub async fn remove_from_playlist(
        &self,
        owner_id: i64,
        playlist_id: i64,
        audio_ids: &[String],
    ) -> Result<(), VkError> {
        let params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("playlist_id", playlist_id.to_string()),
            ("audio_ids", audio_ids.join(",")),
        ]);
        self.client
            .call("audio.removeFromPlaylist", &params)
            .await?;
        Ok(())
    }

    pub async fn create_playlist(
        &self,
        owner_id: i64,
        title: &str,
        description: &str,
        audio_ids: &[String],
    ) -> Result<i64, VkError> {
        let mut params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("title", title.to_string()),
            ("description", description.to_string()),
            ("no_discover", "0".into()),
        ]);
        if !audio_ids.is_empty() {
            params.push(("audio_ids", audio_ids.join(",")));
        }
        let v = self.client.call("audio.createPlaylist", &params).await?;
        let id = if let Some(pl) = v.get("data").and_then(|d| d.get("playlist")) {
            // Some VK versions wrap the playlist in `{data: {playlist: {...}}}`.
            val_i64(pl, "id")
        } else {
            val_i64(&v, "id")
        };
        id.ok_or_else(|| VkError::Parse("VK не вернул идентификатор плейлиста".into()))
    }

    pub async fn edit_playlist(
        &self,
        owner_id: i64,
        playlist_id: i64,
        title: &str,
        description: &str,
        audio_ids: &[String],
    ) -> Result<(), VkError> {
        let params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("playlist_id", playlist_id.to_string()),
            ("title", title.to_string()),
            ("description", description.to_string()),
            ("audio_ids", audio_ids.join(",")),
            ("no_discover", "0".into()),
        ]);
        self.client.call("audio.editPlaylist", &params).await?;
        Ok(())
    }

    pub async fn delete_playlist(&self, owner_id: i64, playlist_id: i64) -> Result<(), VkError> {
        let params = Self::p(&[
            ("owner_id", owner_id.to_string()),
            ("playlist_id", playlist_id.to_string()),
        ]);
        self.client.call("audio.deletePlaylist", &params).await?;
        Ok(())
    }

    pub async fn follow_playlist(
        &self,
        owner_id: i64,
        playlist_id: i64,
        access_key: &str,
    ) -> Result<(), VkError> {
        let mut params = vec![
            ("playlist_id".to_string(), playlist_id.to_string()),
            ("owner_id".to_string(), owner_id.to_string()),
        ];
        if !access_key.is_empty() {
            params.push(("access_key".to_string(), access_key.to_string()));
        }
        let p: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        self.client.call("audio.followPlaylist", &p).await?;
        Ok(())
    }

    pub async fn reorder_audio(
        &self,
        audio_id: i64,
        owner_id: i64,
        playlist_id: i64,
        before: Option<i64>,
        after: Option<i64>,
    ) -> Result<(), VkError> {
        let mut params = vec![
            ("audio_id".to_string(), audio_id.to_string()),
            ("owner_id".to_string(), owner_id.to_string()),
            ("playlist_id".to_string(), playlist_id.to_string()),
        ];
        if let Some(b) = before {
            params.push(("before".to_string(), b.to_string()));
        }
        if let Some(a) = after {
            params.push(("after".to_string(), a.to_string()));
        }
        let p: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        self.client.call("audio.reorder", &p).await?;
        Ok(())
    }

    pub async fn follow_artist(&self, artist_id: &str, reference_id: &str) -> Result<(), VkError> {
        let params = Self::p(&[
            ("artist_id", artist_id.to_string()),
            ("reference_id", reference_id.to_string()),
        ]);
        self.client.call("audio.followArtist", &params).await?;
        Ok(())
    }

    pub async fn unfollow_artist(
        &self,
        artist_id: &str,
        reference_id: &str,
    ) -> Result<(), VkError> {
        let params = Self::p(&[
            ("artist_id", artist_id.to_string()),
            ("reference_id", reference_id.to_string()),
        ]);
        self.client.call("audio.unfollowArtist", &params).await?;
        Ok(())
    }

    /// Fetches VK lyrics by `owner_id_id_access_key` (or `owner_id_id` without an access key).
    pub async fn lyrics(&self, audio_key: &str) -> Result<Option<VkLyrics>, VkError> {
        let params = Self::p(&[("audio_id", audio_key.to_string())]);
        let v = self.client.call("audio.getLyrics", &params).await?;
        Ok(VkLyrics::from_json(&v))
    }

    pub async fn stream_mix_audios(
        &self,
        mix_id: &str,
        options: Option<&str>,
        entity: Option<&str>,
    ) -> Result<Vec<VkAudio>, VkError> {
        // VK advances the stream itself. Reuse its source and tuning on every request.
        let source = if mix_id == "common" { "vk_mix" } else { mix_id };
        let mut params = vec![("mix_id", source.to_string())];
        if let Some(value) = options {
            params.push(("options", value.to_owned()));
        }
        if let Some(key) = entity {
            params.push(("entity_id", key.to_owned()));
        }
        let v = self
            .client
            .call("audio.getStreamMixAudios", &params)
            .await?;
        Ok(items_of(&v))
    }
    pub async fn mix_settings(&self, mix_id: &str) -> Result<Value, VkError> {
        let params = Self::p(&[("mix_id", mix_id.to_string())]);
        self.client
            .call("audio.getStreamMixSettings", &params)
            .await
    }

    pub async fn recommendations(
        &self,
        target_audio: Option<&str>,
        count: usize,
        offset: usize,
    ) -> Result<Vec<VkAudio>, VkError> {
        let mut params = vec![
            ("count".to_string(), count.to_string()),
            ("offset".to_string(), offset.to_string()),
        ];
        if let Some(t) = target_audio {
            params.push(("target_audio".to_string(), t.to_string()));
        }
        let p: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        let v = self.client.call("audio.getRecommendations", &p).await?;
        Ok(items_of(&v))
    }

    pub async fn popular(
        &self,
        genre_id: Option<i64>,
        offset: usize,
        count: usize,
    ) -> Result<Vec<VkAudio>, VkError> {
        let mut params = vec![
            ("count".to_string(), count.to_string()),
            ("offset".to_string(), offset.to_string()),
        ];
        if let Some(g) = genre_id {
            params.push(("genre_id".to_string(), g.to_string()));
        }
        let p: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        let v = self.client.call("audio.getPopular", &p).await?;
        Ok(items_of(&v))
    }

    /// The user's recent listening history from VK (`audio.getRecent` is not public;
    /// VK exposes history through the catalog "recent" section, so callers cache it locally).
    /// Resolves additional artist metadata (used for search artist cards/albums).
    pub fn parse_artist(v: &Value) -> Option<VkArtist> {
        VkArtist::from_json(v)
    }

    pub fn parse_album(v: &Value) -> Option<VkAlbum> {
        VkAlbum::from_json(v)
    }
}

// Helpers used by other modules that decode non-audio VK fields.
#[allow(dead_code)]
pub(crate) fn field_str(v: &Value, key: &str) -> String {
    val_str(v, key)
}
#[allow(dead_code)]
pub(crate) fn field_bool(v: &Value, key: &str) -> bool {
    val_bool(v, key)
}
