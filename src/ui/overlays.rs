use super::*;
impl App {
    pub(super) fn dislike(&mut self, id: usize) {
        super::tracks::toggle_set(&mut self.s.hidden, id);
        let on = self.s.hidden.contains(&id);
        if self.real
            && let Some(audio) = self.cat.vk_audio(id)
        {
            self.backend.reaction(audio, true, on);
        }
        self.notify(if on {
            "Не будем рекомендовать"
        } else {
            "Трек снова в рекомендациях"
        })
    }
    pub(super) fn add_to(&mut self, k: usize, id: usize) {
        let l = &mut self.s.playlists[k];
        let mut added = 0;
        let ids = if self.filters.selected.contains(&id) {
            self.filters.selected.iter().copied().collect()
        } else {
            vec![id]
        };
        for i in ids {
            if !l.tracks.contains(&i) {
                l.tracks.push(i);
                added += 1;
            }
        }
        let sync = if self.real && added > 0 {
            let p = self.s.playlists[k].clone();
            if p.owned && p.server_id.is_some() {
                let keys: Vec<String> = p
                    .tracks
                    .iter()
                    .filter_map(|&t| self.cat.vk_audio(t))
                    .map(|a| a.key())
                    .collect();
                Some((p, keys))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((p, keys)) = sync {
            self.backend.edit_playlist(
                p.server_id.unwrap_or(0),
                p.owner_id.unwrap_or(self.active_account_id()),
                p.name.clone(),
                p.desc.clone(),
                keys,
            );
        }
        self.filters.dirty = true;
        self.notify(if added > 0 {
            format!("Добавлено в «{}»   •   {added}", self.s.playlists[k].name)
        } else {
            "Уже в плейлисте".into()
        })
    }
    pub(super) fn show_toast(&mut self, u: &mut Ui, r: Rect) {
        let Some((t, when, undo)) = self.toast.clone() else {
            return;
        };
        let dt = (self.now - when) as f32;
        if dt > 3.7 {
            self.toast = None;
            return;
        }
        let opacity = if self.motion() {
            (dt.min(3.7 - dt) * 6.).clamp(0., 1.)
        } else {
            1.
        };
        let rr = rect(
            r.center().x - 193.,
            r.bottom() - self.s.settings.design.bar - 88.,
            386.,
            50.,
        );
        Area::new(Id::new("undo-toast"))
            .order(Order::Middle)
            .fixed_pos(rr.min)
            .movable(false)
            .fade_in(false)
            .show(u.ctx(), |u| {
                let rr = u.allocate_space(rr.size()).1;
                let mut v = child(u, rr, "toast");
                v.set_opacity(opacity);
                fill(&v, rr, 14., Color32::from_gray(53));
                line(&v, rr, 14., glass(24));
                fit(
                    &v,
                    rect(
                        rr.left() + 17.,
                        rr.top(),
                        if undo == Undo::None { 350. } else { 245. },
                        50.,
                    ),
                    &t,
                    14.,
                    true,
                    WHITE,
                );
                if undo != Undo::None
                    && chip(
                        &mut v,
                        rect(rr.right() - 101., rr.top() + 7., 94., 36.),
                        "",
                        "Отменить",
                        CLEAR,
                        accent(u),
                    )
                {
                    match undo {
                        Undo::Library(i) if self.real => {
                            if !self.s.liked(i) {
                                self.save_track(i);
                            }
                        }
                        Undo::Removed(i) if self.real => {
                            if self.s.liked(i) {
                                self.save_track(i);
                            }
                        }
                        Undo::Library(i) => {
                            self.s.library.insert(i);
                        }
                        Undo::Removed(i) => {
                            self.s.library.remove(&i);
                        }
                        Undo::List(k, i, id) => {
                            if let Some(l) = self.s.playlists.get_mut(k) {
                                l.tracks.insert(i.min(l.tracks.len()), id);
                            }
                        }
                        _ => {}
                    }
                    self.filters.dirty = true;
                    self.toast = None;
                }
            });
    }
    pub(super) fn overlays(&mut self, u: &mut Ui, r: Rect) {
        let c = u.ctx().clone();
        if self.menu.is_some() || self.popup_state.fading() {
            self.context(&c, r)
        }
        let Some(d) = self.dialog else { return };
        let (t, w, h): (&str, f32, f32) = match d {
            Dialog::FolderName(..) => ("Папка плейлистов", 428., 212.),
            Dialog::Details(_) => ("Сведения о треке", 458., 332.),
            Dialog::Mix => ("Настроить VK Микс", 540., 464.),
            Dialog::Edit(i) => (
                if i.is_some() {
                    "Изменить плейлист"
                } else {
                    "Новый плейлист"
                },
                512.,
                448.,
            ),
            Dialog::Delete(_) => ("Удалить плейлист?", 440., 186.),
            Dialog::Confirm => ("Удалить выбранные треки?", 466., 186.),
            Dialog::Add(_) => ("Добавить в плейлист", 432., 390.),
            Dialog::Equalizer => ("Эквалайзер", 496., 342.),
            Dialog::Devices => ("Устройства", 436., 292.),
        };
        let key = Id::new(format!("{d:?}"));
        let modal = Modal::new(key)
            .frame(Frame::NONE)
            .backdrop_color(black(if self.s.settings.blur { 168 } else { 136 }))
            .show(&c, |v| {
                let h = h.min(r.height() - 16.);
                let w = w.min(r.width() - 16.);
                let rr = v.allocate_space(vec2(w, h)).1;
                let mix = d == Dialog::Mix;
                let rad = if mix {
                    18.
                } else {
                    self.s.settings.design.menu_radius
                };
                let blur = self.s.settings.design.menu_blur;
                if blur > 0. && self.s.settings.transparency > 0. {
                    self.shader
                        .draw(v, rr, [blur / 2., 3., 0., rad], DEFAULT, [0.; 4]);
                }
                let theme = self.colors();
                fill(
                    v,
                    rr,
                    rad,
                    if mix {
                        color(theme.rgb[5])
                    } else {
                        color(theme.rgb[5]).gamma_multiply(1. - self.s.settings.transparency)
                    },
                );
                line(v, rr, rad, glass(24));
                let x = rr.left() + 26.;
                let y = rr.top() + 38.;
                label(v, x, y, t, if mix { 22. } else { 24. }, true, WHITE);
                if btn(v, rr.right() - 36., y, "x", "Закрыть", MUTED, 22.) {
                    self.dialog = None;
                }
                if mix {
                    self.mix_picker(v, rr.shrink2(vec2(26., 0.)));
                    return;
                }
                let content = rect(x, y + 36., w - 52., h - 95.);
                let mut inner = child(v, content, "dialog");
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(&mut inner, |v| match d {
                        Dialog::FolderName(p, k) => {
                            let b = block(v, 40.);
                            let a = field(
                                v,
                                b,
                                "folder-name",
                                &mut self.edit.name,
                                "Название папки",
                                false,
                            );
                            v.add_space(12.);
                            let b = block(v, 40.);
                            let n = self.edit.name.trim().to_owned();
                            if (chip(v, b, "check", "Сохранить", CARD, accent(v))
                                || a.lost_focus() && v.input(|i| i.key_pressed(Key::Enter)))
                                && !n.is_empty()
                            {
                                if let Some(j) = k {
                                    let old =
                                        std::mem::replace(&mut self.s.folder_names[j], n.clone());
                                    for x in self.s.folders.values_mut() {
                                        if *x == old {
                                            *x = n.clone();
                                        }
                                    }
                                } else if !self.s.folder_names.contains(&n) {
                                    self.s.folder_names.push(n.clone());
                                }
                                if let Some(i) = p {
                                    self.s.folders.insert(i, n);
                                }
                                self.dialog = None;
                            }
                        }
                        Dialog::Details(i) => {
                            let t = &self.cat.tracks[i];
                            let b = block(v, 94.);
                            self.images.draw(
                                v,
                                self.cat.cover(i),
                                center(x + 39., b.center().y, 78.),
                                6.,
                            );
                            fit(v, b.with_min_x(x + 94.), &t.title, 19., true, WHITE);
                            for name in [
                                self.cat.artist(i),
                                &self.cat.albums[t.album].name,
                                GENRES[t.genre],
                                &time(t.length as f32),
                            ] {
                                let b = block(v, 32.);
                                fit(v, b, name, 15., false, MUTED);
                            }
                        }
                        Dialog::Mix => unreachable!(),
                        Dialog::Edit(k) => {
                            let r = block(v, 56.);
                            let a = field(
                                v,
                                r.with_max_y(r.top() + 44.),
                                "name",
                                &mut self.edit.name,
                                "Название плейлиста",
                                false,
                            );
                            if self.focus == Some("name") {
                                a.request_focus();
                                self.focus = None;
                            }
                            let r = block(v, 56.);
                            field(
                                v,
                                r.with_max_y(r.top() + 44.),
                                "desc",
                                &mut self.edit.desc,
                                "Описание",
                                false,
                            );
                            if self.real && k.is_none() && !self.edit.tracks.is_empty(){
                                self.playlist_preview(v);
                            } else if self.real {
                                caption(v, "Обложка");
                                let note = block(v, 34.);
                                fit(
                                    v,
                                    note,
                                    "Обложка синхронизируется с VK Музыкой",
                                    13.,
                                    false,
                                    MUTED,
                                );
                            } else {
                                caption(v,"Обложка");let rr = block(v, 150.);
                                for i in 0..12 {
                                    let cr = rect(
                                        x + (i % 6) as f32 * 76.,
                                        rr.top() + (i / 6) as f32 * 72.,
                                        64.,
                                        64.,
                                    );
                                    self.images.draw(v, 48 + i, cr, 12.);
                                    if self.edit.cover == 48 + i {
                                        line(v, cr.expand(2.), 13., accent(v))
                                    }
                                    if hit(v, cr).clicked() {
                                        self.edit.cover = 48 + i
                                    }
                                }
                            }
                            let r = block(v, 46.);
                            if chip(v, r, "", "Сохранить", accent(v), BASE)
                                || v.input(|i| i.key_pressed(Key::Enter))
                            {
                                if self.edit.name.trim().is_empty() {
                                    self.focus = Some("name");
                                } else if self.real {
                                    let title = self.edit.name.trim().to_string();
                                    let desc = self.edit.desc.trim().to_string();
                                    let keys: Vec<String> = self
                                        .edit
                                        .tracks
                                        .iter()
                                        .filter_map(|&t| self.cat.vk_audio(t))
                                        .map(|a| a.key())
                                        .collect();
                                    if let Some(i) = k {
                                        if let Some(p) = self.s.playlists.get_mut(i) {
                                            p.name = title.clone();
                                            p.desc = desc.clone();
                                            if p.loaded {
                                                p.tracks = self.edit.tracks.clone();
                                            }
                                            p.owned = true;
                                        }
                                        if self.s.play.queue.source == self.edit.name {
                                            self.s.play.queue.source = title.clone();
                                        }
                                        if let Some(pid) = self.s.playlists.get(i).and_then(|p| p.server_id) {
                                            let owner = self.s.playlists[i]
                                                .owner_id
                                                .unwrap_or(self.active_account_id());
                                            self.backend.edit_playlist(pid, owner, title, desc, keys);
                                            self.notify("Изменения сохраняются в VK");
                                        } else {
                                            self.notify("Изменения сохранены локально");
                                        }
                                    } else {
                                        self.pending_playlist_name = Some(title.clone());
                                        self.notify("Создаём плейлист в VK…");
                                        self.backend.create_playlist(title, desc, keys);
                                    }
                                    self.dialog = None;
                                } else {
                                    if let Some(i) = k {
                                        if self.s.play.queue.source == self.s.playlists[i].name {
                                            self.s.play.queue.source = self.edit.name.clone();
                                        }
                                        self.s.playlists[i] = self.edit.clone();
                                        self.notify("Изменения сохранены")
                                    } else {
                                        let index = self.s.playlists.len();
                                        self.s.playlists.push(self.edit.clone());
                                        self.go(Page::List(index));
                                        self.notify("Плейлист создан")
                                    }
                                    self.dialog = None;
                                }
                            }
                        }
                        Dialog::Delete(_) | Dialog::Confirm => {
                            let r = block(v, 36.);
                            fit(v, r, "Это действие нельзя отменить", 15., false, MUTED);
                            let r = block(v, 46.);
                            if chip(v, rect(x, r.top(), 160., 42.), "", "Отмена", CARD, WHITE)
                            {
                                self.dialog = None
                            }
                            if chip(
                                v,
                                rect(r.right() - 172., r.top(), 172., 42.),
                                "trash-2",
                                "Удалить",
                                RED,
                                BASE,
                            ) {
                                if let Dialog::Delete(k) = d {
                                    let removed = self.s.playlists.get(k).cloned();
                                    if let Some(rem) = removed.clone()
                                        && self.real
                                        && let Some(pid) = rem.server_id
                                    {
                                        self.backend.delete_playlist(
                                            rem.owner_id.unwrap_or(self.active_account_id()),
                                            pid,
                                        );
                                    }
                                    if self.s.play.queue.source == self.s.playlists[k].name {
                                        self.s.play.queue.source = "Очередь".into();
                                    }
                                    self.s.playlists.remove(k);
                                    self.remap_catalog(k);
                                    self.s.folders.remove(&k);
                                    self.s.folders = std::mem::take(&mut self.s.folders)
                                        .into_iter()
                                        .map(|(i, f)| (if i > k { i - 1 } else { i }, f))
                                        .collect();
                                    let remap = |v: usize| {
                                        if v == k {
                                            None
                                        } else {
                                            Some(if v > k { v - 1 } else { v })
                                        }
                                    };
                                    self.s.settings.order = self
                                        .s
                                        .settings
                                        .order
                                        .iter()
                                        .copied()
                                        .filter_map(remap)
                                        .collect();
                                    self.s.settings.pins = self
                                        .s
                                        .settings
                                        .pins
                                        .iter()
                                        .copied()
                                        .filter_map(remap)
                                        .collect();
                                    self.change(Page::Lists);
                                    self.back.retain(|p| !matches!(p, Page::List(_)));
                                    self.forward.clear();
                                    self.notify("Плейлист удалён")
                                } else {
                                    self.s
                                        .library
                                        .retain(|i| !self.filters.selected.contains(i));
                                    self.filters.selected.clear();
                                    self.filters.dirty = true;
                                    self.notify("Треки удалены")
                                }
                                self.dialog = None;
                            }
                        }
                        Dialog::Add(id) => {
                            let r = block(v, 44.);
                            if chip(v, r, "plus", "Новый плейлист", CARD, WHITE) {
                                self.open_edit(None);
                                self.edit.tracks = if self.filters.selected.contains(&id) {
                                    self.filters.selected.iter().copied().collect()
                                } else {
                                    vec![id]
                                };
                            }
                            for k in 0..self.s.playlists.len() {
                                let l = &self.s.playlists[k];
                                if !l.owned {
                                    continue;
                                }
                                let r = block(v, 56.);
                                let a = hit(v, r);
                                if a.hovered() {
                                    fill(v, r, 11., glass(13))
                                }
                                self.images.draw(
                                    v,
                                    l.cover,
                                    center(x + 24., r.center().y, 40.),
                                    9.,
                                );
                                fit(v, r.shrink2(vec2(57., 0.)), &l.name, 15., true, WHITE);
                                if l.tracks.contains(&id) {
                                    icon(v, r.right() - 22., r.center().y, 18., "check", accent(v))
                                }
                                if a.clicked() {
                                    self.add_to(k, id);
                                    self.dialog = None;
                                }
                            }
                        }
                        Dialog::Devices => {
                            if self.real {
                                let r = block(v, 46.);
                                fit(
                                    v,
                                    r,
                                    if cfg!(target_os = "linux") { "Системный вывод Linux" } else { "Системный вывод Windows" },
                                    15.,
                                    true,
                                    WHITE,
                                );
                                let r = block(v, 54.);
                                fit(
                                    v,
                                    r,
                                    if cfg!(target_os = "linux") { "Устройство воспроизведения выбирается в настройках звука системы." } else { "Устройство воспроизведения выбирается в параметрах звука Windows. Wavely использует системный проигрыватель Windows Media." },
                                    13.,
                                    false,
                                    MUTED,
                                );
                                caption(v, if cfg!(target_os = "linux") { "Linux · mpv" } else { "Media Foundation · Windows Media Player" });
                            } else {
                                for (i, n) in ["Этот компьютер", "Наушники Егора", "Телефон"]
                                    .iter()
                                    .enumerate()
                                {
                                    let r = block(v, 60.).shrink(3.);
                                    if chip(
                                        v,
                                        r,
                                        ["laptop", "headphones", "smartphone"][i],
                                        n,
                                        if self.device == i {
                                            accent(v).gamma_multiply(0.18)
                                        } else {
                                            CARD
                                        },
                                        WHITE,
                                    ) {
                                        self.device = i;
                                        self.dialog = None;
                                        self.notify("Устройство выбрано • демо")
                                    }
                                }
                            }
                        }
                        Dialog::Equalizer => {
                            for (i, n) in ["100 Гц", "600 Гц", "3 кГц", "10 кГц"]
                                .iter()
                                .enumerate()
                            {
                                let r = block(v, 48.);
                                label(v, x, r.center().y, *n, 14., true, WHITE);
                                let mut gain = self.s.settings.eq[i] + 12.;
                                if slider(v, r.shrink2(vec2(84., 0.)), &mut gain, 24., false) {
                                    self.s.settings.eq[i] = (gain - 12.).round();
                                }
                                label(
                                    v,
                                    r.right() - 60.,
                                    r.center().y,
                                    format!("{:+} дБ", self.s.settings.eq[i]),
                                    14.,
                                    false,
                                    MUTED,
                                );
                            }
                            let b = block(v, 42.);
                            if chip(v, b, "", "Сбросить", CARD, WHITE) {
                                self.s.settings.eq = [0.; 5]
                            }
                        }
                    });
            });
        if modal.backdrop_response.clicked() {
            self.dialog = None;
        }
    }
    fn playlist_preview(&mut self, v: &mut Ui) {
        caption(v, &format!("Треки · {}", self.edit.tracks.len()));
        let mut remove = None;
        ScrollArea::vertical()
            .id_salt("new-playlist-preview")
            .max_height(102.)
            .show(v, |list| {
                for (idx, &id) in self.edit.tracks.iter().enumerate() {
                    let r = block(list, 34.);
                    self.images.draw(
                        list,
                        self.cat.cover(id),
                        center(r.left() + 14., r.center().y, 28.),
                        5.,
                    );
                    fit(
                        list,
                        r.with_min_x(r.left() + 38.).with_max_x(r.right() - 34.),
                        &format!("{} · {}", self.cat.tracks[id].title, self.cat.artist(id)),
                        14.,
                        false,
                        WHITE,
                    );
                    if btn(
                        list,
                        r.right() - 16.,
                        r.center().y,
                        "x",
                        "Убрать",
                        MUTED,
                        14.,
                    ) {
                        remove = Some(idx);
                    }
                }
            });
        if let Some(idx) = remove {
            self.edit.tracks.remove(idx);
        }
        v.add_space(12.);
    }
    fn remap_catalog(&mut self, k: usize) {
        if self.real {
            self.browse.tabs.retain_mut(|p| {
                if let Page::List(i) = p {
                    if *i == k {
                        return false;
                    }
                    if *i > k {
                        *i -= 1;
                    }
                }
                true
            });
            for block in self
                .home_blocks
                .iter_mut()
                .chain(self.browse.artists.values_mut().flatten())
                .chain(self.browse.loaded.values_mut().flat_map(|(v, _)| v))
            {
                block.playlist_indices.retain_mut(|i| {
                    if *i == k {
                        return false;
                    }
                    if *i > k {
                        *i -= 1;
                    }
                    true
                });
            }
        }
    }
    fn mix_picker(&mut self, u: &mut Ui, r: Rect) {
        let server_options = self.real
            || self
                .review
                .as_ref()
                .is_some_and(review::Review::catalog_preview);
        let bottom = r.bottom() - 64.;
        let mut body = child(
            u,
            r.with_min_y(r.top() + 69.).with_max_y(bottom - 12.),
            "mix-options",
        );
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |v| {
                if server_options {
                    self.browse.mix.show(v, &self.backend);
                    return;
                }
                choice(v, "Настроение", &MOOD, &mut self.draft.mood);
                v.add_space(19.);
                choice(
                    v,
                    "Узнаваемость",
                    &["Знакомое", "Незнакомое", "Новинки"],
                    &mut self.draft.familiarity,
                );
                v.add_space(19.);
                choice(
                    v,
                    "Язык",
                    &["Русский", "Иностранный", "Без слов"],
                    &mut self.draft.language,
                );
            });
        let reset = rect(r.left() - 8., bottom, 104., 40.);
        let available = if server_options {
            !self.browse.mix.draft.is_empty()
        } else {
            self.draft != MixPreferences::default()
        };
        if available {
            let a = hit(u, reset);
            let tint = hover(u, &a);
            fill(u, reset, 10., glass((tint * 16.) as u8));
            if a.clicked() {
                self.draft = Default::default();
                self.browse.mix.draft.clear();
            }
        }
        mid(
            u,
            reset.center().x,
            reset.center().y,
            "Сбросить",
            14.,
            true,
            if available { MUTED } else { DIM },
        );
        let b = rect(r.right() - 144., bottom, 144., 40.);
        let dirty = if server_options {
            self.browse.mix.saved != self.browse.mix.draft && !self.mix_waiting
        } else {
            self.draft != self.s.mix
        };
        let mut bg = accent(u).gamma_multiply(0.19);
        let mut fg = accent(u).gamma_multiply(0.75);
        let mut clicked = false;
        if dirty {
            let a = hit(u, b);
            bg = accent(u).lerp_to_gamma(WHITE, 0.12 * hover(u, &a));
            fg = contrast(BASE, bg);
            clicked = a.clicked();
        }
        fill(u, b, 10., bg);
        mid(u, b.center().x, b.center().y, "Применить", 15., true, fg);
        if clicked {
            if server_options {
                self.browse.mix.restart = true;
                self.browse.mix.saved = self.browse.mix.draft.clone();
                self.s.vk_mix_options = Some(self.browse.mix.saved.clone());
                self.dialog = None;
                if self.s.play.playing && self.s.play.queue.source == "VK Микс" {
                    self.start_vk_mix()
                } else {
                    self.notify("Настройки применятся при запуске Микса")
                }
                return;
            }
            self.s.mix = self.draft;
            self.filters.dirty = true;
            if self.s.play.queue.source == "VK Микс" {
                let playing = self.s.play.playing;
                self.start(self.cat.recommend(&self.s), 0, "VK Микс");
                self.s.play.playing = playing;
            }
            self.mix_scroll = 0.;
            self.dialog = None;
            self.notify("Настройки Микса сохранены")
        }
    }

    pub(super) fn moods(&mut self, u: &mut Ui) {
        let r = block(u, 120.);
        let w = ((r.width() + 8.) / 6.).min(156.);
        for (i, t) in MOOD.iter().enumerate() {
            let b = rect(r.left() + i as f32 * w, r.top() + 2., w - 8., 110.);
            let a = hit(u, b);
            let hot = hover(u, &a);
            fill(u, b, 11., glass((11. + hot * 12.) as u8));
            self.images.draw(
                u,
                81 + i,
                center(
                    b.center().x,
                    b.top() + 40. - hot * 3.,
                    (53. + hot * 3.).min(w - 16.),
                ),
                11.,
            );
            mid(
                u,
                b.center().x,
                b.bottom() - 20.,
                t,
                if w < 96. { 11. } else { 13. },
                true,
                WHITE,
            );
            if a.clicked() {
                self.mix((i + 1) * 7, *t)
            }
        }
    }
}
fn caption(u: &mut Ui, t: &str) {
    let r = block(u, 36.);
    label(u, r.left(), r.center().y, t, 15., true, WHITE)
}
fn choice(u: &mut Ui, title: &str, names: &[&str], value: &mut usize) {
    let head = block(u, 33.);
    label(
        u,
        head.left(),
        head.center().y - 3.,
        title,
        15.,
        true,
        WHITE,
    );
    for (row, group) in names.chunks(3).enumerate() {
        if row > 0 {
            u.add_space(8.);
        }
        let r = block(u, 40.);
        let step = (r.width() + 8.) / 3.;
        for (col, name) in group.iter().enumerate() {
            let index = row * 3 + col + 1;
            let b = rect(r.left() + step * col as f32, r.top(), step - 8., 40.);
            let a = hit(u, b);
            if a.clicked() {
                *value = if *value == index { 0 } else { index };
            }
            let t = ease(u.ctx().animate_bool_with_time(
                a.id.with("mix-choice"),
                *value == index,
                u.style().animation_time,
            ));
            let hot = hover(u, &a);
            let tone = accent(u);
            fill(u, b, 10., glass((16. + hot * 13.) as u8));
            fill(u, b, 10., tone.gamma_multiply(0.16 * t));
            let fg = u.visuals().widgets.active.fg_stroke.color;
            let c = fg.gamma_multiply(0.88 + hot * 0.12).lerp_to_gamma(tone, t);
            if t > 0. {
                icon(
                    u,
                    b.left() + 17.,
                    b.center().y,
                    15.,
                    "check",
                    tone.gamma_multiply(t),
                );
            }
            mid(u, b.center().x + t * 5., b.center().y, *name, 14., false, c);
        }
    }
}

impl App {
    pub(super) fn accounts_modal(&mut self, _u: &mut Ui, r: Rect) {
        let c = _u.ctx().clone();
        let (mut accounts, active_id) = if self.review.is_some() {
            (
                vec![crate::accounts::AccountInfo {
                    id: 1,
                    first_name: "Алексей".into(),
                    last_name: "Смирнов".into(),
                    screen_name: "listener".into(),
                    has_session: true,
                    ..Default::default()
                }],
                Some(1),
            )
        } else {
            (
                self.backend.store.accounts.clone(),
                self.backend.store.active_id,
            )
        };
        accounts.sort_by_key(|a| Some(a.id) != active_id);
        let width = 580.0_f32.min(r.width() - 16.);
        let height = (144. + accounts.len().max(1) as f32 * 84.).min(r.height() - 24.);
        Modal::new(Id::new("accounts-manager"))
            .frame(Frame::NONE)
            .backdrop_color(black(if self.s.settings.blur { 168 } else { 136 }))
            .show(&c, |v| {
                let rr = v.allocate_space(vec2(width, height)).1;
                let mut v = child(v, rr, "accounts-body");
                fill(&v, rr, 16., PANEL);
                let x = rr.left() + 24.;
                let top = rr.top() + 20.;
                label(&v, x, top + 10., "Управление аккаунтами", 21., true, WHITE);
                if btn(
                    &mut v,
                    rr.right() - 28.,
                    top + 10.,
                    "x",
                    "Закрыть",
                    MUTED,
                    18.,
                ) {
                    self.account_dialog = false;
                    self.account_delete_confirm = None;
                }
                let list = rect(x, rr.top() + 66., width - 48., height - 144.);
                let mut container = child(&mut v, list, "account-list");
                ScrollArea::vertical()
                    .id_salt("saved-accounts")
                    .auto_shrink([false, false])
                    .show(&mut container, |ui| {
                        let content = block(ui, accounts.len().max(1) as f32 * 84.);
                        let mut v = child(ui, content, "profile-list");
                        let mut y = v.max_rect().top();
                        if accounts.is_empty() {
                            fit(
                                &v,
                                rect(x, y, rr.width() - 48., 30.),
                                "Сохранённых аккаунтов пока нет",
                                14.,
                                false,
                                MUTED,
                            );
                        }
                        for acc in accounts.iter() {
                            let row = rect(x, y, content.width(), 76.);
                            if !v.is_rect_visible(row) {
                                y += 84.;
                                continue;
                            }
                            let active = active_id == Some(acc.id);
                            fill(
                                &v,
                                row,
                                12.,
                                if active {
                                    accent(&v).gamma_multiply(0.16)
                                } else {
                                    glass(9)
                                },
                            );
                            let art = if active && self.s.user.photo != crate::images::NO_ART {
                                self.s.user.photo
                            } else {
                                self.cat
                                    .remote_art
                                    .get(&acc.photo)
                                    .copied()
                                    .unwrap_or(crate::images::NO_ART)
                            };
                            self.images.draw(
                                &v,
                                art,
                                center(row.left() + 34., row.center().y, 44.),
                                22.,
                            );
                            fit(
                                &v,
                                rect(
                                    row.left() + 68.,
                                    row.top() + 15.,
                                    row.width() - if active { 165. } else { 250. },
                                    22.,
                                ),
                                &acc.name(),
                                15.5,
                                true,
                                WHITE,
                            );
                            let status = if active {
                                format!("{}  ·  активный аккаунт", acc.handle())
                            } else if acc.has_session && !acc.needs_reauth {
                                format!("{}  ·  сессия активна", acc.handle())
                            } else {
                                format!("{}  ·  требуется вход", acc.handle())
                            };
                            fit(
                                &v,
                                rect(
                                    row.left() + 68.,
                                    row.top() + 39.,
                                    row.width() - if active { 165. } else { 250. },
                                    20.,
                                ),
                                &status,
                                12.5,
                                false,
                                if acc.has_session && !acc.needs_reauth {
                                    MUTED
                                } else {
                                    RED
                                },
                            );
                            if active {
                                icon(
                                    &v,
                                    row.right() - 80.,
                                    row.center().y,
                                    20.,
                                    "check",
                                    accent(&v),
                                );
                            } else if acc.has_session && !acc.needs_reauth {
                                let b = rect(row.right() - 158., row.center().y - 17., 92., 34.);
                                if chip(&mut v, b, "", "Войти", CARD, WHITE) {
                                    self.account_dialog = false;
                                    self.switch_account(acc.id);
                                    return;
                                }
                            } else {
                                let b = rect(row.right() - 186., row.center().y - 17., 120., 34.);
                                if chip(&mut v, b, "log-in", "Войти", CARD, WHITE) {
                                    self.account_dialog = false;
                                    let mut l =
                                        login::LoginUi::new(true, &self.backend.store.device_id);
                                    l.set_initial_error(
                                        "Войдите в этот аккаунт VK, чтобы восстановить сессию",
                                    );
                                    self.login = Some(l);
                                    return;
                                }
                            }
                            let confirm = self.account_delete_confirm == Some(acc.id);
                            let del = rect(row.right() - 58., row.center().y - 17., 44., 34.);
                            let a = hit(&mut v, del);
                            if a.hovered() {
                                fill(&v, del, 6., RED.gamma_multiply(0.18));
                            }
                            icon(
                                &v,
                                del.center().x,
                                del.center().y,
                                17.,
                                if confirm { "trash-2" } else { "x" },
                                if confirm { RED } else { MUTED },
                            );
                            if a.clicked() {
                                if confirm {
                                    self.account_delete_confirm = None;
                                    self.logout_account(acc.id, true);
                                    if self.login.is_some() {
                                        self.account_dialog = false;
                                        return;
                                    }
                                } else {
                                    self.account_delete_confirm = Some(acc.id);
                                    self.notify(
                                        "Нажмите ещё раз, чтобы удалить аккаунт и его данные",
                                    );
                                }
                            }
                            y += 84.;
                        }
                    });
                let bottom = rr.bottom() - 62.;
                let add = rect(x, bottom, (width - 60.) * 0.46, 40.);
                let accent_col = accent(&v);
                if chip(&mut v, add, "plus", "Добавить аккаунт", accent_col, BASE) {
                    self.account_dialog = false;
                    self.open_login(true);
                }
                let out = rect(add.right() + 12., bottom, (width - 60.) * 0.54, 40.);
                if chip(&mut v, out, "", "Выйти из всех аккаунтов", CARD, WHITE)
                {
                    self.logout_all_accounts();
                }
            });
    }
}
