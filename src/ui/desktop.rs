use super::*;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu as TrayMenu, MenuEvent, MenuItem},
};

#[derive(Clone, Copy)]
pub(super) enum Intent {
    Go(Page),
    Navigate(bool),
    Close,
    Exit,
}
#[derive(Default)]
pub(super) struct Desktop {
    pub original: Option<AppSettings>,
    pending: Option<Intent>,
    pub reset: bool,
    prompt: bool,
    pub hidden: bool,
    #[cfg(windows)]
    hwnd: Option<isize>,
    tray: Option<TrayIcon>,
    eq: [f32; 5],
}
fn make_tray() -> Option<TrayIcon> {
    #[cfg(target_os = "linux")]
    if ![
        "/usr/lib/x86_64-linux-gnu/",
        "/usr/lib/",
        "/usr/lib64/",
        "/lib/",
    ]
    .iter()
    .any(|p| {
        ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
            .iter()
            .any(|l| std::path::Path::new(p).join(l).exists())
    }) {
        return None;
    }
    // A session without a StatusNotifier host cannot bring a hidden window back.
    #[cfg(target_os = "linux")]
    if !std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.StatusNotifierWatcher",
            "--object-path",
            "/StatusNotifierWatcher",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            "org.kde.StatusNotifierWatcher",
            "IsStatusNotifierHostRegistered",
            "--timeout",
            "1",
        ])
        .output()
        .is_ok_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("true")
        })
    {
        return None;
    }
    let menu = TrayMenu::new();
    for (id, name) in [
        ("show", "Открыть Wavely"),
        ("prev", "Предыдущий трек"),
        ("play", "Воспроизвести / пауза"),
        ("next", "Следующий трек"),
        ("quiet", "Тише"),
        ("loud", "Громче"),
        ("mute", "Включить / выключить звук"),
        ("settings", "Настройки"),
        ("exit", "Выйти"),
    ] {
        menu.append(&MenuItem::with_id(id, name, true, None)).ok()?;
    }
    let im = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/logo.png")).ok()?;
    TrayIconBuilder::new()
        .with_tooltip("Wavely")
        .with_menu_on_left_click(false)
        .with_icon(Icon::from_rgba(im.rgba, im.width, im.height).ok()?)
        .with_menu(Box::new(menu))
        .build()
        .ok()
}
impl Desktop {
    pub fn new(demo: bool, _cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            _cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(win) => Some(win.hwnd.get()),
                _ => None,
            })
        };
        Self {
            #[cfg(windows)]
            hwnd,
            tray: if demo { None } else { make_tray() },
            ..Default::default()
        }
    }
}
// Windows stops delivering invalidation-driven paints to hidden windows. The
// native timer keeps playback state, queue advancement and tray commands alive.
// It belongs to this HWND and the OS releases it when the window is destroyed.
#[cfg(windows)]
impl Desktop {
    fn tray_timer(&self, enable: bool) -> bool {
        use windows_sys::Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_PAINT},
        };
        const TIMER: usize = 0x57415645;
        unsafe extern "system" fn wake(hwnd: HWND, _msg: u32, _id: usize, _time: u32) {
            // SAFETY: this timer is attached to the app's window on the UI thread.
            unsafe {
                PostMessageW(hwnd, WM_PAINT, 0, 0);
            }
        }
        let Some(hwnd) = self.hwnd else { return false };
        // SAFETY: the creation context refers to the root window for the app's lifetime.
        unsafe {
            if enable {
                SetTimer(hwnd as HWND, TIMER, 160, Some(wake)) != 0
            } else {
                KillTimer(hwnd as HWND, TIMER) != 0
            }
        }
    }
}
impl App {
    pub(super) fn guard_settings(&mut self, action: Intent) -> bool {
        if let Some(old) = self.desktop.original.as_ref() {
            let mut initial = old.clone();
            initial.size = self.s.settings.size;
            initial.mode = self.s.settings.mode;
            if serde_json::to_value(initial).ok() != serde_json::to_value(&self.s.settings).ok() {
                self.desktop.pending = Some(action);
                return true;
            }
        }
        false
    }
    fn restore_tray(&mut self, c: &Context) {
        #[cfg(windows)]
        if self.desktop.hidden {
            self.desktop.tray_timer(false);
        }
        self.desktop.hidden = false;
        c.send_viewport_cmd(ViewportCommand::Visible(true));
        c.send_viewport_cmd(ViewportCommand::Minimized(false));
        c.send_viewport_cmd(ViewportCommand::Focus);
    }
    fn desktop_action(&mut self, c: &Context, action: Intent) {
        match action {
            Intent::Exit => {
                self.exit = true;
                c.send_viewport_cmd(ViewportCommand::Close);
            }
            Intent::Close => match self.s.settings.close_action {
                1 if self.desktop.tray.is_some() => {
                    #[cfg(windows)]
                    if !self.desktop.tray_timer(true) {
                        c.send_viewport_cmd(ViewportCommand::Minimized(true));
                        return;
                    }
                    self.desktop.hidden = true;
                    c.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                1 => {
                    self.notify("Трей недоступен. Окно свёрнуто");
                    c.send_viewport_cmd(ViewportCommand::Minimized(true));
                }
                2 => self.desktop_action(c, Intent::Exit),
                _ => self.desktop.prompt = true,
            },
            Intent::Go(p) => self.go(p),
            Intent::Navigate(back) => self.navigate(back),
        }
    }
    pub(super) fn desktop_frame(&mut self, c: &Context) {
        if self.review.is_some() {
            return;
        }
        if self.desktop.eq != self.s.settings.eq {
            self.desktop.eq = self.s.settings.eq;
            self.backend.engine.equalizer(self.desktop.eq);
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                self.restore_tray(c);
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            match event.id.as_ref() {
                "show" => self.restore_tray(c),
                "settings" => {
                    self.restore_tray(c);
                    self.go(Page::Settings);
                }
                "exit" => {
                    if self.guard_settings(Intent::Exit) {
                        self.restore_tray(c);
                    } else {
                        self.desktop_action(c, Intent::Exit);
                    }
                }
                _ if self.login.is_some() => {}
                "prev" => self.step(false),
                "next" => self.step(true),
                "play" => self.toggle(),
                "mute" => self.s.play.muted = !self.s.play.muted,
                "quiet" | "loud" => {
                    self.s.play.volume = (self.s.play.volume
                        + if event.id.as_ref() == "quiet" {
                            -0.05
                        } else {
                            0.05
                        })
                    .clamp(0., 1.);
                    self.s.play.muted = false;
                }
                _ => {}
            }
        }
        if self.desktop.hidden {
            c.request_repaint_after(Duration::from_millis(120));
        }
        if !self.exit && c.input(|i| i.viewport().close_requested()) {
            let pending = self.guard_settings(Intent::Close);
            if !pending && self.s.settings.close_action == 2 {
                self.exit = true;
            } else {
                c.send_viewport_cmd(ViewportCommand::CancelClose);
                if !pending {
                    self.desktop_action(c, Intent::Close)
                }
            }
        }
        let pending = self.desktop.pending;
        if pending.is_none() && !self.desktop.prompt && !self.desktop.reset {
            return;
        }
        let mut result = 0;
        let modal = eframe::egui::Modal::new(Id::new("desktop-actions")).show(c, |u| {
            u.set_min_width(340.);
            let (title, yes, no) = if pending.is_some() {
                ("Сохранить настройки?", "Сохранить", "Не сохранять")
            } else if self.desktop.reset {
                ("Вернуть настройки по умолчанию?", "Сбросить", "")
            } else {
                ("При закрытии Wavely", "Свернуть в трей", "Выйти")
            };
            u.heading(title);
            if self.desktop.prompt {
                u.label("Выбор можно изменить в общих настройках.");
            }
            u.add_space(16.);
            u.horizontal(|u| {
                if u.button(yes).clicked() {
                    result = 1;
                }
                if !no.is_empty() && u.button(no).clicked() {
                    result = 2;
                }
                if u.button("Отмена").clicked() {
                    result = 3;
                }
            });
        });
        if result == 0 && modal.should_close() {
            result = 3;
        }
        if result == 0 {
            return;
        }
        if let Some(action) = self.desktop.pending.take() {
            if result != 3 {
                if let Some(old) = self.desktop.original.take()
                    && result == 2
                {
                    self.s.settings = old;
                }
                self.storage.save(&self.s);
                self.desktop_action(c, action);
            }
        } else if self.desktop.reset {
            self.desktop.reset = false;
            if result == 1 {
                self.s.settings = AppSettings::default();
                self.s.settings.migrate();
            }
        } else {
            self.desktop.prompt = false;
            if result != 3 {
                self.s.settings.close_action = result;
                self.storage.save(&self.s);
                self.desktop_action(c, Intent::Close);
            }
        }
    }
}
