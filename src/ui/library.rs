//! Explicitly confirmed VK library operations. Each job owns a frozen list of keys.
use super::*;
use crate::vk::VkMusic;
use std::sync::mpsc::{Receiver, Sender, channel};
type Key = (i64, i64);
#[derive(Default)]
pub(super) struct LibraryJobs {
    keys: Vec<Key>,
    confirm: String,
    msg: String,
    archive_ready: bool,
    rx: Option<Receiver<Event>>,
    task: Option<tokio::task::JoinHandle<()>>,
}
impl Drop for LibraryJobs {
    fn drop(&mut self) {
        if let Some(job) = self.task.take() {
            job.abort()
        }
    }
}
enum Event {
    Prepared(Vec<Key>),
    Progress(String),
    Removed(Key),
    Archived,
    Done(Result<(), String>),
}
trait Store {
    async fn snapshot(&self) -> Result<Vec<Key>, String>;
    async fn archive(&self, number: usize, keys: &[Key]) -> Result<(), String>;
    async fn remove(&self, key: Key) -> Result<(), String>;
}
impl Store for VkMusic {
    async fn snapshot(&self) -> Result<Vec<Key>, String> {
        let mut keys = vec![];
        loop {
            let (items, total) = self
                .my_tracks(self.user_id, keys.len(), 200)
                .await
                .map_err(|e| e.user_message())?;
            let empty = items.is_empty();
            keys.extend(items.into_iter().map(|a| (a.owner_id, a.id)));
            if keys.len() == total {
                break;
            }
            if empty || keys.len() > total {
                return Err("VK не вернул полный список".into());
            }
            tokio::time::sleep(Duration::from_millis(330)).await;
        }
        let mut seen = BTreeSet::new();
        if !keys
            .iter()
            .all(|&key| key.0 != 0 && key.1 > 0 && seen.insert(key))
        {
            return Err("Проверьте состав медиатеки".into());
        }
        Ok(keys)
    }
    async fn archive(&self, number: usize, keys: &[Key]) -> Result<(), String> {
        let ids: Vec<_> = keys.iter().map(|(o, i)| format!("{o}_{i}")).collect();
        let pid = self
            .create_playlist(
                self.user_id,
                &format!("Архив · {number}"),
                "Моя музыка · Wavely",
                &ids,
            )
            .await
            .map_err(|e| e.user_message())?;
        tokio::time::sleep(Duration::from_millis(650)).await;
        let (_, audios, _) = self
            .playlist(self.user_id, pid, "", 0, 200)
            .await
            .map_err(|e| e.user_message())?;
        let saved: BTreeSet<_> = audios.iter().map(|a| (a.owner_id, a.id)).collect();
        if saved != keys.iter().copied().collect() {
            return Err(format!(
                "Состав архива №{number} не совпадает. Оригиналы сохранены"
            ));
        }
        Ok(())
    }
    async fn remove(&self, (owner, id): Key) -> Result<(), String> {
        self.delete_audio(owner, id)
            .await
            .map_err(|e| e.user_message())
    }
}
enum Action {
    Prepare,
    Archive,
    Delete(String),
}
fn confirmation(n: usize) -> String {
    format!("УДАЛИТЬ {n}")
}
async fn execute(
    store: &impl Store,
    action: Action,
    keys: Vec<Key>,
    tx: &Sender<Event>,
    delay: Duration,
) -> Result<(), String> {
    if matches!(action, Action::Prepare) {
        let _ = tx.send(Event::Prepared(store.snapshot().await?));
        return Ok(());
    }
    if keys.is_empty() {
        return Err("Нет выбранных треков".into());
    }
    match action {
        Action::Archive => {
            for (i, chunk) in keys.chunks(100).enumerate() {
                if tx
                    .send(Event::Progress(format!(
                        "Проверяем плейлист {} из {}",
                        i + 1,
                        keys.len().div_ceil(100)
                    )))
                    .is_err()
                {
                    return Ok(());
                }
                store.archive(i + 1, chunk).await?;
                tokio::time::sleep(delay).await;
            }
            let _ = tx.send(Event::Archived);
        }
        Action::Delete(input) => {
            if input != confirmation(keys.len()) {
                return Err("Подтверждение не совпадает".into());
            }
            let current: BTreeSet<_> = store.snapshot().await?.into_iter().collect();
            if !keys.iter().all(|k| current.contains(k))
                || keys.iter().collect::<BTreeSet<_>>().len() != keys.len()
            {
                return Err("Список изменился. Подготовьте его заново".into());
            }
            for (i, &key) in keys.iter().enumerate() {
                if tx
                    .send(Event::Progress(format!(
                        "Удаляем {} из {}",
                        i + 1,
                        keys.len()
                    )))
                    .is_err()
                {
                    break;
                }
                store.remove(key).await?;
                if tx.send(Event::Removed(key)).is_err() {
                    break;
                }
                tokio::time::sleep(delay).await;
            }
        }
        Action::Prepare => unreachable!(),
    }
    Ok(())
}
impl App {
    fn run_library(&mut self, action: Action) {
        let Some(session) = self.backend.session.clone() else {
            return;
        };
        if self.bulk.rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.bulk.rx = Some(rx);
        self.bulk.confirm.clear();
        self.bulk.msg = "Проверяем библиотеку VK…".into();
        let keys = self.bulk.keys.clone();
        self.bulk.task = Some(self.backend.rt.spawn(async move {
            let result = execute(
                &session.music,
                action,
                keys,
                &tx,
                Duration::from_millis(500),
            )
            .await;
            let _ = tx.send(Event::Done(result));
        }));
    }
    pub(super) fn poll_library(&mut self) {
        while let Some(event) = self.bulk.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            match event {
                Event::Prepared(keys) => {
                    self.bulk.keys = keys;
                    self.bulk.archive_ready = false;
                    self.bulk.msg = "Список загружен из VK".into();
                }
                Event::Progress(msg) => self.bulk.msg = msg,
                Event::Archived => {
                    self.bulk.archive_ready = true;
                    self.bulk.msg = "Архив проверен. Оригиналы остались в библиотеке".into();
                    self.backend.load_playlists();
                }
                Event::Removed((o, i)) => {
                    if let Some(id) = self.cat.by_key.get(&format!("{o}_{i}")) {
                        self.s.library.remove(id);
                        self.filters.dirty = true;
                    }
                    self.bulk.keys.retain(|k| *k != (o, i));
                    self.backend.tracks_total = self.backend.tracks_total.saturating_sub(1);
                    if self.bulk.keys.is_empty() {
                        self.bulk.msg = "Выбранные треки удалены".into();
                    }
                }
                Event::Done(result) => {
                    self.bulk.rx = None;
                    self.bulk.task = None;
                    if let Err(e) = result {
                        self.bulk.msg = e;
                    }
                    self.notify(self.bulk.msg.clone());
                }
            }
        }
    }
    pub(super) fn selected_library(&mut self) {
        if self.bulk.rx.is_some() {
            self.notify("Операция уже выполняется");
            return;
        }
        let keys = self
            .filters
            .selected
            .iter()
            .filter(|i| self.s.library.contains(i))
            .filter_map(|&id| self.cat.vk_audio(id))
            .map(|a| (a.owner_id, a.id))
            .collect::<Vec<_>>();
        if keys.is_empty() {
            self.notify("В выборе нет треков из вашей медиатеки");
            return;
        }
        self.bulk = Default::default();
        self.bulk.keys = keys;
        self.bulk.msg = "Выбранные треки из моей музыки".into();
        self.setting = 14;
        self.go(Page::Settings);
    }
    pub(super) fn library_settings(&mut self, u: &mut Ui) {
        heading(u, "Медиатека VK");
        if !self.bulk.msg.is_empty() {
            let r = block(u, 42.);
            fit(u, r, &self.bulk.msg, 14., false, MUTED);
        }
        if self.bulk.rx.is_some() {
            let b = block(u, 42.);
            if chip(u, b, "", "Остановить после текущего запроса", CARD, WHITE)
            {
                if let Some(task) = self.bulk.task.take() {
                    task.abort();
                }
                self.bulk.rx = None;
                self.bulk.msg = "Остановлено. Завершённые изменения сохранены".into();
                self.bulk.keys.clear();
                self.backend.load_playlists();
            }
            return;
        }
        if self.bulk.keys.is_empty() {
            let b = block(u, 42.);
            if chip(u, b, "list-music", "Подготовить все треки VK", CARD, WHITE)
            {
                self.run_library(Action::Prepare)
            }
            return;
        }
        let n = self.bulk.keys.len();
        let b = block(u, 40.);
        fit(
            u,
            b,
            &format!("{} · Выбрано треков — {n}", self.s.user.name),
            16.,
            true,
            WHITE,
        );
        if !self.bulk.archive_ready {
            let b = block(u, 40.);
            if chip(
                u,
                b,
                "copy",
                &format!("Создать архив в VK · плейлистов — {}", n.div_ceil(100)),
                CARD,
                WHITE,
            ) {
                self.run_library(Action::Archive);
                return;
            }
        }
        u.add_space(12.);
        let b = block(u, 34.);
        fit(
            u,
            b,
            "Удаление из VK необратимо. Архив создаётся отдельно.",
            14.,
            false,
            RED,
        );
        let b = block(u, 38.);
        field(
            u,
            b,
            "confirm-library",
            &mut self.bulk.confirm,
            &format!("Для удаления введите {}", confirmation(n)),
            false,
        );
        u.add_space(10.);
        let b = block(u, 42.);
        if chip(
            u,
            b.with_max_x(b.center().x - 6.),
            "",
            "Отмена",
            CARD,
            WHITE,
        ) {
            self.bulk = Default::default();
            return;
        }
        let valid = self.bulk.confirm == confirmation(n);
        if chip(
            u,
            b.with_min_x(b.center().x + 6.),
            "trash-2",
            &format!("Удалить из VK · {n}"),
            if valid { RED } else { CARD },
            if valid { BASE } else { MUTED },
        ) && valid
        {
            self.run_library(Action::Delete(self.bulk.confirm.clone()));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(std::sync::Mutex<Vec<Key>>);
    impl Store for Fake {
        async fn snapshot(&self) -> Result<Vec<Key>, String> {
            Ok(vec![(1, 1), (1, 2), (1, 3)])
        }
        async fn archive(&self, _: usize, _: &[Key]) -> Result<(), String> {
            Ok(())
        }
        async fn remove(&self, k: Key) -> Result<(), String> {
            self.0.lock().unwrap().push(k);
            Ok(())
        }
    }
    #[tokio::test]
    async fn archive_and_deletion_are_independent() {
        let f = Fake(Default::default());
        let (tx, _rx) = channel();
        let keys = vec![(1, 1), (1, 3)];
        execute(&f, Action::Archive, keys.clone(), &tx, Duration::ZERO)
            .await
            .unwrap();
        for invalid in [Action::Delete("".into()), Action::Delete(confirmation(3))] {
            assert!(
                execute(&f, invalid, keys.clone(), &tx, Duration::ZERO)
                    .await
                    .is_err()
            )
        }
        assert!(
            execute(
                &f,
                Action::Delete(confirmation(1)),
                vec![(1, 4)],
                &tx,
                Duration::ZERO
            )
            .await
            .is_err()
        );
        assert!(f.0.lock().unwrap().is_empty());
        execute(
            &f,
            Action::Delete(confirmation(2)),
            keys.clone(),
            &tx,
            Duration::ZERO,
        )
        .await
        .unwrap();
        assert_eq!(*f.0.lock().unwrap(), keys);
    }
}
