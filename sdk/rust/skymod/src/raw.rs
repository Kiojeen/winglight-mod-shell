//! The C interface, exactly as in `include/skymod/skymod.h`.
#![allow(missing_docs)]

use std::ffi::{c_char, c_void};

pub const ABI_VERSION: u32 = 1;

#[repr(C)]
pub struct Myself {
    _opaque: [u8; 0],
}

/// `skymod_status`. Kept as a number, because a newer loader may return one this crate does not know.
pub type Status = i32;
pub const OK: Status = 0;

pub const LOG_INFO: i32 = 0;
pub const LOG_WARNING: i32 = 1;
pub const LOG_ERROR: i32 = 2;

#[repr(C)]
pub struct Target {
    pub struct_size: u32,
    pub name: *const c_char,
    pub library: *const c_char,
    pub symbol: *const c_char,
    pub pattern: *const c_char,
    pub pattern_offset: i32,
}

/// `skymod_lua_done`.
pub type LuaDone = unsafe extern "C" fn(*mut c_void, bool, *const c_char);

/// `skymod_screen_style`.
#[repr(C)]
pub struct ScreenStyle {
    pub name: *const c_char,
    pub group: *const c_char,
    pub description: *const c_char,
    pub color: u32,
}

/// `skymod_view`: how the user has turned a 3D view.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub spin: f32,
    pub width: i32,
    pub height: i32,
    /// Yours: add one with each new picture, so the menu shows it.
    pub revision: u32,
}

/// `skymod_window_look`: how your windows look, each a multiple of what the user chose for the menu.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowLook {
    /// Text and controls, from 0.7 to 1.8.
    pub text: f32,
    /// How much a window shows at once, from 0.7 to 1.6.
    pub size: f32,
    /// The glass behind it, from 0.1 (see-through) to 1.
    pub opacity: f32,
}

impl Default for WindowLook {
    fn default() -> Self {
        Self { text: 1.0, size: 1.0, opacity: 1.0 }
    }
}

/// `skymod_place`: where a figure stands on the screen. The default puts it at the left side.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// The middle of its feet, in shares of the screen from the left.
    pub x: f32,
    /// And from the top.
    pub y: f32,
    /// Its height as a share of the screen's, from 0.15 to 1.5; 0 counts as 0.6.
    pub size: f32,
    /// It can be looked at, but not turned or moved.
    pub let_touches_through: bool,
}

#[repr(C)]
pub struct Host {
    pub struct_size: u32,
    pub abi_version: u32,

    pub data_dir: unsafe extern "C" fn(*const Myself) -> *const c_char,
    pub package_dir: unsafe extern "C" fn(*const Myself) -> *const c_char,
    pub game_version: unsafe extern "C" fn(*const Myself) -> *const c_char,

    pub log: unsafe extern "C" fn(*const Myself, i32, *const c_char),
    pub last_error: unsafe extern "C" fn(*const Myself) -> *const c_char,
    pub fail: unsafe extern "C" fn(*mut Myself, *const c_char) -> Status,

    pub find: unsafe extern "C" fn(*mut Myself, *const Target, *mut *mut c_void) -> Status,
    pub hook: unsafe extern "C" fn(*mut Myself, *mut c_void, *mut c_void, *mut *mut c_void) -> Status,
    pub unhook: unsafe extern "C" fn(*mut Myself, *mut c_void, *mut c_void) -> Status,
    pub patch: unsafe extern "C" fn(*mut Myself, *mut c_void, *const c_void, usize) -> Status,

    pub window_begin: unsafe extern "C" fn(*const c_char) -> bool,
    pub window_end: unsafe extern "C" fn(),
    pub text: unsafe extern "C" fn(*const c_char),
    pub separator: unsafe extern "C" fn(),
    pub same_line: unsafe extern "C" fn(),
    pub button: unsafe extern "C" fn(*const c_char) -> bool,
    pub checkbox: unsafe extern "C" fn(*const c_char, *mut bool) -> bool,
    pub slider_float: unsafe extern "C" fn(*const c_char, *mut f32, f32, f32) -> bool,
    pub slider_int: unsafe extern "C" fn(*const c_char, *mut i32, i32, i32) -> bool,
    pub choice: unsafe extern "C" fn(*const c_char, *mut i32, *const *const c_char, i32) -> bool,
    pub text_field: unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> bool,
    pub image: unsafe extern "C" fn(*const c_char, f32, f32) -> bool,

    pub press_button: unsafe extern "C" fn(i32),
    pub scroll_camera: unsafe extern "C" fn(f32),
    pub set_look: unsafe extern "C" fn(f32, bool),

    /// Only there if `struct_size` says so.
    pub run_lua: unsafe extern "C" fn(*const Myself, *const c_char, Option<LuaDone>, *mut c_void),

    /// These four came together. Only there if `struct_size` says so.
    pub orb: unsafe extern "C" fn(*const c_char) -> bool,
    pub tabs: unsafe extern "C" fn(*mut i32, *const *const c_char, i32) -> bool,
    pub toggle: unsafe extern "C" fn(*const c_char, *const c_char, *mut bool) -> bool,
    pub edited: unsafe extern "C" fn() -> bool,

    /// These two came together. Only there if `struct_size` says so.
    pub set_disabled: unsafe extern "C" fn(bool),
    pub text_colored: unsafe extern "C" fn(*const c_char, u32),

    /// These came with version 0.2 of the app. Only there if `struct_size` says so.
    pub section: unsafe extern "C" fn(*const c_char),
    pub pills: unsafe extern "C" fn(*const c_char, *mut i32, *const *const c_char, i32) -> bool,
    pub swatches: unsafe extern "C" fn(*const c_char, *mut i32, *const *const c_char, *const u32, i32) -> bool,
    pub action: unsafe extern "C" fn(*const c_char) -> bool,
    pub veil: unsafe extern "C" fn(f32, *const c_char, *const c_char),
    pub screen_styles: unsafe extern "C" fn(*mut *const ScreenStyle) -> i32,
    pub set_screen_style: unsafe extern "C" fn(*mut Myself, i32, f32) -> Status,
    pub rail: unsafe extern "C" fn(
        *mut i32,
        *const *const c_char,
        *const *const c_char,
        i32,
        unsafe extern "C" fn(*mut c_void),
        *mut c_void,
    ) -> bool,
    pub tiles: unsafe extern "C" fn(
        *const c_char,
        *mut bool,
        *const *const c_char,
        *const *const c_char,
        *const u32,
        *const *const c_char,
        i32,
    ) -> i32,
    pub view3d: unsafe extern "C" fn(*const c_char, u32, f32, *mut View) -> bool,
    pub graphics_generation: unsafe extern "C" fn() -> u32,

    /// These came after version 0.2.0 of the app. Only there if `struct_size` says so.
    pub use_winglight_style: unsafe extern "C" fn(*mut Myself, bool),
    pub push_style_color: unsafe extern "C" fn(i32, u32, f32),
    pub pop_style_color: unsafe extern "C" fn(i32),
    pub push_style_var: unsafe extern "C" fn(i32, f32, f32),
    pub pop_style_var: unsafe extern "C" fn(i32),

    /// This came after version 0.3.0 of the app. Only there if `struct_size` says so.
    pub cards: unsafe extern "C" fn(
        *const c_char,
        *mut i32,
        *const *const c_char,
        *const *const c_char,
        *const u32,
        i32,
    ) -> bool,

    /// These two came after version 0.4.2 of the app. Only there if `struct_size` says so.
    pub set_window_look: unsafe extern "C" fn(*mut Myself, *const WindowLook),
    pub figure: unsafe extern "C" fn(*const c_char, u32, *mut View, *mut Place) -> bool,
}

#[repr(C)]
pub struct Definition {
    pub struct_size: u32,
    pub abi_version: u32,
    pub name: *const c_char,
    pub version: *const c_char,
    pub author: *const c_char,
    pub description: *const c_char,
    pub load: Option<unsafe extern "C" fn(*mut Myself, *const Host) -> Status>,
    pub draw: Option<unsafe extern "C" fn(*mut Myself)>,
    pub enabled_changed: Option<unsafe extern "C" fn(*mut Myself, bool)>,
}

// SAFETY: the pointers in a definition are null or point to constants.
unsafe impl Sync for Definition {}
