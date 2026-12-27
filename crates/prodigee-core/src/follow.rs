//! Follows the MIDI clock of another machine.

use rtrb::Consumer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beat {
    /// 24 for each quarter note.
    Tick,
    Start,
    Continue,
    Stop,
    /// Where the song goes on from, in steps.
    Place(u16),
}

impl Beat {
    /// What a MIDI message says of it.
    pub fn of(message: &[u8]) -> Option<Beat> {
        match message {
            [0xf8, ..] => Some(Beat::Tick),
            [0xfa, ..] => Some(Beat::Start),
            [0xfb, ..] => Some(Beat::Continue),
            [0xfc, ..] => Some(Beat::Stop),
            [0xf2, a, b, ..] => Some(Beat::Place((*a as u16 & 127) | (*b as u16 & 127) << 7)),
            _ => None,
        }
    }
}

/// When it arrived, in the seconds of `live::now`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    pub at: f64,
    pub beat: Beat,
}

/// Steps between two ticks.
const TICK: f64 = 1.0 / 6.0;
/// Ticks that it remembers: four beats.
const MEMORY: u32 = 96;
/// Seconds without a tick after which the clock is gone.
const GONE: f64 = 0.5;

/// Finds the tempo and the place under the jitter of the ticks: a line through
/// all of the last ones, not the last one alone.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    /// When the last tick should have been, and seconds between two.
    last: f64,
    period: f64,
    /// When it really was.
    heard: f64,
    seen: u32,
    /// Ticks in a row that were nowhere near.
    off: u32,
    running: bool,
    /// The step of the next tick.
    next: f64,
    /// The step of the last one, and that of the first since it started.
    pub place: f64,
    pub from: f64,
    /// Times that it started or jumped.
    pub starts: u32,
    jump: bool,
}

impl Clock {
    pub fn hear(&mut self, pulse: Pulse) {
        match pulse.beat {
            // the tick after it is the first of the song
            Beat::Start => (self.running, self.jump, self.next) = (true, true, 0.0),
            Beat::Continue => (self.running, self.jump) = (true, true),
            Beat::Stop => self.running = false,
            Beat::Place(step) => (self.jump, self.next) = (true, step as f64),
            Beat::Tick => self.tick(pulse.at),
        }
    }

    fn tick(&mut self, at: f64) {
        let gap = at - self.heard;
        self.heard = at;
        if self.seen == 0 || gap > GONE {
            (self.seen, self.last) = (1, at);
        } else if self.seen == 1 {
            (self.seen, self.last, self.period, self.off) = (2, at, gap.max(1e-3), 0);
        } else {
            let error = at - self.last - self.period;
            self.last += self.period;
            if error.abs() > 0.5 * self.period {
                self.off += 1;
                if self.off > 2 {
                    // another tempo: it starts to learn again
                    (self.seen, self.last) = (1, at);
                }
            } else {
                self.off = 0;
                let n = self.seen as f64;
                let all = (n + 1.0) * (n + 2.0);
                self.last += error * 2.0 * (2.0 * n + 1.0) / all;
                self.period = (self.period + error * 6.0 / all).max(1e-3);
                self.seen = (self.seen + 1).min(MEMORY);
            }
        }
        if self.running {
            self.place = self.next;
            self.next += TICK;
            if std::mem::take(&mut self.jump) {
                self.from = self.place;
                self.starts += 1;
            }
        }
    }

    /// The song runs in the other machine, and its first tick was heard.
    pub fn runs(&self, now: f64) -> bool {
        self.running && !self.jump && now - self.heard < GONE && self.known()
    }

    /// With two ticks there is a tempo. It is kept while it learns another.
    pub fn known(&self) -> bool {
        self.period > 0.0
    }

    pub fn bpm(&self) -> f64 {
        60.0 / (24.0 * self.period)
    }

    /// Where the song of the other is at a moment, also one that has not come.
    pub fn step(&self, at: f64) -> f64 {
        self.place + (at - self.last) / self.period * TICK
    }
}

/// The song of the other machine, as the engine follows it.
pub struct Follow {
    pub pulses: Consumer<Pulse>,
    pub clock: Clock,
    /// The start of the engine in the seconds of the pulses, and how late what
    /// it makes is heard.
    base: Option<f64>,
    late: f64,
    /// Which start it is playing, and the steps since it.
    start: u32,
    gone: f64,
    pub playing: bool,
    /// The person stopped it here: it waits for another start.
    pub held: bool,
    /// The tempo that is told to the modules, which changes only when it does.
    pub told: f64,
}

/// What the engine has to do before a block.
#[derive(Debug, PartialEq)]
pub enum Turn {
    Nothing,
    /// Play from there.
    Play(f64),
    Jump(f64),
    Stop,
}

/// Seconds that it can be wrong and still go little by little to its place.
const NEAR: f64 = 0.5;

impl Follow {
    pub fn new(pulses: Consumer<Pulse>) -> Follow {
        Follow { pulses, clock: Clock::default(), base: None, late: 0.0, start: 0, gone: 0.0, playing: false, held: false, told: 0.0 }
    }

    /// The sound card asks for more at `now`, and `made` seconds were made.
    pub fn wake(&mut self, now: f64, made: f64, late: f64) {
        self.late = late;
        let base = now - made;
        self.base = Some(match self.base {
            // it is never early, and when it is late the others say so. If it was
            // stopped for a while, it goes there little by little
            Some(old) if base > old => old + (base - old) * 0.01,
            _ => base,
        });
    }

    fn at(&self, made: f64, latency: f64) -> f64 {
        self.base.unwrap_or(0.0) + made + self.late + latency
    }

    pub fn attend(&mut self, made: f64, latency: f64) -> Turn {
        while let Ok(pulse) = self.pulses.pop() {
            self.clock.hear(pulse);
        }
        let Some(base) = self.base else { return Turn::Nothing };
        if self.clock.known() {
            let bpm = self.clock.bpm();
            if (bpm - self.told).abs() > 0.08 {
                self.told = ((bpm * 10.0).round() / 10.0).clamp(20.0, 400.0);
            }
        }
        if !self.clock.runs(base + made) {
            return if std::mem::take(&mut self.playing) { Turn::Stop } else { Turn::Nothing };
        }
        let again = self.clock.starts != self.start;
        self.start = self.clock.starts;
        if self.held && !again {
            return Turn::Nothing;
        }
        self.held = false;
        let step = self.clock.step(self.at(made, latency));
        let near = NEAR / self.clock.period * TICK;
        if again || !self.playing {
            // what it lost while it knew that it had started is made up for
            // later: the first notes are never skipped
            let from = if again && step - self.clock.from < near { self.clock.from } else { step.max(0.0) };
            self.gone = from - self.clock.from;
            return if std::mem::replace(&mut self.playing, true) { Turn::Jump(from) } else { Turn::Play(from) };
        }
        if (step - self.clock.from - self.gone).abs() > near {
            self.gone = step - self.clock.from;
            return Turn::Jump(step.max(0.0));
        }
        Turn::Nothing
    }

    /// Steps for each sample of the next block, which takes it to its place.
    pub fn advance(&mut self, made: f64, latency: f64, sr: f64, samples: usize) -> f64 {
        let pace = TICK / self.clock.period;
        let error = (self.clock.step(self.at(made, latency)) - self.clock.from - self.gone) / pace;
        let per_sample = pace * (1.0 + (error * 4.0).clamp(-0.3, 0.3)) / sr;
        self.gone += per_sample * samples as f64;
        per_sample
    }

    /// Seconds that it is behind the other machine.
    pub fn error(&self, made: f64, latency: f64) -> f64 {
        (self.clock.step(self.at(made, latency)) - self.clock.from - self.gone) * self.clock.period / TICK
    }
}
