//! Writes FLAC: the same samples as a WAV in about half of the space.

use crate::wav::Whole;

const SIZE: usize = 4096;

/// Bits one after another, the highest first.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u64, bits: u32) {
        for part in [bits.saturating_sub(32), bits.min(32)] {
            if part == 0 {
                continue;
            }
            let value = if part == bits.min(32) { value & 0xffff_ffff } else { value >> 32 };
            self.held = self.held << part | value & ((1 << part) - 1);
            self.n += part;
            while self.n >= 8 {
                self.n -= 8;
                self.out.push((self.held >> self.n) as u8);
            }
        }
    }

    fn signed(&mut self, value: i64, bits: u32) {
        self.put(value as u64 & ((1 << bits) - 1), bits);
    }

    /// So many zeros and a one.
    fn unary(&mut self, mut n: u64) {
        while n >= 32 {
            self.put(0, 32);
            n -= 32;
        }
        self.put(1, n as u32 + 1);
    }

    fn fill(&mut self) {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
    }
}

fn crc(data: &[u8], poly: u32, bits: u32) -> u32 {
    let top = 1 << (bits - 1);
    let all = (top << 1) - 1;
    data.iter().fold(0, |crc, byte| {
        (0..8).fold(crc ^ (*byte as u32) << (bits - 8), |c, _| if c & top != 0 { (c << 1 ^ poly) & all } else { c << 1 & all })
    })
}

/// What is left of each sample after guessing it from those before it.
fn left(x: &[i64], order: usize) -> Vec<i64> {
    (order..x.len()).map(|i| match order {
        0 => x[i],
        1 => x[i] - x[i - 1],
        2 => x[i] - 2 * x[i - 1] + x[i - 2],
        3 => x[i] - 3 * x[i - 1] + 3 * x[i - 2] - x[i - 3],
        _ => x[i] - 4 * x[i - 1] + 6 * x[i - 2] - 4 * x[i - 3] + x[i - 4],
    }).collect()
}

fn folded(x: i64) -> u64 {
    (x << 1 ^ x >> 63) as u64
}

/// The parameter of Rice that suits them, and the bits that it takes.
fn rice(x: &[i64]) -> (u32, u64) {
    let sum: u64 = x.iter().map(|x| folded(*x)).sum();
    let mean = sum / x.len().max(1) as u64;
    let near = 63 - (mean | 1).leading_zeros();
    (near.saturating_sub(1)..=(near + 1).min(30)).map(|k| (k, x.iter().map(|x| (folded(*x) >> k) + 1 + k as u64).sum())).min_by_key(|r| r.1).expect("there are some")
}

/// One channel of a frame as it takes the least.
struct Channel<'a> {
    x: &'a [i64],
    bits: u32,
    order: usize,
    rest: Vec<i64>,
    /// How many times it is halved, and the parameter of each part.
    halves: u32,
    params: Vec<u32>,
    cost: u64,
}

impl<'a> Channel<'a> {
    fn new(x: &'a [i64], bits: u32) -> Self {
        let size = |x: &[i64]| x.iter().map(|x| x.unsigned_abs()).sum::<u64>();
        let (order, rest) = (0..=4.min(x.len() - 1)).map(|o| (o, left(x, o))).min_by_key(|(_, r)| size(r)).expect("the first one");
        let most = if x.len() == SIZE { 6 } else { 0 };
        let (halves, params, cost) = (0..=most).map(|halves| {
            let part = x.len() >> halves;
            let parts: Vec<_> = (0..1 << halves).map(|i| rice(&rest[(i * part).saturating_sub(order)..(i + 1) * part - order])).collect();
            let cost = parts.iter().map(|p| p.1 + 5).sum::<u64>();
            (halves, parts.into_iter().map(|p| p.0).collect::<Vec<_>>(), cost)
        }).min_by_key(|p| p.2).expect("one at least");
        Channel { x, bits, order, rest, halves, params, cost }
    }

    fn write(&self, out: &mut Bits) {
        if self.x.iter().all(|x| *x == self.x[0]) {
            out.put(0, 8);
            return out.signed(self.x[0], self.bits);
        }
        if self.cost > self.x.len() as u64 * self.bits as u64 {
            // noise does not get smaller
            out.put(1 << 1, 8);
            return self.x.iter().for_each(|x| out.signed(*x, self.bits));
        }
        out.put((8 + self.order as u64) << 1, 8);
        self.x[..self.order].iter().for_each(|x| out.signed(*x, self.bits));
        out.put(1, 2);
        out.put(self.halves as u64, 4);
        let part = self.x.len() >> self.halves;
        for (i, k) in self.params.iter().enumerate() {
            out.put(*k as u64, 5);
            for x in &self.rest[(i * part).saturating_sub(self.order)..(i + 1) * part - self.order] {
                let x = folded(*x);
                out.unary(x >> k);
                out.put(x & ((1 << k) - 1), *k);
            }
        }
    }
}

/// Stereo, of 16 or 24 bits.
pub fn write<T: Copy + Into<f64>>(sr: u32, left: &[T], right: &[T], deep: bool) -> Vec<u8> {
    let bits = if deep { 24 } else { 16 };
    let mut whole = Whole::new(bits);
    let [mut l, mut r] = [Vec::with_capacity(left.len()), Vec::with_capacity(left.len())];
    for (a, b) in left.iter().zip(right) {
        l.push(whole.of((*a).into()) as i64);
        r.push(whole.of((*b).into()) as i64);
    }
    let mut head = Bits { out: b"fLaC".to_vec(), ..Default::default() };
    head.put(1 << 31 | 34, 32);
    (0..2).for_each(|_| head.put(SIZE as u64, 16));
    (0..2).for_each(|_| head.put(0, 24));
    head.put(sr as u64, 20);
    head.put(1, 3);
    head.put(bits as u64 - 1, 5);
    head.put(l.len() as u64, 36);
    // without the sum of the samples, which is allowed
    (0..4).for_each(|_| head.put(0, 32));
    let mut out = head.out;
    for (n, (l, r)) in l.chunks(SIZE).zip(r.chunks(SIZE)).enumerate() {
        let mid: Vec<i64> = l.iter().zip(r).map(|(l, r)| (l + r) >> 1).collect();
        let side: Vec<i64> = l.iter().zip(r).map(|(l, r)| l - r).collect();
        let [a, b, m, s] = [Channel::new(l, bits), Channel::new(r, bits), Channel::new(&mid, bits), Channel::new(&side, bits + 1)];
        let (kind, one, two) = [(1u64, &a, &b), (8, &a, &s), (9, &s, &b), (10, &m, &s)].into_iter().min_by_key(|c| c.1.cost + c.2.cost).expect("four");
        let mut frame = Bits::default();
        frame.put(0xfff8, 16);
        frame.put(if l.len() == SIZE { 0b1100 } else { 0b0111 }, 4);
        frame.put(0, 4);
        frame.put(kind, 4);
        frame.put(if deep { 6 } else { 4 }, 3);
        frame.put(0, 1);
        // the number of the frame as UTF-8 does it, also over what it allows
        let n = n as u64;
        if n < 0x80 {
            frame.put(n, 8);
        } else {
            let more = (1..6).find(|k| n < 1 << (6 * k + 6 - k)).unwrap_or(6);
            frame.put((0xff00 >> (more + 1)) & 0xff | n >> (6 * more), 8);
            (0..more).rev().for_each(|k| frame.put(0x80 | n >> (6 * k) & 0x3f, 8));
        }
        if l.len() != SIZE {
            frame.put(l.len() as u64 - 1, 16);
        }
        let check = crc(&frame.out, 0x07, 8);
        frame.put(check as u64, 8);
        one.write(&mut frame);
        two.write(&mut frame);
        frame.fill();
        let check = crc(&frame.out, 0x8005, 16);
        frame.put(check as u64, 16);
        out.extend(frame.out);
    }
    out
}
