//! The thread where plugins live. All of them want to be made, asked and drawn
//! from always the same thread, and that one cannot be the thread of our window:
//! it stops when the window is covered. Only their sound is made elsewhere.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::os::fd::RawFd;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

type Job = Box<dyn FnOnce() + Send>;

struct Home {
    jobs: Mutex<VecDeque<Job>>,
    bell: RawFd,
}

static HOME: OnceLock<Home> = OnceLock::new();

thread_local! {
    static HERE: Cell<bool> = const { Cell::new(false) };
    static LOOP: RefCell<Loop> = RefCell::new(Loop::default());
}

#[derive(Default)]
struct Loop {
    next: u32,
    timers: Vec<(u32, Duration, Instant, Rc<dyn Fn()>)>,
    files: Vec<(u32, RawFd, Rc<dyn Fn()>)>,
}

pub fn here() -> bool {
    HERE.get()
}

fn home() -> &'static Home {
    HOME.get_or_init(|| {
        // SAFETY: it only makes a descriptor
        let bell = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        assert!(bell >= 0, "the system gives no more descriptors");
        std::thread::Builder::new().name("plugins".into()).stack_size(16 << 20).spawn(turn).expect("a thread can be started");
        Home { jobs: Mutex::default(), bell }
    })
}

fn turn() {
    HERE.set(true);
    let home = home();
    loop {
        loop {
            let job = home.jobs.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
            let Some(job) = job else { break };
            job();
        }
        // of what has to be called, a copy: any of them can add or remove others
        let now = Instant::now();
        let due: Vec<_> = LOOP.with_borrow_mut(|l| {
            l.timers.iter_mut().filter(|t| t.2 <= now).map(|t| {
                t.2 = now + t.1;
                (t.0, t.3.clone())
            }).collect()
        });
        for (id, call) in due {
            if LOOP.with_borrow(|l| l.timers.iter().any(|t| t.0 == id)) {
                call();
            }
        }
        let (files, wait) = LOOP.with_borrow(|l| {
            let files: Vec<_> = l.files.iter().map(|f| (f.0, f.1)).collect();
            let wait = l.timers.iter().map(|t| t.2).min().map_or(Duration::from_secs(1), |t| t.saturating_duration_since(Instant::now()).min(Duration::from_secs(1)));
            (files, wait)
        });
        let mut polled: Vec<libc::pollfd> = std::iter::once(home.bell).chain(files.iter().map(|f| f.1)).map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
        // SAFETY: the list is ours and has that length
        unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, wait.as_millis() as i32 + (wait.subsec_micros() % 1000 != 0) as i32) };
        if polled[0].revents != 0 {
            let mut count = 0u64;
            // SAFETY: eight bytes of our own
            unsafe { libc::read(home.bell, (&raw mut count).cast(), 8) };
        }
        for (file, p) in files.iter().zip(&polled[1..]) {
            if p.revents & libc::POLLNVAL != 0 {
                leave(file.0);
            } else if p.revents != 0 {
                let call = LOOP.with_borrow(|l| l.files.iter().find(|f| f.0 == file.0).map(|f| f.2.clone()));
                if let Some(call) = call {
                    call();
                }
            }
        }
    }
}

/// Does it in the thread of the plugins, and waits.
pub fn at_home<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    if here() {
        return f();
    }
    let (give, take) = mpsc::sync_channel(1);
    let job: Box<dyn FnOnce() + Send + '_> = Box::new(move || {
        let _ = give.send(std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)));
    });
    // SAFETY: what it borrows is alive until it ends, because we wait for it
    let job: Job = unsafe { std::mem::transmute(job) };
    push(job);
    match take.recv().expect("the thread of the plugins never ends") {
        Ok(x) => x,
        Err(e) => std::panic::resume_unwind(e),
    }
}

/// The same without waiting.
pub fn send_home(f: impl FnOnce() + Send + 'static) {
    push(Box::new(f));
}

fn push(job: Job) {
    let home = home();
    home.jobs.lock().unwrap_or_else(|e| e.into_inner()).push_back(job);
    let one = 1u64;
    // SAFETY: eight bytes of our own
    unsafe { libc::write(home.bell, (&raw const one).cast(), 8) };
}

/// Calls it once and again. Only from home.
pub fn every(time: Duration, call: impl Fn() + 'static) -> u32 {
    let time = time.max(Duration::from_millis(5));
    LOOP.with_borrow_mut(|l| {
        l.next += 1;
        l.timers.push((l.next, time, Instant::now() + time, Rc::new(call)));
        l.next
    })
}

/// Calls it when there is something to read.
pub fn when(fd: RawFd, call: impl Fn() + 'static) -> u32 {
    LOOP.with_borrow_mut(|l| {
        l.next += 1;
        l.files.push((l.next, fd, Rc::new(call)));
        l.next
    })
}

/// Stops calling a timer or a file.
pub fn leave(id: u32) {
    // what it holds is freed out of the borrow: it could come here again
    let gone = LOOP.with_borrow_mut(|l| {
        let timers: Vec<_> = l.timers.extract_if(.., |t| t.0 == id).collect();
        let files: Vec<_> = l.files.extract_if(.., |f| f.0 == id).collect();
        (timers, files)
    });
    drop(gone);
}
