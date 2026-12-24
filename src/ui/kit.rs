use super::locale::tr;
use eframe::egui::*;
pub const WHITE: Color32 = Color32::from_rgb(255, 255, 255);
pub const MUTED: Color32 = Color32::from_rgb(179, 181, 186);
pub const DIM: Color32 = Color32::from_rgb(133, 136, 143);
pub const BASE: Color32 = Color32::from_rgb(12, 13, 15);

pub const PANEL: Color32 = Color32::from_rgb(16, 17, 19);
pub const CARD: Color32 = Color32::from_rgb(26, 27, 29);
pub const CLEAR: Color32 = Color32::TRANSPARENT;
pub const RED: Color32 = Color32::from_rgb(255, 104, 121);
pub const ACCENTS: [Color32; 5] = [
    Color32::from_rgb(85, 172, 255),
    Color32::from_rgb(174, 142, 255),
    Color32::from_rgb(255, 121, 176),
    Color32::from_rgb(67, 211, 167),
    Color32::from_rgb(255, 171, 93),
];
pub fn accent(u: &Ui) -> Color32 {
    u.visuals().hyperlink_color
}
pub fn glass(a: u8) -> Color32 {
    Color32::from_white_alpha(a)
}
pub fn black(a: u8) -> Color32 {
    Color32::from_black_alpha(a)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn center(x: f32, y: f32, s: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), Vec2::splat(s))
}
pub fn fill(u: &Ui, r: Rect, rad: f32, c: Color32) {
    let c = if (r.height() <= 1.1 || r.width() <= 1.1) && c.a() <= 50 && c.r() == c.a() {
        u.visuals().widgets.noninteractive.bg_stroke.color
    } else if c == CARD {
        u.visuals().extreme_bg_color
    } else {
        c
    };
    u.painter().rect_filled(r, rad, c);
}
pub fn line(u: &Ui, r: Rect, rad: f32, c: Color32) {
    u.painter()
        .rect_stroke(r, rad, Stroke::new(1.0_f32, c), StrokeKind::Inside);
}
pub fn child(u: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Ui {
    let mut v = u.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    v.set_clip_rect(r.intersect(u.clip_rect()));
    v.spacing_mut().item_spacing = Vec2::ZERO;
    v
}
pub fn block(u: &mut Ui, h: f32) -> Rect {
    u.allocate_space(vec2(u.available_width(), h)).1
}
pub fn font(s: f32, b: bool) -> FontId {
    FontId::new(
        s,
        FontFamily::Name(
            if b {
                if s >= 22. { "bold" } else { "medium" }
            } else {
                "regular"
            }
            .into(),
        ),
    )
}
fn ink(u: &Ui, c: Color32) -> Color32 {
    if c == WHITE {
        u.visuals().widgets.active.fg_stroke.color
    } else if c == MUTED {
        u.visuals().widgets.inactive.fg_stroke.color
    } else {
        c
    }
}
fn body(u: &Ui, s: f32) -> f32 {
    if (12.0..=17.).contains(&s) {
        s + u
            .style()
            .override_font_id
            .as_ref()
            .map_or(0., |f| f.size - 14.)
    } else {
        s
    }
}
pub fn label(u: &Ui, x: f32, y: f32, t: impl AsRef<str>, s: f32, b: bool, c: Color32) {
    let c = ink(u, c);
    let s = body(u, s);
    u.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        tr(u, t.as_ref()),
        font(s, b),
        c,
    );
}
pub fn mid(u: &Ui, x: f32, y: f32, t: impl AsRef<str>, s: f32, b: bool, c: Color32) {
    let c = ink(u, c);
    let s = body(u, s);
    u.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        tr(u, t.as_ref()),
        font(s, b),
        c,
    );
}
pub fn fit(u: &Ui, r: Rect, t: &str, s: f32, b: bool, c: Color32) {
    let c = ink(u, c);
    let s = body(u, s);
    if !u.is_rect_visible(r) || r.width() < 4. {
        return;
    }
    let mut job = text::LayoutJob::simple_singleline(t.into(), font(s, b), c);
    job.wrap = text::TextWrapping::truncate_at_width(r.width());
    let g = u.painter().layout_job(job);
    if g.elided && u.rect_contains_pointer(r) {
        queue_tip(u.ctx(), Id::new(("title", t)), t.into());
    }
    u.painter()
        .galley(pos2(r.left(), r.center().y - g.size().y / 2.), g, c);
}
pub fn icon(u: &Ui, x: f32, y: f32, s: f32, n: &str, c: Color32) {
    if n.is_empty() {
        return;
    }
    if let Some(h) = u
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(Id::new(("svg", n))))
    {
        u.painter()
            .image(h.id(), center(x, y, s), rect(0., 0., 1., 1.), c);
    }
}
pub fn hit(u: &mut Ui, r: Rect) -> Response {
    let id = u.next_auto_id();
    u.skip_ahead_auto_ids(1);
    let a = u
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if a.has_focus() {
        line(u, r, 9., accent(u))
    }
    a
}
pub fn hover(u: &Ui, a: &Response) -> f32 {
    ease(
        u.ctx()
            .animate_bool_with_time(a.id.with("hover"), a.hovered(), u.style().animation_time),
    )
}
pub fn btn(u: &mut Ui, x: f32, y: f32, n: &str, tip: &str, c: Color32, s: f32) -> bool {
    let r = center(x, y, (s + 14.).max(28.));
    let a = hit(u, r);
    let v = hover(u, &a);
    fill(u, r, 5., glass((v * 22.) as u8));
    icon(
        u,
        x,
        y,
        s - if a.is_pointer_button_down_on() {
            2.
        } else {
            0.
        },
        n,
        if c == MUTED || c == DIM {
            c.lerp_to_gamma(WHITE, v)
        } else {
            c
        },
    );
    a.vk_tip(tr(u, tip)).clicked()
}
pub fn chip(u: &mut Ui, r: Rect, n: &str, t: &str, bg: Color32, c: Color32) -> bool {
    let a = hit(u, r);
    let v = hover(u, &a);
    fill(u, r, 5., bg);
    fill(
        u,
        r,
        5.,
        glass(if a.is_pointer_button_down_on() {
            40
        } else {
            (v * 25.) as u8
        }),
    );
    if !n.is_empty() {
        icon(u, r.left() + 21., r.center().y, 18., n, c)
    }
    mid(
        u,
        r.center().x + if n.is_empty() { 0. } else { 12. },
        r.center().y,
        t,
        14.,
        true,
        c,
    );
    a.clicked()
}
pub fn glyph(u: &Ui, p: Pos2, s: f32, paused: bool, c: Color32) {
    if paused {
        for sign in [-1., 1.] {
            fill(
                u,
                Rect::from_center_size(p + vec2(sign * s * 0.215, 0.), vec2(s * 0.245, s * 0.88)),
                s * 0.08,
                c,
            )
        }
    } else {
        let pts = [
            (-0.29, -0.43),
            (0.43, -0.025),
            (0.43, 0.025),
            (-0.29, 0.43),
            (-0.34, 0.397),
            (-0.34, -0.397),
        ]
        .map(|(x, y)| p + s * vec2(x, y));
        u.painter()
            .add(Shape::convex_polygon(pts.to_vec(), c, Stroke::NONE));
    }
}
pub fn play(u: &mut Ui, x: f32, y: f32, size: f32, on: bool) -> bool {
    let a = hit(u, center(x, y, size));
    let v = hover(u, &a);
    let rad = size
        * (0.5 + 0.026 * v
            - if a.is_pointer_button_down_on() {
                0.046
            } else {
                0.
            });
    u.painter().circle_filled(pos2(x, y), rad, Color32::WHITE);
    let t = u
        .ctx()
        .animate_bool_with_time(a.id.with("pause"), on, u.style().animation_time);
    glyph(
        u,
        pos2(x, y),
        rad * (1. - 0.38 * (1. - (t * 2. - 1.).abs())),
        t >= 0.5,
        BASE,
    );
    a.vk_tip(if on { "Пауза" } else { "Слушать" }).clicked()
}
pub fn field(
    u: &mut Ui,
    r: Rect,
    id: &str,
    value: &mut String,
    hint: &str,
    search: bool,
) -> Response {
    let rad = if id == "global" { 22. } else { 5. };
    fill(u, r, rad, CARD);
    if u.rect_contains_pointer(r) {
        fill(u, r, rad, glass(12))
    }
    if search {
        icon(u, r.left() + 20., r.center().y, 19., "search", MUTED);
    }
    let x = r.left() + if search { 38. } else { 12. };
    let right = if id == "global" && value.is_empty() {
        52.
    } else {
        34.
    };
    let rr = rect(x, r.top(), r.right() - x - right, r.height());
    let mut edit = child(u, rr, id);
    let hint = tr(u, hint);
    let a = edit.put(
        rr,
        TextEdit::singleline(value)
            .id(Id::new(id))
            .hint_text(
                RichText::new(if search && id == "global" && rr.width() < 205. {
                    tr(u, "Поиск музыки")
                } else {
                    hint
                })
                .color(MUTED),
            )
            .font(font(14., false))
            .text_color(WHITE)
            .frame(false)
            .vertical_align(Align::Center)
            .margin(Vec2::ZERO)
            .desired_width(rr.width()),
    );
    if search
        && u.interact(
            rect(r.left(), r.top(), 37., r.height()),
            Id::new(("glass", id)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::Text)
        .clicked()
    {
        a.request_focus();
    }
    if a.has_focus() {
        line(u, r, rad, WHITE)
    }
    if !value.is_empty() {
        if btn(
            u,
            r.right() - 17.,
            r.center().y,
            "x",
            "Очистить",
            MUTED,
            15.,
        ) {
            value.clear();
            a.request_focus();
        }
    } else if id == "global" {
        fill(
            u,
            rect(r.right() - 45., r.top() + 9., 1., 22.),
            0.,
            glass(42),
        );
    }
    a
}
pub fn slider(u: &mut Ui, r: Rect, value: &mut f32, max: f32, timeline: bool) -> bool {
    let id = u.next_auto_id();
    u.skip_ahead_auto_ids(1);
    let a = u
        .interact(r, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let at = |x: f32| ((x - r.left()) / r.width()).clamp(0., 1.) * max;
    let old = *value;
    if (a.dragged() || a.clicked())
        && let Some(p) = a.interact_pointer_pos()
    {
        *value = at(p.x);
    }
    let t = u.ctx().animate_bool_with_time(
        id.with(1),
        a.hovered() || a.dragged(),
        u.style().animation_time,
    );
    let (thick, knob, col) = if timeline {
        u.data(|m| m.get_temp(Id::new("timeline")))
            .unwrap_or((3., false, WHITE))
    } else {
        (3., false, WHITE)
    };
    let h = thick + t;
    let y = r.center().y;
    let x = r.width() * (*value / max).clamp(0., 1.);
    fill(u, rect(r.left(), y - h / 2., r.width(), h), 4., glass(52));
    fill(
        u,
        rect(r.left(), y - h / 2., x, h),
        4.,
        if timeline && t < 0.1 { col } else { accent(u) },
    );
    u.painter()
        .circle_filled(pos2(r.left() + x, y), if knob { 6. } else { t * 6. }, WHITE);
    if let Some(p) = a.hover_pos() {
        let v = at(p.x);
        a.vk_tip(if timeline {
            crate::model::time(v)
        } else {
            format!("{:.0}%", v / max * 100.)
        });
    }
    old != *value
}
pub fn title(u: &mut Ui, t: &str) {
    let r = block(u, 54.);
    label(u, r.left(), r.top() + 21., t, 30., true, WHITE);
}
pub fn heading(u: &mut Ui, t: &str) {
    let r = block(u, 54.);
    label(u, r.left(), r.center().y, t, 23., true, WHITE);
}
pub fn empty(u: &mut Ui, t: &str) {
    let r = block(u, 150.);
    let c = pos2(r.center().x, r.center().y - 24.);
    let p = u.painter();
    p.circle_stroke(c, 34., Stroke::new(1.0, glass(22)));
    p.circle_stroke(c, 50., Stroke::new(1.0, glass(12)));
    let now = u.input(|i| i.time) as f32;
    for (i, (ox, oy, s)) in [
        (-44_f32, -18_f32, 1.8_f32),
        (38., -30., 1.4),
        (46., 16., 1.6),
        (-30., 26., 1.2),
    ]
    .iter()
    .enumerate()
    {
        let tw = 0.35 + 0.65 * ((now * 1.1 + i as f32 * 1.9).sin() * 0.5 + 0.5);
        p.circle_filled(c + vec2(*ox, *oy), *s, WHITE.gamma_multiply(tw * 0.6));
    }
    icon(u, c.x, c.y, 34., "music", DIM);
    mid(u, r.center().x, r.center().y + 22., t, 17., true, MUTED);
}

fn m3_ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let (x1, y1, x2, y2) = (0.4_f32, 0.0_f32, 0.2_f32, 1.0_f32);
    let mut t = x;
    for _ in 0..8 {
        let mt = 1. - t;
        let bx = 3. * mt * mt * t * x1 + 3. * mt * t * t * x2 + t * t * t;
        let dx = 3. * mt * mt * x1 + 6. * mt * t * (x2 - x1) + 3. * t * t * (1. - x2);
        if dx.abs() < 1e-6 {
            break;
        }
        t = (t - (bx - x) / dx).clamp(0., 1.);
    }
    let mt = 1. - t;
    3. * mt * mt * t * y1 + 3. * mt * t * t * y2 + t * t * t
}

/// Material Design 3 indeterminate circular progress indicator.
pub fn m3_loader(u: &Ui, center: Pos2, radius: f32) {
    let now = u.input(|i| i.time) as f32;
    let cycle = 1.332_f32;
    let phase = now.rem_euclid(cycle);
    let half = cycle * 0.5;
    let jump = 290.0_f32;
    let end = if phase < half {
        jump * m3_ease(phase / half)
    } else {
        jump
    };
    let start = if phase < half {
        0.0
    } else {
        jump * m3_ease((phase - half) / half)
    };
    let sweep = (end - start).abs().max(0.1);
    let step = ((now / (cycle * 5.0)) * 5.0).floor() as i32;
    let rotation = ((step * 216) % 360) as f32;
    let base = (now / cycle).fract() * 286.0;
    let stroke = (radius / 6.0).clamp(1.5, 5.0);
    let r = (radius - stroke * 0.5).max(1.0);
    let cap = (180.0 / std::f32::consts::PI) * (stroke / (2.0 * radius));
    let start_angle = (start + rotation + base - 90.0 + cap).to_radians();
    let sweep_angle = sweep.to_radians();
    let p = u.painter();
    let col = accent(u);
    p.circle_stroke(center, r, Stroke::new(stroke, col.gamma_multiply(0.16)));
    let segments = ((sweep_angle.abs() / (std::f32::consts::PI / 32.0)).ceil() as usize).clamp(2, 96);
    let pts: Vec<Pos2> = (0..=segments)
        .map(|i| {
            let a = start_angle + sweep_angle * (i as f32 / segments as f32);
            center + Vec2::angled(a) * r
        })
        .collect();
    let first = pts[0];
    let last = *pts.last().unwrap();
    p.add(Shape::line(pts, Stroke::new(stroke, col)));
    p.circle_filled(first, stroke * 0.5, col);
    p.circle_filled(last, stroke * 0.5, col);
}

pub fn loading(u: &mut Ui, text: &str, height: f32) {
    let r = block(u, height);
    let cx = r.center().x;
    m3_loader(u, pos2(cx, r.center().y - 18.), 21.);
    mid(u, cx, r.center().y + 24., text, 14., false, MUTED);
}

pub fn gradient(u: &Ui, r: Rect, a: Color32, b: Color32) {
    let mut mesh = Mesh::default();
    for (p, c) in [
        (r.left_top(), a),
        (r.right_top(), a),
        (r.right_bottom(), b),
        (r.left_bottom(), b),
    ] {
        mesh.colored_vertex(p, c)
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    u.painter().add(mesh);
}
pub fn tint(c: [f32; 3], k: f32) -> Color32 {
    let [r, g, b] = c.map(|v| (v * k * 255.) as u8);
    Color32::from_rgb(r, g, b)
}
pub fn special(u: &Ui, r: Rect, saved: bool) {
    let mut m = Mesh::default();
    let colors = if saved {
        [[15, 49, 115], [17, 93, 196], [47, 179, 241], [25, 120, 255]]
    } else {
        [
            [46, 31, 188],
            [91, 64, 244],
            [122, 214, 255],
            [43, 109, 245],
        ]
    };
    let [tl, tr, br, bl] = colors.map(|[a, b, c]| Color32::from_rgb(a, b, c));
    let radius = if r.width() > 100. { 7. } else { 4. };
    let inset = r.shrink(radius);
    m.colored_vertex(r.center(), tl.lerp_to_gamma(br, 0.5));
    for (j, (p, col)) in [
        (inset.left_top(), tl),
        (inset.right_top(), tr),
        (inset.right_bottom(), br),
        (inset.left_bottom(), bl),
    ]
    .into_iter()
    .enumerate()
    {
        for n in 0..=6 {
            let angle = (2. + j as f32 + n as f32 / 6.) * std::f32::consts::FRAC_PI_2;
            m.colored_vertex(p + Vec2::angled(angle) * radius, col);
        }
    }
    for i in 1..=28 {
        m.add_triangle(0, i, i % 28 + 1);
    }
    u.painter().add(m);
    icon(
        u,
        r.center().x,
        r.center().y,
        r.width() * 0.43,
        if saved { "vk" } else { "liked" },
        WHITE,
    )
}

/// Linear wash drawn directly over the underlying surface, in premultiplied RGBA.
pub fn side_gradient(u: &Ui, r: Rect, left: Color32, right: Color32) {
    let mut m = Mesh::default();
    for (p, c) in [
        (r.left_top(), left),
        (r.right_top(), right),
        (r.right_bottom(), right),
        (r.left_bottom(), left),
    ] {
        m.colored_vertex(p, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    u.painter().add(m);
}

#[derive(Default, Clone)]
struct Tips {
    current: Option<(Id, String)>,
    last: Option<Id>,
    since: f64,
    blocked: Option<Pos2>,
}
fn tips_id() -> Id {
    Id::new("deferred-tips")
}
pub fn begin_tips(c: &Context) {
    c.data_mut(|d| d.get_temp_mut_or_default::<Tips>(tips_id()).current = None);
}
fn queue_tip(c: &Context, id: Id, text: String) {
    c.data_mut(|d| d.get_temp_mut_or_default::<Tips>(tips_id()).current = Some((id, text)));
}
pub fn tip(a: &Response, t: impl Into<String>) {
    if a.hovered() {
        queue_tip(&a.ctx, a.id, t.into());
    }
}
pub trait Tip {
    fn vk_tip(self, t: impl Into<String>) -> Self;
}
impl Tip for Response {
    fn vk_tip(self, t: impl Into<String>) -> Self {
        tip(&self, t);
        self
    }
}
pub fn end_tips(c: &Context, blocked: bool, now: f64, delay: f64) {
    let pos = c.pointer_hover_pos();
    let (text, wait) = c.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<Tips>(tips_id());
        if blocked {
            state.blocked = pos;
            state.last = None;
            state.current = None;
        }
        if state
            .blocked
            .zip(pos)
            .is_some_and(|(a, b)| a.distance(b) < 3.)
        {
            return (None, 0.);
        }
        state.blocked = None;
        let id = state.current.as_ref().map(|v| v.0);
        if id != state.last {
            state.last = id;
            state.since = now;
        }
        (state.current.take(), delay - (now - state.since))
    });
    if let Some((_, t)) = text {
        if wait > 0. {
            c.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        if let Some(p) = pos {
            Area::new(Id::new("tip"))
                .order(Order::Tooltip)
                .interactable(false)
                .fixed_pos(p + vec2(16., 19.))
                .show(c, |u| {
                    Frame::new()
                        .fill(Color32::from_gray(33))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(10, 8))
                        .shadow(Shadow {
                            offset: [0, 3],
                            blur: 12,
                            spread: 0,
                            color: black(88),
                        })
                        .show(u, |v| {
                            v.set_max_width(360.);
                            v.label(RichText::new(t).font(font(13., false)).color(WHITE));
                        });
                });
        }
    }
}

/// Symmetric acceleration and braking with zero velocity at each end.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Analytic critically damped response. Interruptions retain both position and velocity.
pub fn glide(c: &Context, id: Id, goal: f32, seconds: f32) -> f32 {
    if seconds <= 0.002 {
        return goal;
    }
    let now = c.input(|i| i.time);
    let (x, moving) = c.data_mut(|m| {
        let (x, v, last) = m.get_temp_mut_or_insert_with(id, || (goal, 0f32, now));
        let t = ((now - *last) as f32).clamp(0., 0.06);
        *last = now;
        let rate = 6. / seconds;
        let decay = (-rate * t).exp();
        let gap = *x - goal;
        let k = *v + rate * gap;
        *x = goal + (gap + k * t) * decay;
        *v = (*v - rate * k * t) * decay;
        let moving = (*x - goal).abs() > 0.015 || v.abs() > 0.03;
        if !moving {
            *x = goal;
            *v = 0.;
        }
        (*x, moving)
    });
    if moving {
        c.request_repaint();
    }
    x
}
