//! How the steps of the song go with the seconds and with the bars.

use crate::project::{Meter, Project};

/// The tempo along the song: straight lines between its points.
#[derive(Clone, Debug, PartialEq)]
pub struct Time {
    /// Step, bpm there, and the seconds until it.
    points: Vec<(f64, f64, f64)>,
}

impl Time {
    pub fn new(project: &Project) -> Time {
        let mut points: Vec<(f64, f64, f64)> = project.tempos.iter().map(|p| (p.step as f64, p.value as f64, 0.0)).collect();
        if points.is_empty() {
            points.push((0.0, project.tempo as f64, 0.0));
        }
        points[0].2 = points[0].0 * 15.0 / points[0].1;
        for i in 1..points.len() {
            let (a, b) = (points[i - 1], points[i]);
            points[i].2 = a.2 + between(a, Some(b), b.0 - a.0);
        }
        Time { points }
    }

    /// Always the same.
    pub fn steady(bpm: f64) -> Time {
        Time { points: vec![(0.0, bpm, 0.0)] }
    }

    /// Without asking for memory.
    pub fn become_steady(&mut self, bpm: f64) {
        self.points.truncate(1);
        self.points[0] = (0.0, bpm, 0.0);
    }

    pub fn moves(&self) -> bool {
        self.points.len() > 1
    }

    /// The point that rules a moment, and the next one.
    fn at(&self, part: impl Fn(&(f64, f64, f64)) -> bool) -> ((f64, f64, f64), Option<(f64, f64, f64)>) {
        let next = self.points.partition_point(part);
        (self.points[next.saturating_sub(1)], if next == 0 { None } else { self.points.get(next).copied() })
    }

    pub fn bpm(&self, step: f64) -> f64 {
        let (a, b) = self.at(|p| p.0 <= step);
        b.filter(|b| b.0 > a.0).map_or(a.1, |b| a.1 + (b.1 - a.1) * ((step - a.0) / (b.0 - a.0)).clamp(0.0, 1.0))
    }

    pub fn seconds(&self, step: f64) -> f64 {
        let (a, b) = self.at(|p| p.0 <= step);
        a.2 + between(a, b, step - a.0)
    }

    pub fn step(&self, seconds: f64) -> f64 {
        let (a, b) = self.at(|p| p.2 <= seconds);
        let t = seconds - a.2;
        match b {
            Some(b) if (b.1 - a.1).abs() > 1e-6 && b.0 > a.0 => {
                let slope = (b.1 - a.1) / (b.0 - a.0);
                a.0 + a.1 / slope * (t * slope / 15.0).exp_m1()
            }
            _ => a.0 + t * a.1 / 15.0,
        }
    }
}

/// Seconds from a point to `x` steps after it.
fn between(a: (f64, f64, f64), b: Option<(f64, f64, f64)>, x: f64) -> f64 {
    match b {
        Some(b) if (b.1 - a.1).abs() > 1e-6 && b.0 > a.0 => {
            let slope = (b.1 - a.1) / (b.0 - a.0);
            15.0 / slope * (x * slope / a.1).ln_1p()
        }
        _ => x * 15.0 / a.1,
    }
}

/// The bars of the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Bars(Vec<(f64, Meter, i64)>);

impl Bars {
    pub fn new(project: &Project) -> Bars {
        let mut list: Vec<(f64, Meter, i64)> = Vec::new();
        for m in &project.meters {
            let bar = list.last().map_or(0, |(from, old, bar)| bar + ((m.step as f64 - from) / old.bar() - 1e-6).ceil() as i64);
            list.push((m.step as f64, *m, bar));
        }
        if list.first().is_none_or(|m| m.0 > 0.0) {
            let first = Meter { step: 0.0, beats: 4, unit: 4 };
            let bars = list.first().map_or(0, |m| (m.0 / first.bar() - 1e-6).ceil() as i64);
            list.iter_mut().for_each(|m| m.2 += bars);
            list.insert(0, (0.0, first, 0));
        }
        Bars(list)
    }

    fn at(&self, step: f64) -> usize {
        self.0.partition_point(|m| m.0 <= step + 1e-6).saturating_sub(1)
    }

    pub fn meter(&self, step: f64) -> Meter {
        self.0[self.at(step)].1
    }

    /// Bar, beat and sixteenth, from 1.
    pub fn place(&self, step: f64) -> (i64, i64, i64) {
        let (from, meter, bar) = self.0[self.at(step)];
        let x = step - from + 1e-4;
        let inside = x.rem_euclid(meter.bar());
        (bar + (x / meter.bar()).floor() as i64 + 1, (inside / meter.beat()) as i64 + 1, (inside % meter.beat()) as i64 + 1)
    }

    /// The step where a bar starts, counting from 0.
    pub fn step(&self, bar: i64) -> f64 {
        let i = self.0.partition_point(|m| m.2 <= bar).saturating_sub(1);
        let (from, meter, first) = self.0[i];
        let to = self.0.get(i + 1).map_or(f64::INFINITY, |m| m.0);
        (from + (bar - first) as f64 * meter.bar()).min(to)
    }

    /// Where the bar of a moment starts, and where the next one does.
    pub fn around(&self, step: f64) -> (f64, f64) {
        let bar = self.place(step).0 - 1;
        (self.step(bar), self.step(bar + 1))
    }

    /// The nearest start of a bar.
    pub fn nearest(&self, step: f64) -> f64 {
        let (a, b) = self.around(step);
        if step - a < b - step { a } else { b }
    }

    /// The first beat from a moment on, and whether it starts a bar.
    pub fn beat(&self, step: f64) -> (f64, bool) {
        let i = self.at(step);
        let (from, meter, _) = self.0[i];
        let n = ((step - from) / meter.beat() - 1e-9).ceil();
        let at = from + n * meter.beat();
        match self.0.get(i + 1) {
            Some(next) if at >= next.0 - 1e-6 => (next.0, true),
            _ => (at, (n as i64).rem_euclid(meter.beats as i64) == 0),
        }
    }
}

impl Meter {
    /// In steps.
    pub fn beat(&self) -> f64 {
        16.0 / self.unit as f64
    }
    pub fn bar(&self) -> f64 {
        self.beat() * self.beats as f64
    }
}

impl Project {
    pub fn time(&self) -> Time {
        Time::new(self)
    }

    pub fn bars(&self) -> Bars {
        Bars::new(self)
    }

    /// Steps that something of so many seconds takes from a moment on.
    pub fn steps_of(&self, from: f32, seconds: f32) -> f32 {
        let time = self.time();
        (time.step(time.seconds(from as f64) + seconds as f64) - from as f64) as f32
    }
}
