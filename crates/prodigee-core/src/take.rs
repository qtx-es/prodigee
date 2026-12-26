//! Recorded sound. A take never changes once it is made: clips say which part
//! of it sounds and where.

use crate::project::{Content, Project};
use std::collections::HashMap;
use std::sync::Arc;

/// Samples that each value of `peaks` covers.
pub const PEAK: usize = 256;

#[derive(Debug, PartialEq)]
pub struct Take {
    pub sr: f32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// For drawing it.
    pub peaks: Vec<f32>,
}

impl Take {
    pub fn new(sr: f32, left: Vec<f32>, right: Vec<f32>) -> Self {
        let peaks = left.chunks(PEAK).zip(right.chunks(PEAK)).map(|(l, r)| l.iter().chain(r).fold(0f32, |m, x| m.max(x.abs()))).collect();
        Take { sr, left, right, peaks }
    }

    pub fn seconds(&self) -> f32 {
        self.left.len() as f32 / self.sr
    }

    /// Between samples it follows a smooth curve through four of them.
    pub fn read(&self, seconds: f64) -> (f32, f32) {
        let at = seconds * self.sr as f64;
        if at < 0.0 || at >= self.left.len() as f64 {
            return (0.0, 0.0);
        }
        let (i, t) = (at as usize, at.fract() as f32);
        let side = |x: &[f32]| {
            let get = |i: usize| x.get(i).copied().unwrap_or(0.0);
            let (a, b, c, d) = (if i > 0 { x[i - 1] } else { 0.0 }, get(i), get(i + 1), get(i + 2));
            b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
        };
        (side(&self.left), side(&self.right))
    }
}

pub type Takes = HashMap<String, Arc<Take>>;

/// Those that some clip uses.
pub fn used<'a>(project: &'a Project, takes: &'a Takes) -> impl Iterator<Item = (&'a String, &'a Arc<Take>)> {
    takes.iter().filter(|(name, _)| {
        project.modules.iter().flat_map(|m| &m.clips).any(|c| matches!(&c.content, Content::Audio(s) if s.take == **name))
    })
}
