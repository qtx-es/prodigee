//! The sound that goes to a plugin and comes back, with the channels it wants.

use prodigee_core::engine::{BLOCK, Signal};

pub type Pair<'a> = (&'a [f64; BLOCK], &'a [f64; BLOCK]);

pub trait Number: Copy + Default {
    fn of(x: f64) -> Self;
    fn wide(self) -> f64;
}
impl Number for f32 {
    fn of(x: f64) -> f32 {
        x as f32
    }
    fn wide(self) -> f64 {
        self as f64
    }
}
impl Number for f64 {
    fn of(x: f64) -> f64 {
        x
    }
    fn wide(self) -> f64 {
        self
    }
}

/// A row of buses. The pointers are to its own data, which does not move.
pub struct Lines<T> {
    data: Box<[[T; BLOCK]]>,
    pointers: Box<[*mut T]>,
    /// First channel and how many.
    pub buses: Vec<(usize, usize)>,
}

impl<T: Number> Lines<T> {
    pub fn new(buses: &[usize]) -> Lines<T> {
        let mut data = vec![[T::default(); BLOCK]; buses.iter().sum()].into_boxed_slice();
        let pointers = data.iter_mut().map(|c| c.as_mut_ptr()).collect();
        let mut first = 0;
        let buses = buses.iter().map(|&n| {
            first += n;
            (first - n, n)
        }).collect();
        Lines { data, pointers, buses }
    }

    /// The channels of a bus.
    pub fn bus(&mut self, bus: usize) -> *mut *mut T {
        // SAFETY: the first channel of a bus is at most the end of the list
        unsafe { self.pointers.as_mut_ptr().add(self.buses[bus].0) }
    }

    pub fn all(&mut self) -> *mut *mut T {
        self.pointers.as_mut_ptr()
    }

    pub fn channel(&self, i: usize) -> *mut T {
        self.pointers[i]
    }

    /// Each pair to its bus. One channel gets both sides together.
    pub fn fill(&mut self, pairs: &[Pair]) {
        for (b, &(first, n)) in self.buses.iter().enumerate() {
            let pair = pairs.get(b);
            for c in 0..n {
                let to = &mut self.data[first + c];
                match (pair, c) {
                    (Some((l, r)), 0) if n == 1 => to.iter_mut().zip(l.iter().zip(*r)).for_each(|(to, (l, r))| *to = T::of((l + r) * 0.5)),
                    (Some((l, _)), 0) => to.iter_mut().zip(*l).for_each(|(to, x)| *to = T::of(*x)),
                    (Some((_, r)), 1) => to.iter_mut().zip(*r).for_each(|(to, x)| *to = T::of(*x)),
                    _ => *to = [T::default(); BLOCK],
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.data.fill([T::default(); BLOCK]);
    }

    /// Each bus to its pair.
    pub fn give(&self, outs: &mut [Signal]) {
        for (b, out) in outs.iter_mut().enumerate() {
            let (first, n) = self.buses.get(b).copied().unwrap_or((0, 0));
            for (side, c) in [(&mut out.l, 0), (&mut out.r, 1)] {
                match n {
                    0 => side.fill(0.0),
                    // a plugin that breaks does not break the rest
                    _ => side.iter_mut().zip(&self.data[first + c.min(n - 1)]).for_each(|(to, x)| *to = Some(x.wide()).filter(|x| x.is_finite() && x.abs() < 1e6).unwrap_or(0.0)),
                }
            }
        }
    }
}

/// For the formats that only have a row of channels.
pub fn in_pairs(channels: usize) -> Vec<usize> {
    let mut all = vec![2; channels / 2];
    if channels % 2 == 1 {
        all.push(1);
    }
    all
}
