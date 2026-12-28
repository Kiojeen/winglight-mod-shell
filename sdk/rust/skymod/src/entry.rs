//! What [`export!`](crate::export) expands to. Not meant to be used directly.
#![allow(missing_docs)]

use std::any::Any;
use std::mem;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::sync::{Mutex, PoisonError};

use crate::{Context, Loader, Mod, Ui, raw};

/// Holds the mod once it is loaded. After a panic only the context is left.
pub struct Slot<M>(Mutex<Option<(Context, Option<M>)>>);

impl<M> Slot<M> {
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }
}

pub trait Exported: Mod {
    fn slot() -> &'static Slot<Self>;
}

pub const fn definition<M: Exported>() -> raw::Definition {
    raw::Definition {
        struct_size: size_of::<raw::Definition>() as u32,
        abi_version: raw::ABI_VERSION,
        name: ptr::null(),
        version: ptr::null(),
        author: ptr::null(),
        description: ptr::null(),
        load: Some(load::<M>),
        draw: Some(draw::<M>),
        enabled_changed: Some(enabled_changed::<M>),
    }
}

unsafe extern "C" fn load<M: Exported>(myself: *mut raw::Myself, host: *const raw::Host) -> raw::Status {
    // SAFETY: the loader passes its own record of this mod and a table that lives until the game ends.
    let context = unsafe { Context::new(myself, &*host) };
    let reason = match catch_unwind(|| M::load(&Loader::new(context))) {
        Ok(Ok(loaded)) => {
            *M::slot().0.lock().unwrap_or_else(PoisonError::into_inner) = Some((context, Some(loaded)));
            return raw::OK;
        }
        Ok(Err(error)) => error.to_string(),
        Err(panic) => describe(&*panic),
    };
    // SAFETY: this is the loader's call to `load`.
    unsafe { context.fail(&reason) }
}

unsafe extern "C" fn draw<M: Exported>(_: *mut raw::Myself) {
    with_mod::<M>(|context, loaded| {
        // SAFETY: this is the loader's call to `draw`.
        loaded.draw(&unsafe { Ui::new(context.host()) });
    });
}

unsafe extern "C" fn enabled_changed<M: Exported>(_: *mut raw::Myself, enabled: bool) {
    with_mod::<M>(|_, loaded| loaded.enabled_changed(enabled));
}

/// Runs mod code without letting a panic out. After one the mod's state cannot be trusted, so it is not called again and
/// the loader is told to turn the mod off.
fn with_mod<M: Exported>(action: impl FnOnce(Context, &mut M)) {
    let mut slot = M::slot().0.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((context, loaded)) = slot.as_mut() else { return };
    let context = *context;
    let reason = match loaded {
        Some(running) => match catch_unwind(AssertUnwindSafe(|| action(context, running))) {
            Ok(()) => return,
            Err(panic) => {
                // Not dropped, because its own cleanup could panic again.
                mem::forget(loaded.take());
                format!("it stopped after an error: {}", describe(&*panic))
            }
        },
        None => "it had an error, so the game has to be restarted first".to_owned(),
    };
    // SAFETY: this is one of the loader's calls to the mod.
    unsafe { context.fail(&reason) };
}

fn describe(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_owned())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::ffi::{CStr, CString, c_char};
    use std::mem::offset_of;
    use std::path::Path;

    use super::*;
    use crate::{Card, Error, Result};

    thread_local! {
        static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn hear(text: *const c_char) {
        // SAFETY: the crate only passes on strings that end in a zero byte.
        let text = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
        HEARD.with_borrow_mut(|heard| heard.push(text));
    }

    /// A loader that writes down what it is told. Functions the tests do not need are left out: calling one would
    /// stop the test.
    fn host() -> &'static raw::Host {
        host_with(|_| {})
    }

    pub(crate) fn host_with(change: impl FnOnce(&mut raw::Host)) -> &'static raw::Host {
        unsafe extern "C" fn log(_: *const raw::Myself, _: i32, text: *const c_char) {
            hear(text);
        }
        unsafe extern "C" fn fail(_: *mut raw::Myself, text: *const c_char) -> raw::Status {
            hear(text);
            4
        }
        unsafe extern "C" fn text(text: *const c_char) {
            hear(text);
        }
        unsafe extern "C" fn window_begin(_: *const c_char) -> bool {
            true
        }
        unsafe extern "C" fn window_end() {
            hear(c"window closed".as_ptr());
        }
        unsafe extern "C" fn text_field(_: *const c_char, buffer: *mut c_char, size: usize) -> bool {
            let typed = CString::new("typed").unwrap();
            assert!(size > 5);
            // SAFETY: the buffer has `size` bytes, which is enough.
            unsafe { ptr::copy_nonoverlapping(typed.as_ptr(), buffer, 6) };
            true
        }
        unsafe extern "C" fn unused() {
            std::process::abort();
        }
        let unused = unused as unsafe extern "C" fn();
        const COUNT: usize = (size_of::<raw::Host>() - 8) / size_of::<usize>();
        // SAFETY: after two numbers, `Host` is nothing but function pointers, and the unused ones never return.
        let mut host: raw::Host = unsafe { mem::transmute((0_u32, raw::ABI_VERSION, [unused; COUNT])) };
        host.log = log;
        host.fail = fail;
        host.text = text;
        host.window_begin = window_begin;
        host.window_end = window_end;
        host.text_field = text_field;
        change(&mut host);
        Box::leak(Box::new(host))
    }

    fn heard() -> Vec<String> {
        HEARD.take()
    }

    struct Fragile(u32);
    impl Mod for Fragile {
        fn load(_: &Loader) -> Result<Self> {
            Ok(Self(0))
        }
        fn draw(&mut self, ui: &Ui) {
            self.0 += 1;
            let frame = self.0;
            ui.window("w", || {
                ui.text(format!("frame {frame}"));
                assert!(frame < 2, "second frame");
            });
        }
    }
    crate::export!(Fragile);

    #[test]
    fn a_panic_ends_the_mod_and_not_the_game() {
        let entry = definition::<Fragile>();
        let myself = ptr::null_mut();
        // SAFETY: the test host accepts a null record.
        unsafe {
            assert_eq!(entry.load.unwrap()(myself, host()), raw::OK);
            for _ in 0..4 {
                entry.draw.unwrap()(myself);
            }
            entry.enabled_changed.unwrap()(myself, false);
        }
        let refused = "it had an error, so the game has to be restarted first";
        let expected = [
            "frame 1", "window closed", "frame 2", "window closed", "it stopped after an error: second frame",
            // A real loader would not have called it again.
            refused, refused, refused,
        ];
        assert_eq!(heard(), expected);
    }

    struct Picky;
    impl Mod for Picky {
        fn load(_: &Loader) -> Result<Self> {
            Err(Error::new("needs a newer game"))
        }
    }
    impl Exported for Picky {
        fn slot() -> &'static Slot<Self> {
            static SLOT: Slot<Picky> = Slot::new();
            &SLOT
        }
    }

    #[test]
    fn the_reason_for_refusing_reaches_the_loader() {
        let entry = definition::<Picky>();
        // SAFETY: as above.
        let status = unsafe { entry.load.unwrap()(ptr::null_mut(), host()) };
        assert_ne!(status, raw::OK);
        assert_eq!(heard(), ["needs a newer game"]);
        // SAFETY: as above. Nothing is loaded, so nothing happens.
        unsafe { entry.draw.unwrap()(ptr::null_mut()) };
        assert!(heard().is_empty());
    }

    #[test]
    fn new_controls_wait_for_a_loader_that_has_them() {
        unsafe extern "C" fn orb(picture: *const c_char) -> bool {
            picture.is_null()
        }
        unsafe extern "C" fn checkbox(label: *const c_char, value: *mut bool) -> bool {
            hear(label);
            // SAFETY: the crate passes a value of its caller.
            unsafe { *value = !*value };
            true
        }
        // SAFETY: the test host has no frames.
        let old = unsafe { Ui::new(host_with(|host| host.checkbox = checkbox)) };
        assert!(!old.orb(None) && !old.edited());
        let mut on = false;
        assert!(old.toggle("Rain", "Makes it rain", &mut on) && on);
        assert_eq!(heard(), ["Rain"]);
        // SAFETY: as above.
        let new = unsafe {
            Ui::new(host_with(|host| {
                host.struct_size = u32::try_from(size_of::<raw::Host>()).unwrap();
                host.orb = orb;
            }))
        };
        assert!(new.orb(None) && !new.orb(Some(std::path::Path::new("a.png"))));
    }

    #[test]
    fn disabled_parts_can_be_inside_of_each_other() {
        unsafe extern "C" fn set_disabled(disabled: bool) {
            hear(if disabled { c"off" } else { c"on" }.as_ptr());
        }
        // SAFETY: the test host has no frames.
        let new = unsafe {
            Ui::new(host_with(|host| {
                host.struct_size = u32::try_from(size_of::<raw::Host>()).unwrap();
                host.set_disabled = set_disabled;
            }))
        };
        new.disabled(true, || new.disabled(false, || new.text("still")));
        assert_eq!(heard(), ["off", "off", "still", "off", "on"]);
        // The loader makes everything usable again around a window.
        new.disabled(true, || new.window("w", || new.text("in")));
        assert_eq!(heard(), ["off", "off", "in", "window closed", "off", "on"]);
        // SAFETY: as above.
        let old = unsafe { Ui::new(host()) };
        old.disabled(true, || old.text_colored(0xFF_0000, "red"));
        assert_eq!(heard(), ["red"]);
    }

    #[test]
    fn options_are_chosen_by_value() {
        unsafe extern "C" fn next(_: *const c_char, index: *mut i32, _: *const *const c_char, count: i32) -> bool {
            // SAFETY: the crate passes a value of its own.
            let index = unsafe { &mut *index };
            let last = *index + 1 == count;
            *index += i32::from(!last);
            !last
        }
        // SAFETY: the test host has no frames.
        let ui = unsafe { Ui::new(host_with(|host| host.choice = next)) };
        let options = [("a", "First"), ("b", "Second")];
        let mut value = "neither";
        let seen = [(); 3].map(|()| (ui.choose("Letter", &mut value, &options), value));
        assert_eq!(seen, [(true, "a"), (true, "b"), (false, "b")]);
    }

    #[test]
    fn a_figure_needs_a_loader_that_has_it() {
        unsafe extern "C" fn figure(label: *const c_char, texture: u32, view: *mut raw::View, place: *mut raw::Place) -> bool {
            hear(label);
            // SAFETY: the crate passes values of its caller.
            unsafe {
                (*view).yaw = texture as f32;
                (*place).x = 0.25;
            }
            true
        }
        let (mut view, mut place) = (raw::View::default(), raw::Place::default());
        // SAFETY: the test host has no frames.
        let new = unsafe {
            Ui::new(host_with(|host| {
                host.struct_size = u32::try_from(size_of::<raw::Host>()).unwrap();
                host.figure = figure;
            }))
        };
        assert!(new.figure("kid", 7, &mut view, &mut place));
        assert_eq!((view.yaw, place.x), (7.0, 0.25));
        assert_eq!(heard(), ["kid"]);
        // SAFETY: as above.
        let old = unsafe { Ui::new(host_with(|host| host.struct_size = u32::try_from(offset_of!(raw::Host, figure)).unwrap())) };
        assert!(!old.figure("kid", 7, &mut view, &mut place));
        assert!(heard().is_empty());
    }

    #[test]
    fn cards_are_pills_in_an_older_loader() {
        unsafe extern "C" fn cards(
            _: *const c_char,
            index: *mut i32,
            names: *const *const c_char,
            pictures: *const *const c_char,
            colors: *const u32,
            count: i32,
        ) -> bool {
            assert_eq!(count, 2);
            // SAFETY: the crate passes as many of each as `count`.
            unsafe {
                hear(*names.add(1));
                hear(*pictures.add(1));
                assert_eq!(*colors.add(1), 0x00_FF00);
                *index = 1;
            }
            true
        }
        unsafe extern "C" fn pills(_: *const c_char, index: *mut i32, names: *const *const c_char, count: i32) -> bool {
            assert_eq!(count, 2);
            // SAFETY: as above.
            unsafe {
                hear(*names);
                *index = 0;
            }
            true
        }
        let all = [
            Card { name: "Cave", picture: Path::new("/a/cave.webp"), color: 0xFF_0000 },
            Card { name: "Village", picture: Path::new("/a/village.webp"), color: 0x00_FF00 },
        ];
        let mut index = 0;
        // SAFETY: the test host has no frames.
        let new = unsafe {
            Ui::new(host_with(|host| {
                host.struct_size = u32::try_from(size_of::<raw::Host>()).unwrap();
                host.cards = cards;
            }))
        };
        assert!(new.cards("", &mut index, &all));
        assert_eq!(index, 1);
        assert_eq!(heard(), ["Village", "/a/village.webp"]);
        // SAFETY: as above.
        let old = unsafe {
            Ui::new(host_with(|host| {
                host.struct_size = u32::try_from(offset_of!(raw::Host, cards)).unwrap();
                host.pills = pills;
            }))
        };
        assert!(old.cards("", &mut index, &all));
        assert_eq!(index, 0);
        assert_eq!(heard(), ["Cave"]);
    }

    #[test]
    fn typed_text_comes_back() {
        // SAFETY: the test host has no frames.
        let ui = unsafe { Ui::new(host()) };
        let mut name = String::from("old");
        assert!(ui.text_field("Name", &mut name, 16));
        assert_eq!(name, "typed");
        ui.text("cut\0off");
        assert_eq!(heard(), ["cut"]);
    }
}
