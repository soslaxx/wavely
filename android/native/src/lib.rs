#![allow(dead_code, unused_imports)]
include!(concat!(env!("OUT_DIR"), "/modules.rs"));
mod accounts;
mod diagnostics;
#[path = "../../../src/lyrics.rs"]
mod lyrics;
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::jstring,
};
use serde_json::{Value as V, json};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use vk::*;
static RT: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap()
});
static CLIENTS: LazyLock<Mutex<HashMap<i64, VkMusic>>> = LazyLock::new(Default::default);
static VERIFY: Mutex<Option<auth::Challenge>> = Mutex::new(None);

fn unwrap_two_factor(way: &str) -> &str {
    match way {
        "2fa_sms" => "sms",
        "2fa_push" => "push",
        "2fa_callreset" => "callreset",
        "2fa_email" => "email",
        other => other,
    }
}

async fn login(auth: &AuthApi, b: TokenBundle) -> Result<V, VkError> {
    let profile = auth.fetch_profile(&b.access_token, b.user_id).await?;
    let now = accounts::now_ts();
    let s = accounts::Secret {
        access_token: b.access_token,
        saved_at: now,
        expires_at: client::expiry(now, b.expires_in),
        ..Default::default()
    };
    Ok(json!({"profile":profile,"session":s}))
}
async fn run(x: &V) -> Result<V, VkError> {
    let s = |k: &str| x[k].as_str().unwrap_or("");
    let n = |k: &str| x[k].as_i64().unwrap_or(0);
    let op = s("op");
    let id = n("uid");
    let device = s("device");
    let (tx, rx) = std::sync::mpsc::channel();
    let a = AuthApi::new(device).interactive(tx);
    if matches!(
        op,
        "qr" | "poll" | "phone" | "otp" | "check" | "token" | "qrCode"
    ) {
        std::thread::spawn(move || {
            while let Ok(c) = rx.recv() {
                *VERIFY.lock().unwrap() = Some(c)
            }
        });
    }
    let anon = s("anon");
    let sid = s("sid");
    match op {
        "verify" => {
            let mut guard = VERIFY.lock().unwrap();
            if let Some(c) = guard.as_ref() {
                if x.get("answer").is_some() {
                    let _ = guard.take().unwrap().answer.send(s("answer").into());
                } else {
                    return Ok(json!({"url":c.url,"web":c.web}));
                }
            }
            return Ok(json!({}));
        }
        "qr" => {
            let t = a.get_anon_token().await?;
            let q = a.get_auth_code(&t, false).await?;
            return Ok(
                json!({"anon":t,"hash":q.auth_hash,"uuid":q.auth_id,"url":if q.auth_url.is_empty(){q.qr_code_url}else{q.auth_url}}),
            );
        }
        "qrCode" => return Ok(json!({"ok":a.validate_auth_code(anon,s("hash"),s("code")).await?})),
        "poll" => {
            return match a.check_auth_code(anon, s("hash")).await? {
                QrPoll::Confirmed {
                    super_app_token,
                    access_token,
                    expires_in,
                    user_id,
                } => {
                    let b = if let Some(t) = access_token {
                        TokenBundle {
                            access_token: t,
                            user_id,
                            expires_in,
                            refresh_token: None,
                        }
                    } else {
                        a.connect_code_auth(&super_app_token.ok_or(VkError::Cancelled)?, s("uuid"))
                            .await?
                    };
                    login(&a, b).await
                }
                QrPoll::Waiting => Ok(json!({})),
                QrPoll::Scanned => Ok(json!({"scanned":true})),
                _ => Err(VkError::AuthRequired("Обновите QR-код".into())),
            };
        }
        "phone" => {
            let t = a.get_anon_token().await?;
            let r = a.validate_account(&t, s("phone")).await?;
            let mut next = unwrap_two_factor(r.next_method.as_deref().unwrap_or("")).to_string();
            let supported = |m: &str| {
                matches!(
                    m,
                    "sms" | "push" | "callreset" | "email" | "codegen" | "reserve_code"
                )
            };
            let mut methods = Vec::new();
            if !next.is_empty() && next != "password" && !supported(&next) {
                if let Ok(mut list) = a.get_verification_methods(&t, &r.sid).await {
                    list.sort_by_key(|m| m.priority);
                    methods = list
                        .iter()
                        .map(|m| json!({"name":m.name,"priority":m.priority,"info":m.info}))
                        .collect();
                    if let Some(m) = list.iter().find(|m| supported(&m.name)) {
                        next = m.name.clone();
                    }
                }
            }
            return Ok(json!({"anon":t,"sid":r.sid,"next":next,"methods":methods,"has_another":r.has_another}));
        }
        "otp" => {
            let r = a.send_otp(anon, sid, s("method")).await?;
            return Ok(json!({"sid":r.sid,"info":r.info}));
        }
        "check" => {
            let r = a.check_otp(anon, sid, s("method"), s("code")).await?;
            return Ok(json!({"sid":r.sid,"skip":r.can_skip_password,"exist":r.profile_exist}));
        }
        "token" => {
            let grant = {
                let g = s("grant");
                if !g.is_empty() {
                    g.to_string()
                } else if !s("pass").is_empty() {
                    "password".to_string()
                } else {
                    "without_password".to_string()
                }
            };
            let f = a.token_form(
                anon,
                &grant,
                sid,
                s("phone"),
                x["pass"].as_str(),
                x["code"].as_str(),
            );
            return match a.request_token(&f).await? {
                TokenOutcome::Token(b) => login(&a, b).await,
                TokenOutcome::NeedValidation {
                    validation_sid,
                    phone_mask,
                    ..
                } => Ok(json!({"sid":validation_sid,"mask":phone_mask})),
            };
        }
        "logout" => {
            CLIENTS.lock().unwrap().remove(&id);
            accounts::STORE.lock().unwrap().remove(&id);
            return Ok(json!({}));
        }
        "link" => {
            return Ok(
                json!({"route":catalog_route(s("url")),"artist":artist_link(s("url")),"album":album_link(s("url")),"player":player_url(s("url"))}),
            );
        }
        "parse" => return Ok(json!({"lines":lyrics::parse(s("text"))})),
        "words" => {
            return Ok(
                json!({"found":providers::lookup(n("choice") as usize,s("title").into(),s("artist").into(),n("length") as u32,x["plain"]==true).await}),
            );
        }
        _ => {}
    }
    let api = {
        let mut map = CLIENTS.lock().unwrap();
        if let Some(api) = map.get(&id) {
            api.clone()
        } else {
            let k: accounts::Secret =
                serde_json::from_value(x["session"].clone()).map_err(|_| VkError::Cancelled)?;
            if id <= 0 || k.access_token.is_empty() {
                return Err(VkError::Cancelled);
            }
            let c = VkClient::new(&k.access_token, device).with_session(
                id,
                k.exchange_token.clone(),
                k.expires_at,
            );
            accounts::STORE.lock().unwrap().insert(id, k);
            let api = VkMusic::new(c, id);
            map.insert(id, api.clone());
            api
        }
    };
    let off = n("offset") as usize;
    let key = s("key");
    let owner = n("owner");
    let pid = n("pid");
    let keys = serde_json::from_value::<Vec<String>>(x["keys"].clone()).unwrap_or_default();
    let track =
        || serde_json::from_value::<VkAudio>(x["track"].clone()).map_err(|_| VkError::Cancelled);
    Ok(match op {
        "prepare" => {
            api.client.prepare_session().await;
            json!({})
        }
        "library" => {
            let (t, total) = api.my_tracks(id, off, 200).await?;
            json!({"audios":t,"total":total})
        }
        "playlists" => json!({"playlists":api.playlists(id).await?}),
        "playlist" => {
            let (p, t, total) = api.playlist(owner, pid, key, off, 200).await?;
            json!({"playlist":p,"audios":t,"total":total})
        }
        "catalog" => json!(api.audio_catalog(x["url"].as_str(), None).await?),
        "section" => json!(api.browse_section(key, x["cursor"].as_str()).await?),
        "block" => json!(api.block_items(key).await?),
        "artist" => json!(api.artist_page(key, s("name")).await?),
        "search" => {
            let mut f = api.search(key, None).await.unwrap_or_default();
            if let Ok(rows) = api.audio_search(key, 0, 100).await {
                f.audios.extend(rows)
            }
            Ok::<_, VkError>(json!(f))?
        }
        "more" => json!({"audios":api.audio_search(key,off,100).await?}),
        "mix" => {
            json!({"audios":api.stream_mix_audios(key,x["options"].as_str(),x["entity"].as_str()).await?})
        }
        "options" => api.mix_settings("common").await?,
        "related" => json!({"audios":api.recommendations(x["key"].as_str(),80,off).await?}),
        "popular" => json!({"audios":api.popular(None,off,80).await?}),
        "lyrics" => json!(api.lyrics(key).await?.unwrap_or_default()),
        "clip" => {
            let video = key
                .split_once('_')
                .filter(|(o, i)| o.parse::<i64>().is_ok() && i.parse::<u64>().is_ok())
                .ok_or(VkError::Cancelled)?;
            let reply = api
                .client
                .call(
                    "video.get",
                    &[("videos", format!("{}_{}", video.0, video.1))],
                )
                .await?;
            let item = &reply["items"][0];
            let files = &item["files"];
            let stream = [
                "hls", "mp4_1080", "mp4_720", "mp4_480", "mp4_360", "mp4_240",
            ]
            .iter()
            .find_map(|k| {
                files[*k]
                    .as_str()
                    .filter(|url| url.starts_with("https://"))
                    .map(|url| json!({"url":url,"hls":*k=="hls"}))
            });
            stream.unwrap_or_else(|| json!({}))
        }
        "stream" => {
            let rows = api.audio_by_id(&[key.to_string()]).await?;
            let mut urls = vec![];
            let mut hls = vec![];
            if let Some(t) = rows.first() {
                if let Some((_, u)) = t.best_stream() {
                    urls.push(u)
                }
                if let Some(u) = t.url.as_ref()
                    && !urls.contains(u)
                {
                    urls.push(u.clone());
                }
                for (kind, u) in &t.streams {
                    if kind.contains("hls") {
                        hls.push(u.clone());
                    }
                    if !urls.contains(u) {
                        urls.push(u.clone())
                    }
                }
            }
            json!({"urls":urls,"hls":hls})
        }
        "add" => json!({"id":api.add_audio(&track()?).await?}),
        "remove" => json!({"ok":api.delete_audio(owner,pid).await?}),
        "dislike" => json!({"ok":api.add_dislike(&track()?).await?}),
        "undoDislike" => json!({"ok":api.remove_dislike(&track()?).await?}),
        "create" => json!({"id":api.create_playlist(id,s("name"),s("description"),&keys).await?}),
        "edit" => json!({"ok":api.edit_playlist(id,pid,s("name"),s("description"),&keys).await?}),
        "delete" => json!({"ok":api.delete_playlist(id,pid).await?}),
        "save" => json!({"ok":api.follow_playlist(owner,pid,key).await?}),
        "insert" => json!({"ok":api.add_to_playlist(id,pid,&keys).await?}),
        "drop" => json!({"ok":api.remove_from_playlist(id,pid,&keys).await?}),
        "follow" => json!({"ok":api.follow_artist(key,s("reference")).await?}),
        "unfollow" => json!({"ok":api.unfollow_artist(key,s("reference")).await?}),
        _ => return Err(VkError::Cancelled),
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_ru_soslaxx_wavely_Bridge_request(
    mut env: JNIEnv,
    _: JClass,
    input: JString,
) -> jstring {
    let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let raw: String = env.get_string(&input).ok()?.into();
        let x: V = serde_json::from_str(&raw).ok()?;
        let id = x["uid"].as_i64().unwrap_or_default();
        let mut out = match RT.block_on(run(&x)) {
            Ok(data) => json!({"data":data}),
            Err(e) => json!({"error":e.user_message(),"expired":e.is_expired()}),
        };
        if let Some(k) = accounts::read_secret(id) {
            out["secret"] = json!(k)
        }
        Some(out.to_string())
    }))
    .ok()
    .flatten()
    .unwrap_or_else(|| json!({"error":"Ошибка обработки ответа"}).to_string());
    env.new_string(reply)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
