//! Timelines use seconds and grapheme boundaries. A rendering frame is never a clock.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use unicode_segmentation::UnicodeSegmentation;
#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Cue {
    pub text: String,
    pub start: Option<f32>,
    pub end: Option<f32>,
    /// Exact word/syllable anchors, indexed by grapheme (including spaces).
    pub anchors: BTreeMap<usize, f32>,
}
#[derive(Default)]
pub struct LyricsEngine {
    pub lines: Vec<Line>,
    pub timed: bool,
    pub approximate: bool,
}
pub struct Line {
    pub text: String,
    pub start: f32,
    pub end: f32,
    line_only: bool,
    pub editable: bool,
    stops: Vec<f32>,
    words: Vec<usize>,
}
fn weights(text: &str) -> Vec<f32> {
    let g: Vec<_> = text.graphemes(true).collect();
    let mut vowels = 0;
    g.iter()
        .enumerate()
        .map(|(i, &s)| {
            let ch = s.chars().next().unwrap().to_lowercase().next().unwrap();
            if ch.is_whitespace() {
                vowels = 0;
                return 0.62;
            }
            if !ch.is_alphanumeric() {
                return if ".!?…".contains(ch) { 2.8 } else { 1.7 };
            }
            let vowel = "аеёиоуыэюяaeiouy".contains(ch);
            if vowel {
                vowels += 1
            }
            let tail = g
                .get(i + 1)
                .is_none_or(|t| !t.starts_with(char::is_alphanumeric));
            let repeat = i > 0 && g[i - 1] == s;
            (if vowel { 1.65 } else { 0.78 })
                * (if repeat { 1.55 } else { 1. })
                * (if tail { 1.28 } else { 1. })
                / (1. + vowels as f32 * 0.035)
        })
        .collect()
}
/// Interpolate only inside intervals bounded by supplied anchors.
fn distribute(w: &[f32], marks: &BTreeMap<usize, f32>) -> Vec<f32> {
    let mut out = vec![0.; w.len() + 1];
    let mut last = 0;
    for (&i, &ts) in marks {
        if i > w.len() || !ts.is_finite() || ts < out[last] {
            continue;
        }
        if i > last {
            let factor = (ts - out[last]) / w[last..i].iter().sum::<f32>().max(0.001);
            for j in last..i {
                out[j + 1] = (out[j] + factor * w[j]).min(ts)
            }
        }
        out[i] = ts;
        last = i;
    }
    out[last..].fill(marks.get(&last).copied().unwrap_or(0.));
    out
}
impl LyricsEngine {
    pub fn build(
        cues: Vec<Cue>,
        duration: f32,
        estimate: bool,
        manual: Option<&BTreeMap<usize, f32>>,
    ) -> Self {
        let mut rows = vec![];
        let mut widths = vec![];
        for c in cues {
            if c.text.trim().is_empty() {
                if let Some(x) = widths.last_mut() {
                    *x += 9.
                }
                continue;
            }
            let w = weights(&c.text);
            widths.push(3. + w.iter().sum::<f32>().powf(0.95));
            rows.push((c, w));
        }
        let n = rows.len();
        if n == 0 {
            return Self::default();
        }
        let plain = rows.iter().all(|(c, _)| c.start.is_none());
        let timed = duration > 0. && (!plain || estimate);
        let mut marks = BTreeMap::from([(0, (duration * 0.035).min(5.)), (n, duration * 0.965)]);
        for (i, (c, _)) in rows.iter().enumerate() {
            if let Some(&v) = c.start.as_ref().or_else(|| manual?.get(&i)) {
                marks.insert(i, v.clamp(0., duration.max(0.)));
            }
        }
        if !plain {
            marks.insert(n, duration);
        }
        let times = distribute(&widths, &marks);
        let mut approximate = false;
        let mut lines = vec![];
        for (i, (c, w)) in rows.into_iter().enumerate() {
            let start = times[i];
            let limit = times[i + 1];
            let normal = (w.iter().sum::<f32>() * 0.32 + 1.6).max(3.);
            let mut anchors = c.anchors;
            let last = anchors.values().copied().fold(start, f32::max);
            let end = c
                .end
                .or_else(|| anchors.get(&w.len()).copied())
                .unwrap_or_else(|| {
                    if limit - start > normal * 1.6 {
                        (start + normal).max(last + 0.5)
                    } else {
                        limit
                    }
                })
                .clamp(start, limit);
            approximate |= anchors.is_empty() && estimate;
            let line_only = anchors.is_empty() && !estimate;
            anchors.retain(|_, t| *t >= start && *t <= end);
            anchors.insert(0, start);
            anchors.insert(w.len(), end);
            let mut words = vec![0];
            for (j, s) in c.text.graphemes(true).enumerate() {
                if s.trim().is_empty() {
                    words.push(j + 1)
                }
            }
            words.push(w.len());
            lines.push(Line {
                text: c.text,
                start,
                end,
                line_only,
                editable: c.start.is_none(),
                stops: distribute(&w, &anchors),
                words,
            });
        }
        Self {
            lines,
            timed,
            approximate,
        }
    }
    pub fn at(&self, t: f32) -> usize {
        self.lines
            .partition_point(|l| l.start <= t)
            .saturating_sub(1)
    }
}
impl Line {
    /// Fractional grapheme position. The caller maps this onto shaped advances.
    pub fn cursor(&self, t: f32, mode: usize, smooth: bool) -> f32 {
        if t < self.start {
            return 0.;
        }
        let n = self.stops.len() - 1;
        if self.line_only || t >= self.end || mode == 3 {
            return n as f32;
        }
        let i = self
            .stops
            .partition_point(|&v| v <= t)
            .saturating_sub(1)
            .min(n - 1);
        let (a, b) = if mode == 2 {
            let j = self.words.partition_point(|&v| v <= i);
            (self.words[j - 1], self.words[j])
        } else {
            (i, i + 1)
        };
        let f = ((t - self.stops[a]) / (self.stops[b] - self.stops[a]).max(0.001)).clamp(0., 1.);
        a as f32
            + if smooth {
                (b - a) as f32 * f * (0.78 + 0.22 * f * (3. - 2. * f))
            } else {
                0.
            }
    }
}
fn timestamp(s: &str) -> Option<f32> {
    if let Some(ms) = s.strip_suffix("ms") {
        return Some(ms.parse::<f32>().ok()? / 1000.);
    }
    s.trim_end_matches('s')
        .split(':')
        .try_fold(0f32, |a, x| Some(a * 60. + x.parse::<f32>().ok()?))
        .filter(|n| n.is_finite())
}
pub fn parse(input: &str) -> Vec<Cue> {
    let s = input.trim();
    if s.starts_with('<')
        && let Ok(doc) = roxmltree::Document::parse(s)
    {
        return doc
            .descendants()
            .filter(|n| n.has_tag_name("p"))
            .map(|p| {
                let mut c = Cue {
                    start: p.attribute("begin").and_then(timestamp),
                    end: p.attribute("end").and_then(timestamp),
                    ..Default::default()
                };
                for t in p.descendants().filter(|t| t.is_text()) {
                    let parent = t.parent_element().unwrap();
                    if parent != p
                        && let Some(ts) = parent.attribute("begin").and_then(timestamp)
                    {
                        c.anchors.insert(c.text.graphemes(true).count(), ts);
                        c.start.get_or_insert(ts);
                    }
                    c.text.push_str(t.text().unwrap_or(""));
                    if parent != p
                        && let Some(ts) = parent.attribute("end").and_then(timestamp)
                    {
                        c.anchors.insert(c.text.graphemes(true).count(), ts);
                    }
                }
                c
            })
            .collect();
    }
    if let Ok(v) = serde_json::from_str::<Vec<Cue>>(s) {
        return v;
    }
    let mut cues = vec![];
    for mut line in s.lines() {
        let mut starts = vec![];
        while let Some((tag, rest)) = line.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(t) = timestamp(tag) {
                starts.push(Some(t))
            }
            line = rest;
        }
        if starts.is_empty() {
            starts.push(None)
        }
        for start in starts {
            let mut c = Cue {
                start,
                ..Default::default()
            };
            let mut rest = line;
            while let Some((a, b)) = rest.split_once('<')
                && let Some((tag, tail)) = b.split_once('>')
                && let Some(t) = timestamp(tag)
            {
                c.text.push_str(a);
                c.anchors.insert(c.text.graphemes(true).count(), t);
                c.start.get_or_insert(t);
                rest = tail;
            }
            c.text.push_str(rest);
            cues.push(c);
        }
    }
    if cues.iter().all(|c| c.start.is_some()) {
        cues.sort_by(|a, b| a.start.unwrap().total_cmp(&b.start.unwrap()))
    }
    cues
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enhanced_pause_and_seek() {
        let e = LyricsEngine::build(
            parse("[00:01.00]A<00:03.00>я́<00:04.00>\n[00:05]Hi"),
            8.,
            true,
            None,
        );
        let l = &e.lines[0];
        assert_eq!(l.cursor(2., 1, true), 0.5);
        assert_eq!(l.cursor(3.5, 1, true), 1.5);
        assert_eq!(e.at(6.), 1);
        assert_eq!(e.at(2.), 0);
        assert_eq!(l.cursor(2., 1, true), 0.5);
    }
    #[test]
    fn weighted_and_static() {
        let e = LyricsEngine::build(
            parse("[00:01]Я бесконечность\n[00:08]Да\n[00:30]Свет"),
            34.,
            true,
            None,
        );
        assert!(e.lines[0].cursor(3., 1, true) > 2.);
        assert!(e.lines[1].end < 15.);
        for (d, on) in [(0., true), (200., false)] {
            assert!(!LyricsEngine::build(parse("Привет"), d, on, None).timed);
        }
        let e = LyricsEngine::build(
            parse("Небо\n\nЗвёзды\nРека"),
            20.,
            true,
            Some(&BTreeMap::from([(1, 8.)])),
        );
        assert!(e.approximate);
        assert_eq!(e.lines[1].start, 8.);
    }
    #[test]
    fn xml() {
        let e = LyricsEngine::build(
            parse(r#"<tt><p begin="1s" end="4s">Ты <span begin="2500ms">и я</span></p></tt>"#),
            6.,
            true,
            None,
        );
        assert_eq!(e.lines[0].cursor(2.5, 1, true), 3.);
    }
}
