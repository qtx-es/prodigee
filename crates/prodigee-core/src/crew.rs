//! Threads that help the one of the audio, so that a large song uses several
//! cores. Nobody waits for them: the thread of the audio works as one more, and
//! if they arrive late it does everything itself. No locks, and no memory is
//! asked for once it is made.
//!
//! In each round there are `n` jobs, numbered. One can be done when those that
//! it needs are, and the same jobs in any order give the same result.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, fence};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The most jobs that there can be in a round.
pub const MOST: usize = 1024;

/// How long a helper looks for work before it goes to sleep. The blocks that a
/// sound card asks for come one right after another.
const PATIENCE: Duration = Duration::from_micros(150);

/// Which jobs have to wait for which.
#[derive(Default)]
pub struct Needs {
    /// How many each one waits for.
    waits: Vec<u32>,
    /// Those that wait for each one.
    then: Vec<Vec<u32>>,
}

impl Needs {
    /// `pairs`: the second one waits for the first, which has a lower number, so
    /// that there is always one that can be done.
    pub fn new(n: usize, pairs: impl Iterator<Item = (usize, usize)>) -> Needs {
        let mut needs = Needs { waits: vec![0; n], then: vec![Vec::new(); n] };
        for (first, second) in pairs {
            assert!(first < second && second < n);
            if !needs.then[first].contains(&(second as u32)) {
                needs.then[first].push(second as u32);
                needs.waits[second] += 1;
            }
        }
        needs
    }
}

/// What a round does, for the threads that only have a pointer to it.
struct Round<'a> {
    work: &'a (dyn Fn(usize) + Sync),
    needs: &'a Needs,
}

struct Shared {
    /// The round, and the first place of the queue that nobody took. The number
    /// of the round keeps one that comes late from taking what is not its.
    head: AtomicU64,
    tail: AtomicUsize,
    /// The round and the job, plus one, of each place of the queue.
    queue: Vec<AtomicU64>,
    /// How many each job still waits for.
    left: Vec<AtomicU32>,
    done: AtomicUsize,
    round: AtomicPtr<Round<'static>>,
    over: AtomicBool,
    broken: AtomicBool,
    trouble: Mutex<Option<Box<dyn Any + Send>>>,
}

struct Helper {
    asleep: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

pub struct Crew {
    shared: Arc<Shared>,
    helpers: Vec<Helper>,
    number: u32,
}

impl Shared {
    fn put(&self, number: u64, job: usize) {
        let place = self.tail.fetch_add(1, Relaxed);
        self.queue[place].store(number << 32 | (job as u64 + 1), Release);
    }

    fn take(&self) -> Option<usize> {
        loop {
            let head = self.head.load(Acquire);
            let slot = self.queue.get(head as u32 as usize)?.load(Acquire);
            if slot >> 32 != head >> 32 || slot as u32 == 0 {
                return None;
            }
            // while a round lasts its head only goes up, and its number is never
            // used again: if it is still there, the slot was read in this round
            if self.head.compare_exchange_weak(head, head + 1, AcqRel, Relaxed).is_ok() {
                return Some(slot as u32 as usize - 1);
            }
        }
    }

    /// Does a job that `take` gave.
    fn work(&self, job: usize) {
        // SAFETY: the round is there until all of its jobs are done, and this
        // one is not yet.
        let round = unsafe { &*self.round.load(Acquire) };
        if let Err(trouble) = catch_unwind(AssertUnwindSafe(|| (round.work)(job))) {
            if let Ok(mut place) = self.trouble.lock() {
                *place = Some(trouble);
            }
            self.broken.store(true, Release);
        }
        let number = self.head.load(Relaxed) >> 32;
        for &next in &round.needs.then[job] {
            if self.left[next as usize].fetch_sub(1, AcqRel) == 1 {
                self.put(number, next as usize);
            }
        }
        self.done.fetch_add(1, Release);
    }

    fn help(&self, asleep: &AtomicBool) {
        let mut since = Instant::now();
        while !self.over.load(Relaxed) {
            if let Some(job) = self.take() {
                self.work(job);
                since = Instant::now();
                continue;
            }
            for _ in 0..32 {
                std::hint::spin_loop();
            }
            if since.elapsed() > PATIENCE {
                asleep.store(true, SeqCst);
                fence(SeqCst);
                // what came meanwhile did not see it asleep
                if let Some(job) = self.take() {
                    asleep.store(false, SeqCst);
                    self.work(job);
                } else {
                    while asleep.load(SeqCst) && !self.over.load(SeqCst) {
                        std::thread::park();
                    }
                }
                since = Instant::now();
            }
        }
    }
}

impl Crew {
    /// `helpers` threads besides the one that calls `run`.
    pub fn new(helpers: usize) -> Crew {
        Crew::with(helpers, || {})
    }

    /// Each one calls `first` when it starts, to say how it wants to be treated.
    pub fn with(helpers: usize, first: impl Fn() + Send + Clone + 'static) -> Crew {
        let shared = Arc::new(Shared {
            head: AtomicU64::new(0),
            tail: AtomicUsize::new(0),
            queue: (0..MOST).map(|_| AtomicU64::new(0)).collect(),
            left: (0..MOST).map(|_| AtomicU32::new(0)).collect(),
            done: AtomicUsize::new(0),
            round: AtomicPtr::new(std::ptr::null_mut()),
            over: AtomicBool::new(false),
            broken: AtomicBool::new(false),
            trouble: Mutex::new(None),
        });
        let helpers = (0..helpers).filter_map(|i| {
            let (asleep, shared) = (Arc::new(AtomicBool::new(false)), shared.clone());
            let (its, first) = (asleep.clone(), first.clone());
            let thread = std::thread::Builder::new().name(format!("audio {}", i + 2)).spawn(move || {
                first();
                shared.help(&its)
            }).ok()?;
            Some(Helper { asleep, thread })
        }).collect();
        Crew { shared, helpers, number: 0 }
    }

    /// As many as this computer can give without being only for this.
    pub fn of_this_computer(first: impl Fn() + Send + Clone + 'static) -> Crew {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        Crew::with((cores / 2).saturating_sub(1).min(3), first)
    }

    pub fn helpers(&self) -> usize {
        self.helpers.len()
    }

    /// Does all of the jobs, each one after those that it needs, and comes back
    /// when they are done.
    pub fn run(&mut self, needs: &Needs, work: &(dyn Fn(usize) + Sync)) {
        let n = needs.waits.len();
        if self.helpers.is_empty() || n > MOST {
            return (0..n).for_each(work);
        }
        let s = &*self.shared;
        // 0 is what the queue has at first
        self.number = self.number.checked_add(1).unwrap_or(1);
        let number = self.number as u64;
        let round = Round { work, needs };
        for (left, waits) in s.left.iter().zip(&needs.waits) {
            left.store(*waits, Relaxed);
        }
        s.tail.store(0, Relaxed);
        s.done.store(0, Relaxed);
        s.round.store((&raw const round).cast_mut().cast(), Relaxed);
        // from here on the helpers can take
        s.head.store(number << 32, Release);
        for (job, _) in needs.waits.iter().enumerate().filter(|(_, w)| **w == 0) {
            s.put(number, job);
        }
        fence(SeqCst);
        for h in &self.helpers {
            if h.asleep.load(Relaxed) && h.asleep.swap(false, SeqCst) {
                h.thread.thread().unpark();
            }
        }
        let mut waiting = 0u32;
        while s.done.load(Acquire) < n {
            if let Some(job) = s.take() {
                s.work(job);
                waiting = 0;
                continue;
            }
            // a helper has what is missing: if the system took it away, it needs
            // a core to come back
            waiting += 1;
            if waiting < 20_000 {
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
        if s.broken.swap(false, Acquire)
            && let Some(trouble) = s.trouble.lock().ok().and_then(|mut t| t.take())
        {
            std::panic::resume_unwind(trouble);
        }
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        self.shared.over.store(true, SeqCst);
        for h in self.helpers.drain(..) {
            h.asleep.store(false, SeqCst);
            h.thread.thread().unpark();
            let _ = h.thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each job reads what those that it needs wrote, thousands of rounds, with
    /// pauses in which the helpers go to sleep.
    #[test]
    fn each_job_goes_once_and_after_those_that_it_needs() {
        for helpers in [0, 1, 3, 6] {
            let mut crew = Crew::new(helpers);
            for round in 0..4000usize {
                let n = 1 + round * 7 % 90;
                let pairs: Vec<_> = (1..n).flat_map(|i| [(i * 5 / 7, i), (i * round % i, i)]).filter(|p| p.0 < p.1).collect();
                let needs = Needs::new(n, pairs.iter().copied());
                let when: Vec<AtomicUsize> = (0..n).map(|_| AtomicUsize::new(0)).collect();
                let clock = AtomicUsize::new(1);
                crew.run(&needs, &|i| {
                    assert!(pairs.iter().filter(|p| p.1 == i).all(|p| when[p.0].load(Relaxed) > 0));
                    assert_eq!(when[i].swap(clock.fetch_add(1, Relaxed), Relaxed), 0);
                });
                assert!(when.iter().all(|w| w.load(Relaxed) > 0));
                if round % 500 == 0 {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    }

    #[test]
    fn a_job_that_breaks_does_not_hang_the_others() {
        let mut crew = Crew::new(2);
        let needs = Needs::new(20, (1..20).map(|i| (0, i)));
        let broken = catch_unwind(AssertUnwindSafe(|| crew.run(&needs, &|i| assert_ne!(i, 7, "on purpose"))));
        assert!(broken.is_err());
        let count = AtomicUsize::new(0);
        crew.run(&needs, &|_| {
            count.fetch_add(1, Relaxed);
        });
        assert_eq!(count.into_inner(), 20);
    }
}
