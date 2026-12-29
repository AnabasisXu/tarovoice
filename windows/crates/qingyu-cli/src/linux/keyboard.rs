//! Presses the paste shortcut on Wayland desktops that let programs bring their own keyboard
//! (Sway, Hyprland, niri, river, COSMIC, labwc). GNOME and KDE do not.
//!
//! `wtype` numbers its keys from the first one, so its V sits where Esc is. Chrome and editors that
//! look at the position of a key then do something else. This keyboard is an ordinary US one.
use std::io::Write;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::time::Duration;

use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::{self, ZwpVirtualKeyboardManagerV1};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::{self, ZwpVirtualKeyboardV1};

/// The desktop reads the included parts from its own keyboard data.
const KEYMAP: &str = "xkb_keymap {
  xkb_keycodes { include \"evdev+aliases(qwerty)\" };
  xkb_types { include \"complete\" };
  xkb_compat { include \"complete\" };
  xkb_symbols { include \"pc+us+inet(evdev)\" };
};
\0";
const XKB_V1: u32 = 1;
/// Key code and bit in the modifier mask.
const CTRL: (u32, u32) = (29, 4);
const SHIFT: (u32, u32) = (42, 1);
const V: u32 = 47;

struct Desk;

impl Dispatch<WlRegistry, GlobalListContents> for Desk {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

macro_rules! ignore_events {
    ($($object:ty => $event:ty),* $(,)?) => {
        $(impl Dispatch<$object, ()> for Desk {
            fn event(_: &mut Self, _: &$object, _: $event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        })*
    };
}
ignore_events! {
    WlSeat => wl_seat::Event,
    ZwpVirtualKeyboardManagerV1 => zwp_virtual_keyboard_manager_v1::Event,
    ZwpVirtualKeyboardV1 => zwp_virtual_keyboard_v1::Event,
}

struct Bound {
    queue: EventQueue<Desk>,
    keyboard: ZwpVirtualKeyboardV1,
}

fn connect() -> Result<(EventQueue<Desk>, WlSeat, ZwpVirtualKeyboardManagerV1), String> {
    let connection = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, queue) = registry_queue_init::<Desk>(&connection).map_err(|e| e.to_string())?;
    let handle = queue.handle();
    let refused = "这个桌面不允许程序按键";
    let manager = globals.bind(&handle, 1..=1, ()).map_err(|_| refused)?;
    let seat = globals.bind(&handle, 1..=1, ()).map_err(|_| refused)?;
    Ok((queue, seat, manager))
}

/// Whether this desktop accepts a keyboard from a program. Nothing is pressed.
pub fn is_available() -> bool {
    connect().is_ok()
}

fn plug_in() -> Result<Bound, String> {
    let (mut queue, seat, manager) = connect()?;
    let keyboard = manager.create_virtual_keyboard(&seat, &queue.handle(), ());
    let file = keymap_file().map_err(|e| e.to_string())?;
    keyboard.keymap(XKB_V1, file.as_fd(), KEYMAP.len() as u32);
    queue.roundtrip(&mut Desk).map_err(|e| e.to_string())?;
    Ok(Bound { queue, keyboard })
}

fn keymap_file() -> std::io::Result<OwnedFd> {
    // SAFETY: the name is a C string, and the descriptor is new and owned by nobody else.
    let fd = unsafe {
        let raw = libc::memfd_create(c"qingyu-keymap".as_ptr(), libc::MFD_CLOEXEC);
        if raw < 0 {
            return Err(std::io::Error::last_os_error());
        }
        OwnedFd::from_raw_fd(raw)
    };
    let mut file = std::fs::File::from(fd);
    file.write_all(KEYMAP.as_bytes())?;
    Ok(file.into())
}

impl Bound {
    fn send(&mut self, key: u32, down: bool, held: u32) -> Result<(), String> {
        self.keyboard.key(0, key, u32::from(down));
        self.keyboard.modifiers(held, 0, 0, 0);
        self.queue.roundtrip(&mut Desk).map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_millis(8));
        Ok(())
    }
}

/// Ctrl+V, or Ctrl+Shift+V for a terminal.
pub fn press_paste(shift: bool) -> Result<(), String> {
    let mut keyboard = plug_in()?;
    // A window hears about a new keyboard first. Give it a moment, or the keys arrive unread.
    std::thread::sleep(Duration::from_millis(40));
    let mods: &[(u32, u32)] = if shift { &[CTRL, SHIFT] } else { &[CTRL] };
    let mut held = 0;
    for (key, bit) in mods {
        held |= bit;
        keyboard.send(*key, true, held)?;
    }
    keyboard.send(V, true, held)?;
    keyboard.send(V, false, held)?;
    for (key, bit) in mods.iter().rev() {
        held &= !bit;
        keyboard.send(*key, false, held)?;
    }
    // Some windows look the key up only now, and the keyboard has to be there still.
    std::thread::sleep(Duration::from_millis(40));
    keyboard.keyboard.destroy();
    keyboard.queue.roundtrip(&mut Desk).map(|_| ()).map_err(|e| e.to_string())
}
