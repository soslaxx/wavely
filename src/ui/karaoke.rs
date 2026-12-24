use super::*;
use crate::lyrics::{LyricsEngine, parse};
use ab_glyph::{Font, FontRef, GlyphId};
use rustybuzz::{Face, UnicodeBuffer};
use unicode_segmentation::UnicodeSegmentation;
const FONTS: [&[u8]; 3] = [
    include_bytes!("../../assets/fonts/450.ttf"),
    include_bytes!("../../assets/fonts/600.ttf"),
    include_bytes!("../../assets/fonts/720.ttf"),
];
#[derive(Default)]
pub(super) struct Karaoke {
    pub engine: LyricsEngine,
    pub source: Option<(usize, bool)>,
    views: [LyricView; 2],
    manual_at: f64,
}
#[derive(Default)]
struct LyricView {
    style: [i32; 7],
    cache: HashMap<usize, Vec<Run>>,
    offsets: Vec<f32>,
    leading: f32,
    clock: Option<(f64, f32, f32)>,
    y: f32,
}
struct Run {
    mask: TextureHandle,
    blur: TextureHandle,
    halo: TextureHandle,
    points: Vec<f32>,
    size: Vec2,
    pad: f32,
    first: usize,
    rtl: bool,
}
fn shape(face: &Face, s: &str) -> rustybuzz::GlyphBuffer {
    let mut b = UnicodeBuffer::new();
    b.push_str(s);
    b.guess_segment_properties();
    rustybuzz::shape(face, &[], b)
}
fn wrap(face: &Face, s: &str, scale: f32, spacing: f32, width: f32) -> Vec<(usize, usize, usize)> {
    let mut result = vec![];
    let mut offset = 0;
    let mut g = 0;
    while offset < s.len() {
        let rest = &s[offset..];
        let mut end = rest.len();
        let mut space = 0;
        let full = shape(face, rest);
        let mut advances = BTreeMap::new();
        for (i, p) in full.glyph_infos().iter().zip(full.glyph_positions()) {
            *advances.entry(i.cluster as usize).or_insert(0.) +=
                p.x_advance as f32 * scale + spacing;
        }
        let mut x = 0.;
        for (i, t) in rest.grapheme_indices(true) {
            x += advances.get(&i).copied().unwrap_or_default();
            if x > width && i > 0 {
                end = if space > 0 { space } else { i };
                break;
            }
            if t.trim().is_empty() {
                space = i + t.len()
            }
        }
        result.push((offset, offset + end, g));
        g += rest[..end].graphemes(true).count();
        offset += end;
    }
    result
}
use std::collections::BTreeMap;
// Two separable box passes. Preparation is linear in mask area, independent of radius.
fn soften(a: &[u8], w: usize, h: usize, r: usize) -> Vec<u8> {
    let mut src = a.to_vec();
    let mut dst = vec![0; a.len()];
    for _ in 0..2 {
        for (n, lines, stride, step) in [(w, h, 1, w), (h, w, w, 1)] {
            for j in 0..lines {
                let at = |i: usize| j * step + i * stride;
                let mut sum = 0u32;
                for i in 0..n + r {
                    if i < n {
                        sum += src[at(i)] as u32
                    }
                    if i > 2 * r {
                        sum -= src[at(i - 2 * r - 1)] as u32
                    }
                    if i >= r {
                        dst[at(i - r)] = (sum / (2 * r + 1) as u32) as u8
                    }
                }
            }
            std::mem::swap(&mut src, &mut dst);
        }
    }
    src
}
fn raster(c: &Context, s: &str, d: &Design, px: f32, width: f32) -> Vec<Run> {
    let font = FontRef::try_from_slice(FONTS[d.weight]).unwrap();
    let face = Face::from_slice(FONTS[d.weight], 0).unwrap();
    let p = c.pixels_per_point();
    let scale = px / face.units_per_em() as f32;
    let pad = (d.halo * 1.6 + 5.).ceil();
    wrap(&face, s, scale, d.spacing, width)
        .into_iter()
        .map(|(a, b, first)| {
            let text = &s[a..b];
            let buf = shape(&face, text);
            let info = buf.glyph_infos();
            let rtl = info
                .first()
                .zip(info.last())
                .is_some_and(|(a, b)| a.cluster > b.cluster);
            let advance = |i: &rustybuzz::GlyphPosition| {
                i.x_advance as f32 * scale + if i.x_advance == 0 { 0. } else { d.spacing }
            };
            let length = buf.glyph_positions().iter().map(advance).sum::<f32>();
            let w = ((length + 2. * pad) * p).ceil() as usize;
            let h = ((px * 1.4 + 2. * pad) * p).ceil() as usize;
            let mut mask = vec![0u8; w * h];
            let mut x = 0.;
            let mut coords = BTreeMap::new();
            for (i, pos) in info.iter().zip(buf.glyph_positions()) {
                let dx = advance(pos);
                coords
                    .entry(i.cluster as usize)
                    .or_insert(if rtl { length - x } else { x });
                let glyph = GlyphId(i.glyph_id as u16).with_scale_and_position(
                    scale * p * font.height_unscaled(),
                    ab_glyph::point(
                        (pad + x + pos.x_offset as f32 * scale) * p,
                        ((pad + px * 1.04 - pos.y_offset as f32 * scale) * p).round(),
                    ),
                );
                if let Some(out) = font.outline_glyph(glyph) {
                    let min = out.px_bounds().min;
                    out.draw(|i, j, t| {
                        let a = (min.x + i as f32) as usize;
                        let b = (min.y + j as f32) as usize;
                        if a < w && b < h {
                            let v = &mut mask[b * w + a];
                            *v = (*v).max((t * 255.) as u8);
                        }
                    });
                }
                x += dx;
            }
            coords.insert(text.len(), if rtl { 0. } else { length });
            let mut points = vec![];
            let mut next = 0.;
            for (i, _) in text.grapheme_indices(true) {
                if let Some(&v) = coords.get(&i) {
                    let (&end, &target) = coords.range(i + 1..).next().unwrap();
                    let n = text[i..end].graphemes(true).count();
                    next = (target - v) / n.max(1) as f32;
                    points.push(v);
                } else {
                    points.push(points.last().copied().unwrap_or_default() + next);
                }
            }
            points.push(coords[&text.len()]);
            let texture = |a: &[u8]| {
                c.load_texture(
                    "lyric",
                    ColorImage::new([w, h], a.iter().map(|&x| glass(x)).collect()),
                    TextureOptions::LINEAR,
                )
            };
            let sharp = texture(&mask);
            let soft = |radius: f32| {
                if radius < 0.1 {
                    sharp.clone()
                } else {
                    texture(&soften(&mask, w, h, (radius * p).round().max(1.) as usize))
                }
            };
            Run {
                blur: soft(if d.defocus { d.softness } else { 0. }),
                halo: soft(if d.glow { d.halo * 0.68 } else { 0. }),
                mask: sharp,
                points,
                size: vec2(w as f32, h as f32) / p,
                pad,
                first,
                rtl,
            }
        })
        .collect()
}
fn strip(u: &Ui, r: Rect, tex: &TextureHandle, stops: &[(f32, Color32)]) {
    let mut m = Mesh::with_texture(tex.id());
    for &(x, color) in stops {
        let x = x.clamp(0., r.width());
        let n = m.vertices.len() as u32;
        for y in [0., 1.] {
            m.vertices.push(epaint::Vertex {
                pos: pos2(r.left() + x, r.top() + y * r.height()),
                uv: pos2(x / r.width(), y),
                color,
            });
        }
        if n > 0 {
            m.indices.extend([n - 2, n - 1, n, n, n - 1, n + 1]);
        }
    }
    u.painter().add(m);
}
impl Run {
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        u: &Ui,
        r: Rect,
        d: &Design,
        alpha: f32,
        preview: f32,
        focus: f32,
        cursor: f32,
        main: Color32,
    ) {
        let offset = match d.align {
            0 => 0.,
            2 => 1.,
            _ => 0.5,
        };
        let x = r.left() - self.pad + (r.width() - self.size.x + 2. * self.pad) * offset;
        let b = Rect::from_min_size(pos2(x, r.center().y - self.size.y * 0.5), self.size);
        if focus < 1. {
            u.painter().image(
                self.blur.id(),
                b,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                color(d.lyric_colors[2]).gamma_multiply(alpha * (1. - focus) * (1. - preview)),
            );
            if preview > 0. {
                u.painter().image(
                    self.mask.id(),
                    b,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    color(d.lyric_colors[1])
                        .gamma_multiply(alpha.max(0.78) * preview * (1. - focus)),
                );
            }
        }
        if focus == 0. {
            return;
        }
        let t = (cursor - self.first as f32).clamp(0., (self.points.len() - 1) as f32);
        let i = t as usize;
        let e = d.edge * 0.5;
        let edge = self.pad
            + lerp(
                self.points[i]..=self.points[(i + 1).min(self.points.len() - 1)],
                t.fract(),
            );
        let edge = if t == 0. {
            if self.rtl { b.width() + e } else { -e }
        } else if i + 1 == self.points.len() {
            if self.rtl { -e } else { b.width() + e }
        } else {
            edge
        };
        let bright = main.gamma_multiply(focus);
        let dim = color(d.lyric_colors[1]).gamma_multiply(0.39 * focus);
        let (a, z) = if self.rtl {
            (dim, bright)
        } else {
            (bright, dim)
        };
        strip(
            u,
            b,
            &self.mask,
            &[(0., a), (edge - e, a), (edge + e, z), (b.width(), z)],
        );
        if d.glow && t > 0. && i + 1 < self.points.len() {
            let g = d.halo * 3.5;
            strip(
                u,
                b,
                &self.halo,
                &[
                    (edge - g, CLEAR),
                    (edge, bright.gamma_multiply(d.power)),
                    (edge + g, CLEAR),
                ],
            );
        }
    }
}
impl App {
    pub(super) fn lyric_time(&mut self) -> f32 {
        let id = self.s.play.id();
        let key = (id, self.s.settings.design.estimate);
        if self.sing.source != Some(key) {
            let raw = match self
                .providers
                .text
                .as_ref()
                .filter(|_| self.providers.id == id)
                .or_else(|| self.s.lyrics.get(&id))
                .map(|s| parse(s))
                .filter(|rows| rows.iter().any(|r| !r.text.trim().is_empty()))
            {
                Some(rows) => rows,
                None if self.real => Vec::new(),
                None => parse(&LINES.repeat(2).join("\n")),
            };
            self.sing.views = Default::default();
            self.manual = false;
            self.lyric = usize::MAX;
            let has_timing = super::providers::has_timing(&raw);
            self.sing.engine = LyricsEngine::build(
                raw,
                self.cat.tracks[id].length as f32,
                key.1,
                self.s.marks.get(&id),
            );
            if self.real && !has_timing && self.s.marks.get(&id).is_none_or(|m| m.len() < 2) {
                self.sing.engine.timed = false;
            }
            self.sing.source = Some(key);
        }
        self.s.play.pos - self.s.offsets.get(&id).copied().unwrap_or_default() as f32 * 0.1
    }
    pub(super) fn lyrics(&mut self, u: &mut Ui, r: Rect, big: bool) {
        let id = self.s.play.id();
        let x = r.center().x;
        let r = self.provider_row(u, r);
        let _ = self.lyric_time();
        if self.sing.engine.lines.is_empty() {
            // Real mode: never substitute demo lyrics; show an honest empty state.
            let loading = self.real
                && !self.s.lyrics.contains_key(&id)
                && self.cat.tracks.get(id).is_some_and(|t| t.source.is_some());
            if loading {
                orbit_loader(u, pos2(x, r.center().y - 34.), 20.);
                mid(u, x, r.center().y + 8., "Загружаем текст песни…", 17., true, WHITE);
            } else {
                mid(
                    u,
                    x,
                    r.center().y - 10.,
                    "Для этого трека пока нет текста",
                    17.,
                    true,
                    WHITE,
                );
                mid(
                    u,
                    x,
                    r.center().y + 22.,
                    "Выберите другой источник текста",
                    13.,
                    false,
                    MUTED,
                );
            }
            return;
        }
        let y = r.bottom() - 19.;
        if self.sing.engine.timed {
            let e = self.s.offsets.entry(id).or_default();
            if btn(u, x - 67., y, "minus", "Текст раньше на 0,1 с", MUTED, 16.) {
                *e = (*e - 1).max(-990)
            }
            if btn(u, x + 67., y, "plus", "Текст позже на 0,1 с", MUTED, 16.) {
                *e = (*e + 1).min(990)
            }
            if chip(
                u,
                rect(x - 43., y - 15., 86., 30.),
                "",
                &format!("{:+.1} с", *e as f32 / 10.),
                glass(20),
                WHITE,
            ) {
                *e = 0;
            }
            if btn(
                u,
                r.right() - 17.,
                y,
                "settings",
                "Оформление текста",
                MUTED,
                17.,
            ) {
                self.full = false;
                self.setting = 8;
                self.go(Page::Settings);
                self.panel = 0;
            }
            if btn(
                u,
                r.left() + 17.,
                y,
                "undo-2",
                "Сбросить ручные отметки",
                MUTED,
                16.,
            ) {
                self.s.marks.remove(&id);
                self.sing.source = None;
            }
        }
        let t = self.lyric_time();
        let d = &self.s.settings.design;
        let timed = self.sing.engine.timed && d.sync != 4;
        // Interpolate between MediaPlayer samples. Resync immediately on seek or pause.
        let running = timed && self.motion() && self.s.play.playing && !self.s.play.loading;
        let clock = &mut self.sing.views[big as usize].clock;
        let t = visual_time(clock, self.now, t, running);
        let a = if timed { self.sing.engine.at(t) } else { 0 };
        let b = r.with_max_y(y - 22.).with_min_y(r.top() + 4.);
        let delta = u.input(|i| i.smooth_scroll_delta.y);
        let drag = u.interact(b, u.id().with("text-drag"), Sense::drag());
        if drag.dragged() || u.rect_contains_pointer(b) && delta != 0. {
            self.manual = true;
            self.sing.manual_at = self.now;
            self.sing.views[big as usize].y -= delta + drag.drag_delta().y;
        }
        if self.manual
            && timed
            && d.follow
            && (d.resume && self.now - self.sing.manual_at > d.delay as f64
                || chip(
                    u,
                    rect(x - 107., b.bottom() - 42., 214., 38.),
                    "audio-lines",
                    "К текущей строке",
                    CARD,
                    WHITE,
                ))
        {
            self.manual = false;
            self.lyric = usize::MAX;
        }
        let size = if big {
            d.size.min(b.width() / 10.)
        } else {
            (d.size * 0.59).clamp(16., 28.)
        };
        let width = (b.width() - 10.) * d.measure;
        let p = u.ctx().pixels_per_point();
        let key = [
            (width * p) as i32,
            (size * p * 10.) as i32,
            d.weight as i32,
            (d.spacing * 100.) as i32,
            if d.glow { d.halo as i32 } else { 0 },
            if d.defocus {
                (d.softness * 10.) as i32
            } else {
                0
            },
            (p * 100.) as i32,
        ];
        let motion = self.motion();
        let self_duration = self.duration(d.ease / 1000.);
        let sing = &mut self.sing.views[big as usize];
        if key != sing.style {
            sing.cache.clear();
            sing.offsets.clear();
            sing.style = key;
            self.lyric = usize::MAX;
        }
        let karaoke = big && self.stage == 2 && timed;
        let step = if karaoke {
            (size * d.leading).min((b.height() / 5.).max(size * 1.3))
        } else {
            size * d.leading
        };
        let count = self.sing.engine.lines.len();
        if sing.offsets.is_empty() || sing.leading != step {
            sing.leading = step;
            sing.offsets.clear();
            sing.offsets.push(0.);
            let face = Face::from_slice(FONTS[d.weight], 0).unwrap();
            for (i, line) in self.sing.engine.lines.iter().enumerate() {
                let rows = wrap(
                    &face,
                    &line.text,
                    size / face.units_per_em() as f32,
                    d.spacing,
                    width,
                )
                .len();
                sing.offsets
                    .push(sing.offsets[i] + step + rows.saturating_sub(1) as f32 * size * 1.25);
            }
        }
        let offsets = &sing.offsets;
        // Crossfade neighbouring phrases on the same clock as the fill mask.
        let span = self_duration.min(1.2);
        let center_at = |j: usize| (offsets[j] + offsets[j + 1]) * 0.5;
        let mut lo = a;
        let mut hi = a;
        let mut blend = 0.;
        let show_pauses = timed && d.pauses && d.follow && !self.manual;
        if timed && motion {
            let window = |i: usize| {
                let start = self.sing.engine.lines[i].start;
                let previous = &self.sing.engine.lines[i - 1];
                if show_pauses && start - previous.end >= 4. {
                    return 1. - (start - t) / PAUSE_EXIT;
                }
                let prev = previous.start;
                let next = self
                    .sing
                    .engine
                    .lines
                    .get(i + 1)
                    .map_or(start + span, |l| l.start);
                let len = span
                    .min((start - prev) * 0.82)
                    .min((next - start) * 0.82)
                    .max(0.001);
                (t - start) / len + 0.36
            };
            if a > 0 && window(a) < 1. {
                lo = a - 1;
                blend = ease(window(a));
            } else if a + 1 < count && window(a + 1) > 0. {
                hi = a + 1;
                blend = ease(window(a + 1));
            }
        }
        self.lyric = a;
        if timed && d.follow && !self.manual {
            sing.y = lerp(center_at(lo)..=center_at(hi), blend);
        } else {
            sing.y = if !timed {
                sing.y
                    .clamp(0., (offsets[count] - b.height() + step * 0.5).max(0.))
            } else {
                sing.y.clamp(step * 0.5, offsets[count] - step * 0.5)
            };
        }
        let center = if !timed {
            b.top() + 6.
        } else {
            b.top()
                + b.height()
                    * if karaoke {
                        d.position.min(0.44)
                    } else {
                        d.position
                    }
        };
        let mut v = child(
            u,
            if self.manual && timed && d.follow {
                b.with_max_y(b.bottom() - 46.)
            } else {
                b
            },
            "sung",
        );
        let main = if d.tint {
            tint(self.palette[0], 1.).lerp_to_gamma(WHITE, 0.65)
        } else {
            color(d.lyric_colors[0])
        };
        // Make space for a temporary row without changing line or manual timing indices.
        let lines = &self.sing.engine.lines;
        let intro = t < lines[0].start;
        let gap_start = if intro { 0. } else { lines[a].end };
        let gap_end = if intro {
            lines[0].start
        } else {
            lines.get(a + 1).map_or(self.s.play.duration, |l| l.start)
        };
        let dots = if show_pauses {
            pause_amount(t, gap_start, gap_end, motion, intro)
        } else {
            0.
        };
        // The dots occupy one virtual row. Ease it in and collapse it exactly
        // as the next line reaches the centre, including wrapped lines.
        // Measure the slot against the nearest visual line, not the midpoint
        // of a wrapped verse. Both sides keep the usual baseline spacing.
        let wrap_half = ((offsets[a + 1] - offsets[a] - step) * 0.5).max(0.);
        let slot = if show_pauses && !intro && gap_end - gap_start >= 4. && t >= gap_start {
            let enter = if motion {
                ease((t - gap_start) / PAUSE_ENTER)
            } else {
                1.
            };
            enter * (1. - blend)
        } else {
            0.
        };
        if dots > 0. {
            for j in -1..=1 {
                let pulse = if motion {
                    0.5 + 0.5 * ((t - gap_start) * 4.6 - j as f32 * 1.1).sin()
                } else {
                    0.5
                };
                let radius = size * (0.092 + 0.058 * pulse) * dots;
                v.painter().circle_filled(
                    pos2(
                        x + j as f32 * size * 0.49,
                        center
                            + (1. - dots)
                                * step
                                * if !intro && t - gap_start < PAUSE_ENTER {
                                    0.55
                                } else {
                                    -0.70
                                },
                    ),
                    radius,
                    main.gamma_multiply(dots * (0.66 + 0.34 * pulse)),
                );
            }
            if motion && self.s.play.playing {
                u.ctx().request_repaint();
            }
        }
        let mut mark = None;
        let start = offsets
            .partition_point(|&y| y < b.top() + sing.y - center)
            .saturating_sub(1);
        let end = offsets
            .partition_point(|&y| y < b.bottom() - center + sing.y)
            .min(count);
        sing.cache.retain(|i, _| *i + 5 >= start && *i < end + 5);
        for (i, l) in self
            .sing
            .engine
            .lines
            .iter()
            .enumerate()
            .take(end)
            .skip(start)
        {
            let row = rect(
                x - width / 2.,
                center + offsets[i] - sing.y
                    + if intro {
                        (step + wrap_half) * dots
                    } else if i <= a {
                        -(step + wrap_half) * slot
                    } else {
                        -wrap_half * slot
                    },
                width,
                offsets[i + 1] - offsets[i],
            );
            if !v.is_rect_visible(row) {
                continue;
            }
            let resp = hit(&mut v, row).vk_tip("ПКМ · отметить начало строки здесь");
            if resp.secondary_clicked() {
                mark = Some(i)
            }
            if timed && d.seek && resp.clicked() {
                let target = (l.start + self.s.offsets[&id] as f32 * 0.1).max(0.);
                if self.real {
                    self.backend.seek(&mut self.s.play, target);
                } else {
                    self.engine.seek(&mut self.s.play, target);
                }
                self.manual = false;
                self.lyric = usize::MAX;
            }
            let dist = (i as f32 - lerp(lo as f32..=hi as f32, blend)).abs();
            let focus = (1. - dots)
                * if !timed || i == lo && i == hi {
                    1.
                } else if i == lo {
                    1. - blend
                } else if i == hi {
                    blend
                } else {
                    0.
                };
            // Keep the next two phrases legible and crossfade with the scrolling clock.
            let ahead = |j: usize| match i.checked_sub(j) {
                Some(1) => 1.,
                Some(2) => 0.78,
                Some(3) => 0.34,
                _ => 0.,
            };
            let preview = if karaoke {
                lerp(ahead(lo)..=ahead(hi), blend)
            } else {
                0.
            };
            let runs = sing
                .cache
                .entry(i)
                .or_insert_with(|| raster(v.ctx(), &l.text, d, size, width));
            let cur = if timed {
                l.cursor(t, d.sync, d.smooth)
            } else {
                1e6
            };
            for (j, run) in runs.iter().enumerate() {
                let rr = row.translate(vec2(
                    0.,
                    (j as f32 - (runs.len() - 1) as f32 * 0.5) * size * 1.25,
                ));
                let h = rr.center().y;
                let edge = if d.fade && timed {
                    ((b.bottom() - h).min(h - b.top()) / (size * 2.)).clamp(0., 1.)
                } else {
                    1.
                };
                let dim = if resp.hovered() {
                    0.85
                } else {
                    (1. - d.shade) / (1. + 0.16 * (dist - 1.).max(0.))
                };
                v.set_opacity(edge * u.opacity());
                run.draw(&v, rr, d, dim, preview, focus, cur, main);
            }
        }
        if let Some(i) = mark {
            let start = if i > 0 {
                self.sing.engine.lines[i - 1].start
            } else {
                0.
            };
            let end = self
                .sing
                .engine
                .lines
                .get(i + 1)
                .map_or(self.cat.tracks[id].length as f32, |l| l.start);
            if !self.sing.engine.lines[i].editable {
                self.notify("В исходном тексте уже задано время строки")
            } else if t >= start && t < end {
                self.s.marks.entry(id).or_default().insert(i, t);
                self.sing.source = None;
                self.notify("Начало строки сохранено")
            } else {
                self.notify("Отметка должна быть между соседними строками")
            }
        }
        if timed && self.s.play.playing && u.input(|i| i.focused) {
            u.ctx().request_repaint();
        }
    }
    pub(super) fn karaoke_preview(&mut self, u: &Ui, r: Rect) {
        let d = &self.s.settings.design;
        let px = d.size.min(r.width() / 12.);
        let k = Id::new((
            "sample",
            d.weight,
            (px * 10.) as i32,
            (d.spacing * 100.) as i32,
            (u.ctx().pixels_per_point() * 100.) as i32,
            d.defocus,
            (d.softness * 10.) as i32,
            d.glow,
            d.halo as i32,
        ));
        let runs = if let Some(v) = u.data(|m| m.get_temp::<Arc<[Vec<Run>; 3]>>(k)) {
            v
        } else {
            let v = Arc::new(
                [
                    "Свет далёких городов",
                    "Город погасил огни",
                    "В окнах плещется вода",
                ]
                .map(|s| raster(u.ctx(), s, d, px, 1e5)),
            );
            u.data_mut(|m| {
                let key = Id::new("karaoke-preview-cache");
                if let Some(prev) = m.get_temp::<Id>(key) {
                    m.remove::<Arc<[Vec<Run>; 3]>>(prev);
                }
                m.insert_temp(key, k);
                m.insert_temp(k, v.clone())
            });
            v
        };
        let f = if self.motion() {
            (self.now % 6.) as f32 / 6.
        } else {
            0.55
        };
        for (i, run) in runs.iter().enumerate() {
            run[0].draw(
                u,
                rect(
                    r.center().x - r.width() * d.measure * 0.5,
                    r.top() + r.height() * d.position + px * d.leading * (i as f32 - 1.) - px * 0.5,
                    r.width() * d.measure,
                    px,
                ),
                d,
                1. - d.shade,
                if i == 2 { 1. } else { 0. },
                if i == 1 { 1. } else { 0. },
                if d.sync >= 3 {
                    100.
                } else if d.smooth {
                    f * 17.
                } else {
                    (f * 17.).floor()
                },
                color(d.lyric_colors[0]),
            );
        }
        if self.motion() {
            u.ctx().request_repaint_after(Duration::from_millis(12));
        }
    }
}
pub(super) const LINES: [&str; 18] = [
    "Город погасил огни",
    "В окнах плещется вода",
    "Мы с тобой опять одни",
    "И до утра не спим",
    "Тёплый шорох проводов",
    "Фотография в руке",
    "Свет далёких городов",
    "Тает в молоке",
    "Выше крыш плывёт луна",
    "Нам с тобой не до сна",
    "Нарисуй на стекле",
    "Наш домашний космос",
    "На ладонях звёздный свет",
    "Отражается в глазах",
    "Пусть кружится вся Земля",
    "Это наш с тобой маршрут",
    "Через млечные моря",
    "Туда, где нас ждут",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_wrapped_unicode() {
        let f = Face::from_slice(FONTS[1], 0).unwrap();
        let s = "На реке́ светло, а на небе светлые облака • coffee café";
        let rows = wrap(&f, s, 38. / f.units_per_em() as f32, 0.2, 170.);
        assert!(rows.len() > 3);
        let mut index = 0;
        for (a, b, g) in rows {
            assert_eq!(g, index);
            assert!(!s[a..b].starts_with('\u{0301}'));
            index += s[a..b].graphemes(true).count();
        }
        assert_eq!(index, s.graphemes(true).count());
    }
}

const PAUSE_ENTER: f32 = 0.54;
const PAUSE_EXIT: f32 = 0.56;
fn pause_amount(t: f32, start: f32, end: f32, motion: bool, intro: bool) -> f32 {
    if end - start < 4. || (!intro && t < start) || t >= end {
        return 0.;
    }
    if !motion {
        return 1.;
    }
    let enter = if intro {
        1.
    } else {
        ease((t - start) / PAUSE_ENTER)
    };
    enter * ease((end - t) / PAUSE_EXIT)
}

fn visual_time(clock: &mut Option<(f64, f32, f32)>, now: f64, sample: f32, running: bool) -> f32 {
    let value = match *clock {
        Some((last, prev, display))
            if running && now - last < 0.25 && (sample - prev).abs() < 0.35 =>
        {
            let dt = (now - last).max(0.) as f32;
            let predicted = display + dt;
            let corrected = predicted + (sample - predicted) * (dt * 6.).min(1.);
            corrected.min(sample + 0.07).max(display)
        }
        _ => sample,
    };
    *clock = Some((now, sample, value));
    value
}
#[test]
fn short_pauses_are_silent() {
    assert_eq!(pause_amount(0., 0., 4., true, true), 1.);
    assert_eq!(pause_amount(-0.2, 0., 5., true, true), 1.);
    assert_eq!(pause_amount(2., 0., 3.9, true, true), 0.);
    assert_eq!(pause_amount(2., 1., 4.9, true, false), 0.);
    assert_eq!(pause_amount(3., 1., 7., true, false), 1.);
    assert!(pause_amount(1.05, 1., 7., true, false) < 0.6);
    assert_eq!(pause_amount(7., 1., 7., true, false), 0.);
}
#[test]
fn clock_interpolates_and_resets_on_seek() {
    let mut c = None;
    assert_eq!(visual_time(&mut c, 0., 2., true), 2.);
    assert!(visual_time(&mut c, 0.016, 2., true) > 2.);
    assert_eq!(visual_time(&mut c, 0.032, 22., true), 22.);
    assert_eq!(visual_time(&mut c, 0.048, 22., false), 22.);
}
