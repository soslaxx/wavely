use crate::model::AppSettings;
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
pub const ZOOMS: [f32; 8] = [0.8, 0.9, 1., 1.1, 1.2, 1.25, 1.35, 1.5];
pub const HOME: [&str; 28] = [
    "VK Микс",
    "Быстрый доступ",
    "Недавно слушали",
    "Собрано алгоритмами",
    "Для вас",
    "Жанры",
    "Похоже на прослушанное",
    "Слушайте друг друга",
    "Миксы по артистам",
    "На повторе",
    "Открытия недели",
    "Новые релизы",
    "Плейлисты дня",
    "Популярные альбомы",
    "Чарт VK Музыки",
    "Музыка друзей",
    "Популярное сейчас",
    "Любимые артисты",
    "Забытые любимые",
    "Продолжить прослушивание",
    "Персональные миксы",
    "Настроения",
    "Музыка для работы",
    "Музыка для сна",
    "Музыка для прогулки",
    "Вечерние подборки",
    "Альбомы недели",
    "Рекомендуемые подкасты",
];
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Section {
    pub id: usize,
    pub enabled: bool,
    pub rows: usize,
    pub size: f32,
    pub format: usize,
}
pub fn sections() -> Vec<Section> {
    (0..=HOME.len())
        .map(|id| Section {
            id,
            enabled: true,
            rows: match id {
                1 => 2,
                5 | 6 | 7 | 9 | 14 | 15 | 18 => 3,
                _ => 1,
            },
            size: 166.,
            format: 0,
        })
        .collect()
}
pub fn section_name(id: usize) -> &'static str {
    HOME.get(id).copied().unwrap_or("Аудиокниги")
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Theme {
    pub name: String,
    pub rgb: [u32; 9],
    pub opacity: f32,
    pub radius: f32,
    pub shadow: f32,
    pub lines: f32,
}
pub const THEMES: [&str; 8] = [
    "Midnight",
    "Pure Black",
    "Graphite",
    "Deep Navy",
    "AMOLED",
    "Midnight Purple",
    "Classic VK",
    "Adaptive",
];
pub fn color(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn hex(c: Color32) -> u32 {
    u32::from_be_bytes([0, c.r(), c.g(), c.b()])
}
pub fn contrast(mut c: Color32, bg: Color32) -> Color32 {
    let light = |c: Color32| {
        let [r, g, b] =
            [c.r(), c.g(), c.b()].map(|k| ((k as f32 / 255. + 0.055) / 1.055).powf(2.4));
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let b = light(bg);
    for _ in 0..24 {
        let l = light(c);
        if l.max(b) / l.min(b) >= 4.5 {
            break;
        }
        c = c.lerp_to_gamma(
            if b < 0.22 {
                Color32::WHITE
            } else {
                Color32::BLACK
            },
            0.12,
        );
    }
    c
}
impl Theme {
    pub fn built(i: usize) -> Self {
        let [base, surface, side, top, bar, menu, accent] = [
            [0x0c0d0f, 0x1a1b1d, 0x08090a, 0, 0, 0x202020, 0x55acff],
            [0, 0x141414, 0, 0, 0, 0x202020, 0x55acff],
            [
                0x18191d, 0x292b31, 0x141519, 0x0f1012, 0x16171b, 0x292a30, 0x90bafa,
            ],
            [
                0x0d1826, 0x182940, 0x05101e, 0x020916, 0x060e19, 0x172636, 0x65cfff,
            ],
            [0, 0x101010, 0, 0, 0, 0x141414, 0xeeeeff],
            [
                0x171124, 0x271f39, 0x100b1b, 0x080510, 0x0e0817, 0x281e36, 0xb393ff,
            ],
            [
                0x19191a, 0x2a2b2c, 0x212122, 0x202122, 0x232425, 0x303132, 0x529ef4,
            ],
            [
                0x0d1016, 0x1a1d23, 0x0b0c11, 0x040608, 0x060608, 0x202126, 0x55acff,
            ],
        ][i.min(7)];
        Self {
            name: THEMES[i.min(7)].into(),
            rgb: [
                base, surface, side, top, bar, menu, accent, 0xffffff, 0xb3b5ba,
            ],
            opacity: 1.,
            radius: 7.,
            shadow: 1.,
            lines: 1.,
        }
    }
    pub fn base(&self) -> Color32 {
        color(self.rgb[0])
    }
    pub fn accent(&self) -> Color32 {
        contrast(color(self.rgb[6]), self.base())
    }
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 64
            && self.rgb.iter().all(|c| *c <= 0xffffff)
            && (0.5..=1.).contains(&self.opacity)
            && (0.0..=18.).contains(&self.radius)
            && (0.0..=1.).contains(&self.shadow)
            && (0.0..=2.).contains(&self.lines)
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self::built(0)
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub settings: AppSettings,
}
macro_rules! design{($($key:ident:$ty:ty=$v:expr),*$(,)?)=>{
#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub struct Design{$(pub $key:$ty,)*}
impl Default for Design{fn default()->Self{Self{$($key:$v,)*}}}
}}
design! {
zoom:usize=2,
body:f32=14.,
auto_color:bool=false,
cover:f32=48.,
gap:f32=12.,
icon:f32=21.,
labels:bool=true,
counts:bool=true,
first:bool=true,
pinned:bool=true,
collapse:bool=true,
hover_open:bool=false,
wait:f32=450.,
indicator:bool=true,
round:bool=true,
mix_height:f32=0.,
tiny:bool=false,
intensity:f32=1.,
wave:f32=1.,
vivid:f32=1.,
dim:f32=0.,
personal:bool=true,
subtitle:bool=true,
mix_color:bool=false,
bar:f32=80.,
art:f32=56.,
play_size:f32=37.,
ctl:f32=21.,
artist:bool=true,
album:bool=false,
like:bool=true,
pane:bool=true,
show_words:bool=true,
devices:bool=true,
volume:bool=false,
progress:usize=0,
thick:f32=3.,
knob:bool=false,
across:bool=false,
clock:usize=0,
vignette:f32=1.,
bg_scale:f32=1.12,
transition:f32=0.95,
drift:f32=0.,
large:f32=580.,
corner:f32=8.,
shadow:f32=0.25,
record:bool=false,
hide:bool=true,
idle:f32=4.,
flip:bool=false,
ratio:f32=0.54,
sync:usize=0,
size:f32=38.,
weight:usize=1,
leading:f32=1.95,
spacing:f32=0.,
measure:f32=0.96,
align:usize=1,
smooth:bool=true,
glow:bool=true,
power:f32=0.6,
halo:f32=10.,
edge:f32=14.,
defocus:bool=true,
softness:f32=2.,
shade:f32=0.6,
ease:f32=645.,
position:f32=0.42,
fade:bool=true,
tint:bool=false,
follow:bool=true,
estimate:bool=true,
pauses:bool=true,
seek:bool=true,
resume:bool=true,
delay:f32=6.,
menu_font:f32=15.,
menu_icon:f32=19.,
item:f32=40.,
menu_radius:f32=8.,
menu_shadow:f32=0.7,menu_blur:f32=0.,
hints:bool=true,
icons:bool=true,
sub_delay:f32=180.,
tip_delay:f32=540.,
pop:bool=true,
playlist_first:bool=true,
history:bool=true,
idle_save:bool=true,
nav:usize=0,categories:Vec<usize>=(0..14).collect(),hidden:Vec<usize>=vec![],home:Vec<Section>=sections(),
custom:Theme=Theme::default(),chosen:Option<u32>=None,recent:Vec<u32>=vec![],lyric_colors:[u32;3]=[0xffffff,0xeeeeff,0xd4d8ee],static_bg:u32=0x100c19,image:String=String::new()
}
impl AppSettings {
    pub fn colors(&self, p: [[f32; 3]; 2]) -> Theme {
        let mut t = if self.theme == 8 {
            self.design.custom.clone()
        } else {
            Theme::built(self.theme)
        };
        let [r, g, b] = p[0].map(|v| (v * 255.) as u8);
        let hue = Color32::from_rgb(r, g, b);
        if self.theme == 7 {
            for (n, channel) in t.rgb.iter_mut().take(6).enumerate() {
                *channel =
                    hex(color(*channel).lerp_to_gamma(hue, if n == 0 { 0.14 } else { 0.08 }));
            }
        }
        if let Some(v) = self.design.chosen {
            t.rgb[6] = v
        }
        if self.design.auto_color || self.theme == 7 && self.design.chosen.is_none() {
            t.rgb[6] = hex(hue.lerp_to_gamma(Color32::WHITE, 0.25));
        }
        t
    }
    pub fn migrate(&mut self) {
        if self.layout_version < 2 {
            self.design.zoom = [1, 2, 3, 5][self.scale.min(3)];
            if self.layout_version == 0 {
                self.collapsed = true;
                if self.oled {
                    self.theme = 1
                }
            }
            if self.accent > 0 {
                self.design.chosen =
                    Some([0x55acff, 0xae8eff, 0xff79b0, 0x43d3a7, 0xffab5d][self.accent.min(4)])
            }
            if self.transparency == 0.10 {
                self.transparency = 0.;
            }
        }
        if self.layout_version < 3 {
            // Previous maximum speed is the new normal.
            if self.speed == 2. {
                self.speed = 1.;
            }
            if self.mode == 0 {
                self.auto_panel = false;
            }
            self.layout_version = 3;
        }
        self.repair();
    }
    pub fn repair(&mut self) {
        let def = Self::default();
        if !(0..2).contains(&self.language) {
            self.language = def.language;
        }
        if !(0..8).contains(&self.design.zoom) {
            self.design.zoom = def.design.zoom;
        }
        if !(12f32..=17f32).contains(&self.design.body) {
            self.design.body = def.design.body;
        }
        if !(0..3).contains(&self.quality) {
            self.quality = def.quality;
        }
        if !(0f32..=12f32).contains(&self.fade) {
            self.fade = def.fade;
        }
        if !(0f32..=0.12f32).contains(&self.tint) {
            self.tint = def.tint;
        }
        if !(220f32..=300f32).contains(&self.left) {
            self.left = def.left;
        }
        if !(36f32..=52f32).contains(&self.design.cover) {
            self.design.cover = def.design.cover;
        }
        if !(4f32..=18f32).contains(&self.design.gap) {
            self.design.gap = def.design.gap;
        }
        if !(16f32..=24f32).contains(&self.design.icon) {
            self.design.icon = def.design.icon;
        }
        if !(100f32..=1200f32).contains(&self.design.wait) {
            self.design.wait = def.design.wait;
        }
        if !(0f32..=440f32).contains(&self.design.mix_height) {
            self.design.mix_height = def.design.mix_height;
        }
        if !(0f32..=1.6f32).contains(&self.design.intensity) {
            self.design.intensity = def.design.intensity;
        }
        if !(0f32..=2f32).contains(&self.design.wave) {
            self.design.wave = def.design.wave;
        }
        if !(0f32..=1.6f32).contains(&self.design.vivid) {
            self.design.vivid = def.design.vivid;
        }
        if !(0f32..=0.8f32).contains(&self.design.dim) {
            self.design.dim = def.design.dim;
        }
        if !(66f32..=108f32).contains(&self.design.bar) {
            self.design.bar = def.design.bar;
        }
        if !(34f32..=78f32).contains(&self.design.art) {
            self.design.art = def.design.art;
        }
        if !(30f32..=50f32).contains(&self.design.play_size) {
            self.design.play_size = def.design.play_size;
        }
        if !(16f32..=26f32).contains(&self.design.ctl) {
            self.design.ctl = def.design.ctl;
        }
        if !(0..3).contains(&self.design.progress) {
            self.design.progress = def.design.progress;
        }
        if !(2f32..=7f32).contains(&self.design.thick) {
            self.design.thick = def.design.thick;
        }
        if !(0..3).contains(&self.design.clock) {
            self.design.clock = def.design.clock;
        }
        if !(0..6).contains(&self.backdrop) {
            self.backdrop = def.backdrop;
        }
        if !(0f32..=1f32).contains(&self.softness) {
            self.softness = def.softness;
        }
        if !(0.2f32..=0.95f32).contains(&self.darkness) {
            self.darkness = def.darkness;
        }
        if !(0f32..=1.8f32).contains(&self.saturation) {
            self.saturation = def.saturation;
        }
        if !(0f32..=1.5f32).contains(&self.design.vignette) {
            self.design.vignette = def.design.vignette;
        }
        if !(1f32..=1.6f32).contains(&self.design.bg_scale) {
            self.design.bg_scale = def.design.bg_scale;
        }
        if !(0.1f32..=2f32).contains(&self.design.transition) {
            self.design.transition = def.design.transition;
        }
        if !(0f32..=1f32).contains(&self.design.drift) {
            self.design.drift = def.design.drift;
        }
        if !(260f32..=760f32).contains(&self.design.large) {
            self.design.large = def.design.large;
        }
        if !(0f32..=40f32).contains(&self.design.corner) {
            self.design.corner = def.design.corner;
        }
        if !(0f32..=1f32).contains(&self.design.shadow) {
            self.design.shadow = def.design.shadow;
        }
        if !(1f32..=12f32).contains(&self.design.idle) {
            self.design.idle = def.design.idle;
        }
        if !(0.42f32..=0.62f32).contains(&self.design.ratio) {
            self.design.ratio = def.design.ratio;
        }
        if !(0..5).contains(&self.design.sync) {
            self.design.sync = def.design.sync;
        }
        if !(22f32..=64f32).contains(&self.design.size) {
            self.design.size = def.design.size;
        }
        if !(0..3).contains(&self.design.weight) {
            self.design.weight = def.design.weight;
        }
        if !(1.3f32..=2.8f32).contains(&self.design.leading) {
            self.design.leading = def.design.leading;
        }
        if !(-0.5f32..=3f32).contains(&self.design.spacing) {
            self.design.spacing = def.design.spacing;
        }
        if !(0.55f32..=1f32).contains(&self.design.measure) {
            self.design.measure = def.design.measure;
        }
        if !(0..3).contains(&self.design.align) {
            self.design.align = def.design.align;
        }
        if !(0f32..=1f32).contains(&self.design.power) {
            self.design.power = def.design.power;
        }
        if !(5f32..=18f32).contains(&self.design.halo) {
            self.design.halo = def.design.halo;
        }
        if !(1f32..=48f32).contains(&self.design.edge) {
            self.design.edge = def.design.edge;
        }
        if !(0f32..=5f32).contains(&self.design.softness) {
            self.design.softness = def.design.softness;
        }
        if !(0f32..=0.9f32).contains(&self.design.shade) {
            self.design.shade = def.design.shade;
        }
        if !(150f32..=900f32).contains(&self.design.ease) {
            self.design.ease = def.design.ease;
        }
        if !(0.22f32..=0.7f32).contains(&self.design.position) {
            self.design.position = def.design.position;
        }
        if !(1f32..=20f32).contains(&self.design.delay) {
            self.design.delay = def.design.delay;
        }
        if !(13f32..=18f32).contains(&self.design.menu_font) {
            self.design.menu_font = def.design.menu_font;
        }
        if !(16f32..=24f32).contains(&self.design.menu_icon) {
            self.design.menu_icon = def.design.menu_icon;
        }
        if !(32f32..=52f32).contains(&self.design.item) {
            self.design.item = def.design.item;
        }
        if !(0f32..=0.12f32).contains(&self.transparency) {
            self.transparency = def.transparency;
        }
        if !(0f32..=16f32).contains(&self.design.menu_radius) {
            self.design.menu_radius = def.design.menu_radius;
        }
        if !(0f32..=1f32).contains(&self.design.menu_shadow) {
            self.design.menu_shadow = def.design.menu_shadow;
        }
        if !(100f32..=400f32).contains(&self.design.sub_delay) {
            self.design.sub_delay = def.design.sub_delay;
        }
        if !(450f32..=650f32).contains(&self.design.tip_delay) {
            self.design.tip_delay = def.design.tip_delay;
        }
        if !(0.25f32..=2f32).contains(&self.speed) {
            self.speed = def.speed;
        }
        if !(300f32..=380f32).contains(&self.right) {
            self.right = def.right;
        }
        if !(64..=160).contains(&self.cache) {
            self.cache = def.cache;
        }
        if self.size.iter().any(|n| !(400.0..=16384.).contains(n)) {
            self.size = def.size;
        }
        let d = &mut self.design;
        d.recent.retain(|v| *v <= 0xffffff);
        d.recent.truncate(6);
        if d.chosen.is_some_and(|c| c > 0xffffff) {
            d.chosen = None;
        }
        if !(0.0..=12.).contains(&d.menu_blur) {
            d.menu_blur = 0.;
        }
        if d.nav > 3 {
            d.nav = 0
        }
        if !d.custom.valid() {
            d.custom = Theme::default()
        }
        if d.categories.len() != 14 || !(0..14).all(|i| d.categories.contains(&i)) {
            d.categories = (0..14).collect()
        }
        if d.home.len() != HOME.len() + 1
            || !(0..=HOME.len()).all(|i| d.home.iter().any(|s| s.id == i))
            || d.home.iter().any(|s| {
                s.format > 2 || !(1..=4).contains(&s.rows) || !(120.0..=220.).contains(&s.size)
            })
        {
            d.home = sections()
        }
        if self.theme > 8 {
            self.theme = 0
        }
        if self.mode > 7 {
            self.mode = 5
        }
        if self.keys.len() != def.keys.len() {
            self.keys = def.keys
        }
        if self.scale > 3 {
            self.scale = 1
        }
        if self.accent > 4 {
            self.accent = 0
        }
    }
}
