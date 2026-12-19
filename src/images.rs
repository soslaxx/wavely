use eframe::egui::*;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Branded placeholder used when a track/playlist has no artwork.
pub const NO_ART: usize = 999_999;
const REMOTE_BASE: usize = 1_000_000;
const REMOTE_BG_BASE: usize = 2_000_000_000;

pub fn init(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (name, data) in [
        (
            "regular",
            include_bytes!("../assets/fonts/450.ttf").as_slice(),
        ),
        (
            "medium",
            include_bytes!("../assets/fonts/600.ttf").as_slice(),
        ),
        ("bold", include_bytes!("../assets/fonts/720.ttf").as_slice()),
    ] {
        f.font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
        let mut family = f.families[&FontFamily::Proportional].clone();
        family.insert(0, name.into());
        f.families.insert(FontFamily::Name(name.into()), family);
    }
    f.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "regular".into());
    ctx.set_fonts(f);
    for &(name, svg) in ICONS {
        let s = String::from_utf8_lossy(svg)
            .replace("currentColor", "white")
            .replace("stroke-width=\"2\"", "stroke-width=\"1.85\"");
        let tree = resvg::usvg::Tree::from_str(&s, &Default::default()).unwrap();
        let mut px = resvg::tiny_skia::Pixmap::new(72, 72).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(3., 3.),
            &mut px.as_mut(),
        );
        let tex = ctx.load_texture(
            name,
            ColorImage::from_rgba_premultiplied([72, 72], px.data()),
            TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| d.insert_temp(Id::new(("svg", name)), tex));
    }
}
pub type Palette = [[f32; 3]; 2];
pub const DEFAULT: Palette = [[0.06, 0.48, 0.62], [0.57, 0.19, 0.38]];
type Key = (usize, bool);
type Decoded = (Key, ColorImage, Palette);

fn palette_of(pixels: &image::RgbaImage) -> Palette {
    let mut palette = DEFAULT;
    for (n, col) in palette.iter_mut().enumerate() {
        let mut sum = [0.; 3];
        let mut weights = 0.;
        for (x, y, p) in pixels.enumerate_pixels().step_by(13) {
            let rgb = [p.0[0], p.0[1], p.0[2]];
            let sat = (*rgb.iter().max().unwrap() - *rgb.iter().min().unwrap()) as f32 / 255.;
            let weight = (sat * sat + 0.006)
                * if (x + y < (pixels.width() + pixels.height()) / 2) == (n == 0) {
                    1.
                } else {
                    0.06
                };
            for k in 0..3 {
                sum[k] += rgb[k] as f32 * weight;
            }
            weights += weight;
        }
        let max = sum[0].max(sum[1]).max(sum[2]).max(weights * 96.);
        for k in 0..3 {
            col[k] = sum[k] / max * 0.78 + col[k] * 0.1;
        }
    }
    palette
}

fn decode(key: Key) -> Option<Decoded> {
    let (i, thumb) = key;
    let i = if i >= 100 { (i - 100) % 80 } else { i };
    let data = if i >= 82 {
        MOODS.get(i - 82)?
    } else {
        COVERS.get(i)?
    };
    // Keep the small source hot for list rows, decode the large print only on demand.
    let bytes = if i == 6 && !thumb && key.0 < 80 {
        include_bytes!("../assets/covers/006-hd.png").as_slice()
    } else {
        data.1
    };
    let mut im = image::load_from_memory(bytes).ok()?;
    if key.0 >= 100 {
        let param = (key.0 - 100) / 80;
        let blur = param % 11;
        let saturation = param / 11;
        im = im.thumbnail(384, 384);
        if blur > 0 {
            im = im.blur(blur as f32 * 0.48)
        }
        let mut pixels = im.into_rgb8();
        for p in pixels.pixels_mut() {
            let [r, g, b] = p.0;
            let l = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
            for c in &mut p.0 {
                *c = (l + (*c as f32 - l) * saturation as f32 / 10.) as u8
            }
        }
        im = image::DynamicImage::ImageRgb8(pixels);
    } else if thumb {
        im = im.thumbnail(112, 112);
    }
    let pixels = im.to_rgba8();
    let palette = palette_of(&pixels);
    Some((
        key,
        ColorImage::from_rgba_unmultiplied([pixels.width() as _, pixels.height() as _], &pixels),
        palette,
    ))
}

fn art_cache_dir() -> PathBuf {
    crate::accounts::data_dir().join("cache").join("art")
}

fn cache_file(url: &str) -> PathBuf {
    let mut h = Sha256::new();
    h.update(url.as_bytes());
    let digest = h.finalize();
    let name: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    art_cache_dir().join(format!("{name}.img"))
}

fn load_remote_bytes(client: &reqwest::blocking::Client, url: &str) -> Option<Vec<u8>> {
    let path = cache_file(url);
    if let Ok(bytes) = std::fs::read(&path)
        && !bytes.is_empty()
    {
        return Some(bytes);
    }
    let resp = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "Wavely/0.4 (Windows)")
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().ok()?.to_vec();
    if bytes.is_empty() {
        return None;
    }
    if std::fs::create_dir_all(art_cache_dir()).is_ok() {
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&tmp, &bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    Some(bytes)
}

fn decode_remote(
    client: &reqwest::blocking::Client,
    urls: &Arc<Mutex<HashMap<usize, String>>>,
    key: Key,
) -> Option<Decoded> {
    let (art_id, thumb) = if key.0 >= REMOTE_BG_BASE {
        let off = key.0 - REMOTE_BG_BASE;
        (REMOTE_BASE + off / 512, false)
    } else {
        (key.0, key.1)
    };
    let url = urls.lock().ok()?.get(&art_id)?.clone();
    let bytes = load_remote_bytes(client, &url)?;
    let mut im = image::load_from_memory(&bytes).ok()?;
    if key.0 >= REMOTE_BG_BASE {
        let off = key.0 - REMOTE_BG_BASE;
        let param = off % 512;
        let saturation = param / 11;
        let blur = param % 11;
        im = im.thumbnail(384, 384);
        if blur > 0 {
            im = im.blur(blur as f32 * 0.48);
        }
        let mut pixels = im.into_rgb8();
        for p in pixels.pixels_mut() {
            let [r, g, b] = p.0;
            let l = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
            for c in &mut p.0 {
                *c = (l + (*c as f32 - l) * saturation as f32 / 10.).clamp(0., 255.) as u8;
            }
        }
        im = image::DynamicImage::ImageRgb8(pixels);
    } else if thumb {
        im = im.thumbnail(96, 96);
    } else if im.width() > 1024 || im.height() > 1024 {
        im = im.thumbnail(1024, 1024);
    }
    let pixels = im.to_rgba8();
    let palette = palette_of(&pixels);
    Some((
        key,
        ColorImage::from_rgba_unmultiplied([pixels.width() as _, pixels.height() as _], &pixels),
        palette,
    ))
}

fn bg_key(i: usize, blur: f32, saturation: f32) -> Key {
    let blur = blur.clamp(0., 1.);
    let saturation = saturation.clamp(0., 1.8);
    let bp = (blur * 10.).round() as usize;
    let sp = (saturation * 10.).round() as usize;
    if (REMOTE_BASE..REMOTE_BG_BASE).contains(&i) {
        (
            REMOTE_BG_BASE + (i - REMOTE_BASE) * 512 + sp * 11 + bp,
            false,
        )
    } else {
        (100 + i + 80 * (bp + 11 * sp), false)
    }
}

pub struct Images {
    tx: mpsc::SyncSender<Key>,
    rx: mpsc::Receiver<Decoded>,
    pending: Arc<Mutex<HashSet<Key>>>,
    failed: Arc<Mutex<HashSet<Key>>>,
    urls: Arc<Mutex<HashMap<usize, String>>>,
    map: HashMap<Key, (TextureHandle, u64)>,
    pub colors: HashMap<usize, Palette>,
    tick: u64,
}
impl Images {
    pub fn start(ctx: &Context) -> Self {
        let (tx, jobs) = mpsc::sync_channel::<Key>(48);
        let jobs = Arc::new(Mutex::new(jobs));
        let (out, rx) = mpsc::channel();
        let pending = Arc::new(Mutex::new(HashSet::new()));
        let failed: Arc<Mutex<HashSet<Key>>> = Arc::new(Mutex::new(HashSet::new()));
        let urls: Arc<Mutex<HashMap<usize, String>>> = Arc::new(Mutex::new(HashMap::new()));
        for n in 0..3 {
            let (jobs, out, ctx, needs, failed, urls) = (
                jobs.clone(),
                out.clone(),
                ctx.clone(),
                pending.clone(),
                failed.clone(),
                urls.clone(),
            );
            std::thread::spawn(move || {
                let client = reqwest::blocking::Client::builder()
                    .timeout(Duration::from_secs(20))
                    .connect_timeout(Duration::from_secs(8))
                    .build()
                    .ok();
                loop {
                    let job = jobs.lock().unwrap().recv();
                    let Ok(key) = job else { break };
                    if !needs.lock().unwrap().contains(&key) {
                        continue;
                    }
                    let decoded = if key.0 >= REMOTE_BASE {
                        match &client {
                            Some(c) => decode_remote(c, &urls, key),
                            None => None,
                        }
                    } else {
                        decode(key)
                    };
                    if let Some(data) = decoded {
                        if out.send(data).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    } else {
                        // Do not retry a failed artwork every frame; it is retried on next launch.
                        needs.lock().unwrap().remove(&key);
                        if key.0 >= REMOTE_BASE
                            && let Ok(mut f) = failed.lock()
                        {
                            f.insert(key);
                        }
                    }
                    if n == 0 {
                        // keep thread name stable for debugger
                    }
                }
            });
        }
        Self {
            tx,
            rx,
            pending,
            failed,
            urls,
            map: HashMap::new(),
            colors: HashMap::new(),
            tick: 0,
        }
    }
    /// Registers a remote artwork URL under an allocated art id.
    pub fn register_url(&mut self, id: usize, url: &str) {
        if let Ok(mut map) = self.urls.lock() {
            map.insert(id, url.to_string());
        }
    }
    pub fn clear(&mut self) {
        self.pending.lock().unwrap().clear();
        self.failed.lock().unwrap().clear();
        self.map.clear();
    }
    pub fn size(&self) -> usize {
        self.map.values().map(|(h, _)| h.byte_size()).sum()
    }
    pub fn update(&mut self, c: &Context, limit: usize) {
        for (key, image, color) in self.rx.try_iter() {
            self.pending.lock().unwrap().remove(&key);
            if key.0 < 80 || (REMOTE_BASE..REMOTE_BG_BASE).contains(&key.0) {
                self.colors.entry(key.0).or_insert(color);
            }
            self.map.insert(
                key,
                (
                    c.load_texture("art", image, TextureOptions::LINEAR),
                    self.tick,
                ),
            );
        }
        while self.map.len() > limit.max(24) || self.size() > 192 * 1024 * 1024 {
            let k = *self.map.iter().min_by_key(|(_, (_, t))| *t).unwrap().0;
            self.map.remove(&k);
        }
    }
    pub fn background(
        &mut self,
        u: &Ui,
        i: usize,
        r: Rect,
        blur: f32,
        saturation: f32,
        opacity: f32,
    ) -> bool {
        let key = bg_key(i, blur, saturation);
        self.tick += 1;
        if let Some((tex, t)) = self.map.get_mut(&key) {
            *t = self.tick;
            let ratio = tex.aspect_ratio() / r.aspect_ratio();
            let uv = Rect::from_center_size(
                pos2(0.5, 0.5),
                vec2((1. / ratio).min(1.), ratio.min(1.)) / 1.12,
            );
            u.painter()
                .image(tex.id(), r, uv, Color32::WHITE.gamma_multiply(opacity));
            true
        } else {
            if i >= REMOTE_BASE && !self.failed.lock().unwrap().contains(&key) {
                let mut pending = self.pending.lock().unwrap();
                if !pending.contains(&key) && self.tx.try_send(key).is_ok() {
                    pending.insert(key);
                }
            }
            false
        }
    }
    fn placeholder(&self, u: &Ui, r: Rect, radius: f32) {
        let accent = u.visuals().hyperlink_color;
        let mut mesh = Mesh::default();
        let base = Color32::from_rgb(18, 22, 32);
        let top = base.lerp_to_gamma(accent, 0.22);
        let cols = [top, top, base, base];
        let pos = [
            r.left_top(),
            r.right_top(),
            r.left_bottom(),
            r.right_bottom(),
        ];
        for (p, c) in pos.into_iter().zip(cols) {
            mesh.colored_vertex(p, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(2, 1, 3);
        u.painter().add(mesh);
        let s = r.width().min(r.height());
        u.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            "♪",
            FontId::new((s * 0.42).clamp(14., 120.), FontFamily::Proportional),
            accent.gamma_multiply(0.9),
        );
        let _ = radius;
    }
    pub fn draw(&mut self, u: &Ui, i: usize, r: Rect, radius: f32) {
        if !u.is_rect_visible(r) {
            return;
        }
        self.tick += 1;
        if i == NO_ART || i == usize::MAX || i > REMOTE_BG_BASE {
            self.placeholder(u, r, radius);
            return;
        }
        if i == 81 {
            let p = r.center();
            let d = r.width();
            // A crescent bounded by two circular arcs with shared endpoints.
            let mut mesh = Mesh::default();
            let blue = Color32::from_rgb(70, 87, 242);
            let lilac = Color32::from_rgb(216, 177, 255);
            for j in 0..=48 {
                let t = j as f32 / 48.;
                let outer = Vec2::angled(-1.78 - 4.29 * t) * 0.43;
                let start = Vec2::angled(-1.78) * 0.43;
                let end = Vec2::angled(-6.07) * 0.43;
                let inner = start * (1. - t).powi(2)
                    + vec2(-0.23, 0.23) * (2. * t * (1. - t))
                    + end * t * t;
                let shade = blue.lerp_to_gamma(lilac, 1. - t);
                mesh.colored_vertex(p + d * outer, shade);
                mesh.colored_vertex(p + d * inner, shade.lerp_to_gamma(Color32::WHITE, 0.36));
                if j > 0 {
                    let k = j * 2;
                    mesh.add_triangle(k - 2, k - 1, k);
                    mesh.add_triangle(k, k - 1, k + 1);
                }
            }
            u.painter().add(mesh);
            for (x, y, k) in [
                (0.19, -0.21, 0.16),
                (0.37, -0.4, 0.065),
                (0.34, 0.025, 0.05),
            ] {
                let pos = p + vec2(x, y) * d;
                for i in 0..4 {
                    let dir = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_2);
                    let perp = dir.rot90();
                    u.painter().add(Shape::convex_polygon(
                        vec![
                            pos + dir * k * d,
                            pos + perp * k * d * 0.29,
                            pos - perp * k * d * 0.29,
                        ],
                        Color32::from_rgb(255, 218, 122),
                        Stroke::NONE,
                    ));
                }
            }
            return;
        }
        let key = (
            i,
            r.width() * u.ctx().pixels_per_point() <= 112. && (i < 80 || i >= REMOTE_BASE),
        );
        if !self.map.contains_key(&key)
            && !(i >= REMOTE_BASE && self.failed.lock().unwrap().contains(&key))
        {
            let mut pending = self.pending.lock().unwrap();
            if !pending.contains(&key) && self.tx.try_send(key).is_ok() {
                pending.insert(key);
            }
        }
        let key = if key.1 && !self.map.contains_key(&key) && i < 80 {
            (i, false)
        } else {
            key
        };
        if let Some((tex, t)) = self.map.get_mut(&key) {
            *t = self.tick;
            let ratio = tex.aspect_ratio() / r.aspect_ratio();
            let uv =
                Rect::from_center_size(pos2(0.5, 0.5), vec2((1. / ratio).min(1.), ratio.min(1.)));
            Image::new(&*tex)
                .uv(uv)
                .corner_radius(radius)
                .paint_at(u, r);
        } else if i >= REMOTE_BASE {
            // Artwork is still loading from network/cache.
            fill_placeholder(u, r, radius);
        } else {
            u.painter().rect_filled(r, radius, Color32::from_gray(46));
        }
    }
}

fn fill_placeholder(u: &Ui, r: Rect, radius: f32) {
    let accent = u.visuals().hyperlink_color;
    let base = Color32::from_rgb(24, 27, 36);
    u.painter().rect_filled(r, radius, base);
    let s = r.width().min(r.height());
    u.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        "♪",
        FontId::new((s * 0.36).clamp(12., 110.), FontFamily::Proportional),
        accent.gamma_multiply(0.55),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_full_and_background_textures() {
        for id in [0, 6] {
            let (_, full, _) = decode((id, false)).unwrap();
            let (_, bg, _) = decode((100 + id + 80 * (5 + 11 * 12), false)).unwrap();
            assert!(full.width() >= 1024);
            assert!(bg.width() <= 384);
            assert_eq!(bg.width(), bg.height());
        }
    }
    #[test]
    fn artwork_is_embedded_and_decodes() {
        assert_eq!(COVERS.len(), 80);
        assert_eq!(MOODS.len(), 5);
        for id in (0..80).chain(82..87) {
            let (_, im, palette) = decode((id, true)).expect("local artwork");
            assert!(im.width() <= 112 && im.height() <= 112);
            assert!(palette.iter().flatten().all(|k| k.is_finite()));
        }
    }
}
