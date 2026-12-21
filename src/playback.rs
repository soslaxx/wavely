use crate::model::{COUNT, Catalog};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::time::Instant;
#[derive(Clone, Serialize, Deserialize)]
pub struct Queue {
    pub ids: Vec<usize>,
    pub index: usize,
    pub source: String,
    pub original: Option<Vec<usize>>,
}
impl Queue {
    pub fn advance(&mut self) -> Option<usize> {
        let next = self.index.checked_add(1)?;
        let id = *self.ids.get(next)?;
        self.index = next;
        Some(id)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PlaybackState {
    pub queue: Queue,
    pub pos: f32,
    pub volume: f32,
    pub muted: bool,
    pub repeat: u8,
    #[serde(skip)]
    pub playing: bool,
    #[serde(skip)]
    pub loading: bool,
    #[serde(skip)]
    pub error: Option<String>,
    #[serde(skip)]
    pub duration: f32,
}
impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            queue: Queue {
                ids: (0..COUNT).collect(),
                index: 0,
                source: "Мои треки".into(),
                original: None,
            },
            pos: 166.,
            volume: 0.72,
            muted: false,
            repeat: 0,
            playing: false,
            loading: false,
            error: None,
            duration: 0.,
        }
    }
}
impl PlaybackState {
    /// Neutral empty state used before real VK data is loaded.
    pub fn empty() -> Self {
        Self {
            queue: Queue {
                ids: vec![0],
                index: 0,
                source: "Мои треки".into(),
                original: None,
            },
            pos: 0.,
            volume: 0.72,
            muted: false,
            repeat: 0,
            playing: false,
            loading: false,
            error: None,
            duration: 0.,
        }
    }
    pub fn id(&self) -> usize {
        if self.queue.ids.is_empty() {
            return 0;
        }
        let index = self.queue.index.min(self.queue.ids.len() - 1);
        self.queue.ids[index]
    }
    pub fn shuffle(&mut self) {
        let id = self.id();
        let q = &mut self.queue;
        if let Some(v) = q.original.take() {
            q.ids = v;
            q.index = q.ids.iter().position(|&x| x == id).unwrap_or(0);
        } else {
            q.original = Some(q.ids.clone());
            q.ids.swap(0, q.index);
            q.index = 0;
            q.ids[1..].shuffle(&mut rand::rng());
        }
    }
    pub fn enqueue(&mut self, id: usize, next: bool) {
        let q = &mut self.queue;
        let at = if next { q.index + 1 } else { q.ids.len() };
        q.ids.insert(at, id);
        q.original = None;
    }
    pub fn remove(&mut self, at: usize) {
        let q = &mut self.queue;
        if at != q.index && at < q.ids.len() {
            q.ids.remove(at);
            if at < q.index {
                q.index -= 1
            }
            q.original = None
        }
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        let q = &mut self.queue;
        if from < q.ids.len() && to < q.ids.len() {
            let id = q.ids.remove(from);
            q.ids.insert(to, id);
            q.original = None;
            q.index = if q.index == from {
                to
            } else if from < q.index && to >= q.index {
                q.index - 1
            } else if from > q.index && to <= q.index {
                q.index + 1
            } else {
                q.index
            };
        }
    }
}
pub trait PlaybackService {
    fn update(&mut self, p: &mut PlaybackState, cat: &Catalog, auto: bool);
    fn seek(&mut self, p: &mut PlaybackState, at: f32);
    fn step(&mut self, p: &mut PlaybackState, next: bool);
    fn toggle(&mut self, p: &mut PlaybackState);
}
pub struct MockPlaybackService {
    anchor: Instant,
    start: f32,
}
impl Default for MockPlaybackService {
    fn default() -> Self {
        Self {
            anchor: Instant::now(),
            start: 0.,
        }
    }
}
impl PlaybackService for MockPlaybackService {
    fn update(&mut self, p: &mut PlaybackState, cat: &Catalog, auto: bool) {
        if !p.playing {
            return;
        }
        let mut elapsed = self.start + self.anchor.elapsed().as_secs_f32();
        let mut changed = false;
        while elapsed >= cat.tracks[p.id()].length as f32 {
            let d = cat.tracks[p.id()].length as f32;
            elapsed -= d;
            changed = true;
            if p.repeat == 2 {
                elapsed %= d;
                break;
            }
            if p.queue.index + 1 < p.queue.ids.len() {
                p.queue.index += 1
            } else if p.repeat == 1 {
                p.queue.index = 0
            } else if auto {
                let id = (p.id() + 1) % COUNT;
                p.enqueue(id, false);
                p.queue.index += 1;
            } else {
                p.playing = false;
                elapsed = 0.;
                break;
            }
        }
        if changed {
            self.seek(p, elapsed)
        } else {
            p.pos = elapsed
        }
    }
    fn seek(&mut self, p: &mut PlaybackState, at: f32) {
        p.pos = at.max(0.);
        self.start = p.pos;
        self.anchor = Instant::now();
    }
    fn step(&mut self, p: &mut PlaybackState, next: bool) {
        let q = &mut p.queue;
        let n = q.ids.len();
        q.index = (q.index + if next { 1 } else { n - 1 }) % n;
        self.seek(p, 0.);
        p.playing = true;
    }
    fn toggle(&mut self, p: &mut PlaybackState) {
        self.seek(p, p.pos);
        p.playing = !p.playing;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions() {
        let mut p = PlaybackState::default();
        let mut s = MockPlaybackService::default();
        let c = Catalog::new();
        s.toggle(&mut p);
        s.seek(&mut p, 257.);
        s.update(&mut p, &c, false);
        assert_eq!(p.id(), 1);
        assert!((2.0..2.5).contains(&p.pos));
        p.repeat = 2;
        s.seek(&mut p, 400.);
        s.update(&mut p, &c, false);
        assert_eq!(p.id(), 1);
        p.repeat = 1;
        p.queue.index = COUNT - 1;
        s.seek(&mut p, 320.);
        s.update(&mut p, &c, false);
        assert_eq!(p.id(), 0);
    }
    #[test]
    fn reorder_current() {
        let mut p = PlaybackState::default();
        p.reorder(0, 8);
        p.remove(3);
        assert_eq!(p.id(), 0);
        p.shuffle();
        assert_eq!(p.id(), 0);
        p.shuffle();
        assert_eq!(p.queue.index, 7);
        p.enqueue(55, true);
        assert_eq!(p.queue.ids[8], 55);
    }
}
