use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

use crate::{Error, Loader, Result, Target};

/// A pointer to a C function. Implemented for `unsafe extern "C" fn` with up to eight arguments.
///
/// # Safety
/// The type must be a plain function pointer.
pub unsafe trait Function: Copy {}

macro_rules! functions {
    ($($argument:ident)*) => {
        // SAFETY: this is a plain function pointer.
        unsafe impl<R, $($argument),*> Function for unsafe extern "C" fn($($argument),*) -> R {}
    };
}
functions!();
functions!(A);
functions!(A B);
functions!(A B C);
functions!(A B C D);
functions!(A B C D E);
functions!(A B C D E F);
functions!(A B C D E F G);
functions!(A B C D E F G H);

/// A hook on a function of the game. Make it a `static`, so the detour can reach it.
///
/// A panic in a detour ends the game: it cannot be passed on to the code that called the function. Avoid `unwrap`,
/// `expect` and indexing there, or wrap your part in [`std::panic::catch_unwind`].
///
/// ```no_run
/// # use skymod::{Hook, Loader, Result, Target};
/// type Damage = unsafe extern "C" fn(i32) -> i32;
/// static DAMAGE: Hook<Damage> = Hook::new();
///
/// unsafe extern "C" fn no_damage(_amount: i32) -> i32 {
///     // SAFETY: the original takes any amount.
///     unsafe { DAMAGE.original()(0) }
/// }
///
/// fn install(loader: &Loader) -> Result<()> {
///     let target = Target { name: "damage", symbol: Some("apply_damage"), ..Default::default() };
///     // SAFETY: apply_damage is declared like `Damage`.
///     unsafe { DAMAGE.install(loader, &target, no_damage) }
/// }
/// ```
pub struct Hook<F: Function> {
    original: AtomicPtr<c_void>,
    /// The target and the detour of the first installation.
    place: OnceLock<(usize, usize)>,
    function: PhantomData<F>,
}

impl<F: Function> Default for Hook<F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F: Function> Hook<F> {
    /// A hook that is not installed yet.
    pub const fn new() -> Self {
        Self { original: AtomicPtr::new(ptr::null_mut()), place: OnceLock::new(), function: PhantomData }
    }

    /// Sends calls to the target to `detour` instead, for as long as the mod is on.
    ///
    /// One `Hook` can only ever be used for one target and one detour. Installing the same one again is fine if the
    /// loader has undone it in the meantime, as it does when `load` fails.
    ///
    /// # Safety
    /// The target must have the signature `F`, and `detour` must keep the promises its callers rely on.
    pub unsafe fn install(&'static self, loader: &Loader, target: &Target, detour: F) -> Result<()> {
        let address = loader.find(target)?;
        const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
        // SAFETY: `F` is a function pointer, which is the size of any other pointer.
        let detour: *mut c_void = unsafe { mem::transmute_copy(&detour) };
        let place = (address as usize, detour as usize);
        if *self.place.get_or_init(|| place) != place {
            return Err(Error::new(format!("the hook for {} is already used for something else", target.name)));
        }
        // SAFETY: the signatures match, as promised by the caller, and `self` is static.
        unsafe { loader.hook(address, detour, self.original.as_ptr()) }
    }

    /// The function as it was, or the next mod's detour.
    ///
    /// # Panics
    /// If the hook is not installed. That cannot happen inside its own detour.
    pub fn original(&self) -> F {
        let original = self.original.load(Ordering::Acquire);
        assert!(!original.is_null(), "the hook is not installed");
        // SAFETY: the loader stored a function with the signature of the target, which is `F`.
        unsafe { mem::transmute_copy(&original) }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{c_char, CStr};

    use super::*;
    use crate::{Context, raw};

    type Value = unsafe extern "C" fn(i32) -> i32;
    static HOOK: Hook<Value> = Hook::new();

    unsafe extern "C" fn game(value: i32) -> i32 {
        value + 1
    }
    unsafe extern "C" fn detour(value: i32) -> i32 {
        // SAFETY: takes any value.
        unsafe { HOOK.original()(value) }
    }
    unsafe extern "C" fn other_detour(value: i32) -> i32 {
        value
    }

    #[test]
    fn can_be_installed_again_but_not_for_something_else() {
        unsafe extern "C" fn find(_: *mut raw::Myself, _: *const raw::Target, out: *mut *mut c_void) -> raw::Status {
            // SAFETY: the crate passes a valid place for the result.
            unsafe { *out = game as Value as *mut c_void };
            raw::OK
        }
        unsafe extern "C" fn hook(_: *mut raw::Myself, target: *mut c_void, _: *mut c_void, original: *mut *mut c_void) -> raw::Status {
            // SAFETY: as above.
            unsafe { *original = target };
            raw::OK
        }
        unsafe extern "C" fn last_error(_: *const raw::Myself) -> *const c_char {
            CStr::as_ptr(c"")
        }
        let host = crate::entry::tests::host_with(|host| {
            host.find = find;
            host.hook = hook;
            host.last_error = last_error;
        });
        // SAFETY: the test host accepts a null record.
        let loader = Loader::new(unsafe { Context::new(ptr::null_mut(), host) });
        let target = Target { name: "game", symbol: Some("game"), ..Default::default() };
        // SAFETY: all of these have the signature `Value`.
        unsafe {
            HOOK.install(&loader, &target, detour).unwrap();
            HOOK.install(&loader, &target, detour).unwrap();
            assert_eq!(detour(1), 2);
            assert!(HOOK.install(&loader, &target, other_detour).is_err());
        }
    }
}
