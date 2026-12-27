//! Windows for the plugins to draw in: of X11, which is what all of them have.

use crate::home;
use std::cell::RefCell;
use std::os::fd::AsRawFd;
use std::rc::Rc;
use std::ffi::{c_int, c_void};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConfigureWindowAux, ConnectionExt, CreateWindowAux, EventMask, PropMode, WindowClass};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    /// The person closed it.
    Close,
    Size(u32, u32),
}

struct Desk {
    server: Rc<RustConnection>,
    root: u32,
    visual: u32,
    protocols: Atom,
    delete: Atom,
    windows: Vec<(u32, (u32, u32), Rc<dyn Fn(Said)>)>,
}

thread_local! {
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

/// When something is wrong in the window of a plugin, the library that they
/// draw with ends the whole program, and the song with it. Not here.
fn bear_errors() {
    type Handler = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    unsafe extern "C" fn nothing(_: *mut c_void, _: *mut c_void) -> c_int {
        0
    }
    let Ok(library) = crate::library(std::path::Path::new("libX11.so.6")) else { return };
    // SAFETY: that is how the function is in that library
    unsafe {
        let Ok(set) = library.get::<unsafe extern "C" fn(Option<Handler>) -> Option<Handler>>(b"XSetErrorHandler\0") else { return };
        let before = set(None);
        let usual = set(before);
        // somebody else can have already put another, like that of our window
        if before.map(|f| f as usize) == usual.map(|f| f as usize) {
            set(Some(nothing));
        }
    }
}

fn connect() -> Result<Desk, String> {
    bear_errors();
    let (server, screen) = x11rb::connect(None).map_err(|e| format!("there is no X11 server for the window: {e}"))?;
    let atom = |name: &str| server.intern_atom(false, name.as_bytes()).ok()?.reply().ok().map(|r| r.atom);
    let (protocols, delete) = atom("WM_PROTOCOLS").zip(atom("WM_DELETE_WINDOW")).ok_or("the X11 server does not answer")?;
    let screen = &server.setup().roots[screen];
    let (root, visual) = (screen.root, screen.root_visual);
    let server = Rc::new(server);
    home::when(server.stream().as_raw_fd(), listen);
    // what came while waiting for an answer is not in the socket any more
    home::every(std::time::Duration::from_millis(100), listen);
    Ok(Desk { server, root, visual, protocols, delete, windows: Vec::new() })
}

fn listen() {
    loop {
        let said = DESK.with_borrow_mut(|desk| {
            let desk = desk.as_mut()?;
            let event = desk.server.poll_for_event().ok()??;
            Some(match event {
                Event::ClientMessage(e) if e.data.as_data32()[0] == desk.delete => desk.windows.iter().find(|w| w.0 == e.window).map(|w| (w.2.clone(), Said::Close)),
                Event::ConfigureNotify(e) => {
                    let size = (e.width as u32, e.height as u32);
                    desk.windows.iter_mut().find(|w| w.0 == e.window && w.1 != size).map(|w| {
                        w.1 = size;
                        (w.2.clone(), Said::Size(size.0, size.1))
                    })
                }
                _ => None,
            })
        });
        match said {
            None => return,
            Some(Some((call, what))) => call(what),
            Some(None) => {}
        }
    }
}

fn with<T>(f: impl FnOnce(&mut Desk) -> Result<T, Box<dyn std::error::Error>>) -> Result<T, String> {
    DESK.with_borrow_mut(|desk| {
        if desk.is_none() {
            *desk = Some(connect()?);
        }
        let desk = desk.as_mut().expect("just made");
        let out = f(desk).map_err(|e| e.to_string())?;
        desk.server.flush().map_err(|e| e.to_string())?;
        Ok(out)
    })
}

/// There is a server where windows can be made.
pub fn there() -> bool {
    with(|_| Ok(())).is_ok()
}

/// It is not seen until `show`.
pub fn open(title: &str, (w, h): (u32, u32), said: impl Fn(Said) + 'static) -> Result<u32, String> {
    with(|d| {
        let id = d.server.generate_id()?;
        let aux = CreateWindowAux::new().event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_NOTIFY).background_pixel(0);
        d.server.create_window(x11rb::COPY_DEPTH_FROM_PARENT, id, d.root, 0, 0, clean(w), clean(h), 0, WindowClass::INPUT_OUTPUT, d.visual, &aux)?.check()?;
        d.server.change_property8(PropMode::REPLACE, id, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes())?;
        d.server.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS, AtomEnum::STRING, b"prodigee\0prodigee\0")?;
        d.server.change_property32(PropMode::REPLACE, id, d.protocols, AtomEnum::ATOM, &[d.delete])?;
        d.windows.push((id, (w, h), Rc::new(said)));
        Ok(id)
    })
}

pub fn show(id: u32) -> Result<(), String> {
    with(|d| Ok(d.server.map_window(id)?.check()?))
}

/// Over the others.
pub fn raise(id: u32) {
    let _ = with(|d| Ok(d.server.configure_window(id, &ConfigureWindowAux::new().stack_mode(x11rb::protocol::xproto::StackMode::ABOVE))?.check()?));
}

pub fn resize(id: u32, (w, h): (u32, u32)) {
    let _ = with(|d| {
        d.server.configure_window(id, &ConfigureWindowAux::new().width(clean(w) as u32).height(clean(h) as u32))?;
        Ok(())
    });
}

pub fn close(id: u32) {
    let _ = with(|d| {
        d.windows.retain(|w| w.0 != id);
        d.server.destroy_window(id)?;
        Ok(())
    });
}

fn clean(size: u32) -> u16 {
    size.clamp(16, 8000) as u16
}
