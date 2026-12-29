//! A keyboard of our own for Wayland desktops that take no keys from programs (GNOME, KDE).
//! The kernel makes it, so the desktop treats it like one that was plugged in.
//! The person has to allow this once, see `docs/LINUX.md`.
use std::fs::File;
use std::io::{Error, Result, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{Duration, Instant};

const DEVICE: &str = "/dev/uinput";
const NAME: &[u8] = b"QingYu paste keys";
const UI_DEV_CREATE: u32 = 0x5501;
const UI_DEV_SETUP: u32 = 0x405c_5503;
const UI_SET_EVBIT: u32 = 0x4004_5564;
const UI_SET_KEYBIT: u32 = 0x4004_5565;
const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const CTRL: u16 = 29;
const SHIFT: u16 = 42;
const V: u16 = 47;
/// A desktop needs a moment to notice a new keyboard. Keys pressed before that are lost.
const NOTICED: Duration = Duration::from_millis(600);

/// Unplugged when it goes away.
pub struct Keyboard {
    device: File,
    since: Instant,
}

/// Whether the person has allowed it. Nothing is plugged in.
pub fn is_allowed() -> bool {
    open().is_ok()
}

fn open() -> Result<File> {
    std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(DEVICE)
}

impl Keyboard {
    /// Done when the recording starts, so the wait for the desktop is over by the time there is text.
    pub fn plug_in() -> Result<Self> {
        let device = open()?;
        let mut setup: libc::uinput_setup = unsafe { std::mem::zeroed() };
        setup.id.bustype = 0x06; // virtual
        for (to, from) in setup.name.iter_mut().zip(NAME) {
            *to = *from as libc::c_char;
        }
        let call = |request: u32, argument: usize| {
            // SAFETY: the request takes a number, or a pointer to `setup`, which outlives the call.
            let done = unsafe { libc::ioctl(device.as_raw_fd(), request as _, argument) };
            if done < 0 { Err(Error::last_os_error()) } else { Ok(()) }
        };
        call(UI_SET_EVBIT, usize::from(EV_KEY))?;
        // With only three keys it would not count as a keyboard.
        (1..=127).try_for_each(|key| call(UI_SET_KEYBIT, key))?;
        call(UI_DEV_SETUP, std::ptr::from_ref(&setup) as usize)?;
        call(UI_DEV_CREATE, 0)?;
        Ok(Self { device, since: Instant::now() })
    }

    /// Ctrl+V, or Ctrl+Shift+V for a terminal.
    pub fn press_paste(&self, shift: bool) -> Result<()> {
        std::thread::sleep(NOTICED.saturating_sub(self.since.elapsed()));
        let mods: &[u16] = if shift { &[CTRL, SHIFT] } else { &[CTRL] };
        for key in mods.iter().chain([&V]) {
            self.send(*key, 1)?;
        }
        for key in [&V].into_iter().chain(mods.iter().rev()) {
            self.send(*key, 0)?;
        }
        Ok(())
    }

    fn send(&self, code: u16, value: i32) -> Result<()> {
        self.write(EV_KEY, code, value)?;
        self.write(EV_SYN, 0, 0)?;
        std::thread::sleep(Duration::from_millis(12));
        Ok(())
    }

    fn write(&self, kind: u16, code: u16, value: i32) -> Result<()> {
        // SAFETY: plain numbers, for which zero is a value.
        let mut event: libc::input_event = unsafe { std::mem::zeroed() };
        (event.type_, event.code, event.value) = (kind, code, value);
        // SAFETY: a plain structure without padding on the 64-bit systems this is built for.
        let bytes = unsafe { std::slice::from_raw_parts(std::ptr::from_ref(&event).cast::<u8>(), size_of_val(&event)) };
        (&self.device).write_all(bytes)
    }
}
