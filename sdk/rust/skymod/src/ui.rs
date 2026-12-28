use std::cell::Cell;
use std::any::Any;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::fmt::Display;
use std::marker::PhantomData;
use std::mem::offset_of;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use crate::context::c_text;
use crate::raw;
pub use crate::raw::{Place, View};

/// A switch drawn by [`Ui::tiles`].
#[derive(Clone, Copy, Debug)]
pub struct Tile<'a> {
    /// What the tile says.
    pub name: &'a str,
    /// One of the icons the loader knows (see `skymod.h`), or empty for the first letter of the name.
    pub icon: &'a str,
    /// `0xRRGGBB`, the colour of its light.
    pub color: u32,
    /// Shown below the tiles once it has been touched. May be empty.
    pub help: &'a str,
}

/// A picture with a name over it, drawn by [`Ui::cards`].
#[derive(Clone, Copy, Debug)]
pub struct Card<'a> {
    /// What the card says.
    pub name: &'a str,
    /// The full path of a PNG, JPEG or WebP picture of 16:9, best about 480 by 270 pixels.
    pub picture: &'a Path,
    /// `0xRRGGBB`, what the card shows until the picture is there, or if it cannot be read.
    pub color: u32,
}

/// Draws in the game. Only available inside [`Mod::draw`](crate::Mod::draw).
///
/// Controls are identified by their label within a window. Text after `##` is not shown, which allows two controls to
/// look the same.
///
/// Join controls with `|` and not `||`, which leaves out the rest of them in the frame in which the first one changes.
pub struct Ui {
    pub(crate) host: &'static raw::Host,
    disabled: Cell<bool>,
    not_send: PhantomData<*const ()>,
}

// Every call below is made on the thread that draws, between the start and end of a frame, which is the only thing the
// loader asks for. `Ui` cannot be created or sent anywhere else.
impl Ui {
    /// # Safety
    /// Must be called from the loader's call to `draw`, and dropped before it returns.
    pub(crate) unsafe fn new(host: &'static raw::Host) -> Self {
        Self { host, disabled: Cell::new(false), not_send: PhantomData }
    }

    /// Controls for Rust code inside a mod made in another language, drawn where that mod is drawing now.
    ///
    /// # Safety
    /// Must be called from inside that mod's `draw`, on its thread, and dropped before it returns. `host` must be what
    /// the loader gave that mod's `load`.
    pub unsafe fn from_raw(host: *const raw::Host) -> Self {
        // SAFETY: as the caller promises.
        unsafe { Self::new(&*host) }
    }

    /// A window of your own. `content` runs when any of it can be seen.
    pub fn window(&self, title: &str, content: impl FnOnce()) {
        struct Close<'a>(&'a Ui);
        impl Drop for Close<'_> {
            fn drop(&mut self) {
                // SAFETY: closes the window opened below, also when `content` panics.
                unsafe { (self.0.host.window_end)() }
                self.0.stay_disabled();
            }
        }
        // SAFETY: see above.
        let visible = unsafe { (self.host.window_begin)(c_text(title).as_ptr()) };
        let _close = Close(self);
        self.stay_disabled();
        if visible {
            content();
        }
    }

    /// A line of text. Long lines wrap.
    pub fn text(&self, text: impl Display) {
        // SAFETY: see above.
        unsafe { (self.host.text)(c_text(&text.to_string()).as_ptr()) }
    }

    /// The same in a colour, `0xRRGGBB`. An older loader shows it in the usual one.
    pub fn text_colored(&self, color: u32, text: impl Display) {
        if !self.has(offset_of!(raw::Host, text_colored)) {
            return self.text(text);
        }
        // SAFETY: see above.
        unsafe { (self.host.text_colored)(c_text(&text.to_string()).as_ptr(), color) }
    }

    /// Greys out what `content` draws, if `when`. An older loader lets it be used all the same.
    pub fn disabled(&self, when: bool, content: impl FnOnce()) {
        let before = self.disabled.get();
        self.set_disabled(before || when);
        content();
        // Not needed after a panic: the loader starts and ends every window with it off.
        self.set_disabled(before);
    }

    /// The loader starts and ends a window with everything usable.
    fn stay_disabled(&self) {
        if self.disabled.get() {
            self.set_disabled(true);
        }
    }

    fn set_disabled(&self, value: bool) {
        self.disabled.set(value);
        if self.has(offset_of!(raw::Host, set_disabled)) {
            // SAFETY: see above.
            unsafe { (self.host.set_disabled)(value) }
        }
    }

    /// A line between groups of controls.
    pub fn separator(&self) {
        // SAFETY: see above.
        unsafe { (self.host.separator)() }
    }

    /// Puts the next control next to the last one.
    pub fn same_line(&self) {
        // SAFETY: see above.
        unsafe { (self.host.same_line)() }
    }

    /// A button. Returns whether it was just pressed.
    pub fn button(&self, label: &str) -> bool {
        // SAFETY: see above.
        unsafe { (self.host.button)(c_text(label).as_ptr()) }
    }

    /// A box to tick. Returns whether it just changed.
    pub fn checkbox(&self, label: &str, value: &mut bool) -> bool {
        // SAFETY: see above.
        unsafe { (self.host.checkbox)(c_text(label).as_ptr(), value) }
    }

    /// A slider for numbers with decimals. Returns whether it just changed.
    pub fn slider(&self, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) -> bool {
        // SAFETY: see above.
        unsafe { (self.host.slider_float)(c_text(label).as_ptr(), value, *range.start(), *range.end()) }
    }

    /// A slider for whole numbers. Returns whether it just changed.
    pub fn slider_whole(&self, label: &str, value: &mut i32, range: std::ops::RangeInclusive<i32>) -> bool {
        // SAFETY: see above.
        unsafe { (self.host.slider_int)(c_text(label).as_ptr(), value, *range.start(), *range.end()) }
    }

    /// One of several options. Returns whether it just changed.
    pub fn choice(&self, label: &str, index: &mut usize, options: &[&str]) -> bool {
        let chosen = self.pick(label, i32::try_from(*index).unwrap_or(0), options);
        *index = chosen.unwrap_or(*index);
        chosen.is_some()
    }

    /// The same by value: `ui.choose("Size", &mut self.size, &[(Size::Small, "Small"), (Size::Large, "Large")])`.
    /// Shows nothing while `value` is not one of them.
    pub fn choose<T: PartialEq + Clone>(&self, label: &str, value: &mut T, options: &[(T, &str)]) -> bool {
        let names: Vec<_> = options.iter().map(|(_, name)| *name).collect();
        let index = options.iter().position(|(option, _)| option == value);
        let index = index.and_then(|index| i32::try_from(index).ok()).unwrap_or(-1);
        let Some((option, _)) = self.pick(label, index, &names).and_then(|chosen| options.get(chosen)) else {
            return false;
        };
        *value = option.clone();
        true
    }

    /// The new index, if it changed.
    fn pick(&self, label: &str, mut index: i32, options: &[&str]) -> Option<usize> {
        let texts: Vec<_> = options.iter().map(|option| c_text(option)).collect();
        let pointers: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let count = i32::try_from(pointers.len()).unwrap_or(i32::MAX);
        // SAFETY: see above. The options live through the call.
        let changed = unsafe { (self.host.choice)(c_text(label).as_ptr(), &mut index, pointers.as_ptr(), count) };
        usize::try_from(index).ok().filter(|_| changed)
    }

    /// A field to type in, for up to `capacity` bytes of text. Returns whether it just changed.
    pub fn text_field(&self, label: &str, value: &mut String, capacity: usize) -> bool {
        let mut buffer = vec![0_u8; capacity.max(value.len()) + 1];
        buffer[..value.len()].copy_from_slice(value.as_bytes());
        let pointer = buffer.as_mut_ptr().cast::<c_char>();
        // SAFETY: see above. The buffer is as long as stated, and ends in a zero byte.
        let changed = unsafe { (self.host.text_field)(c_text(label).as_ptr(), pointer, buffer.len()) };
        if changed {
            *value = CStr::from_bytes_until_nul(&buffer).unwrap_or_default().to_string_lossy().into_owned();
        }
        changed
    }

    /// Whether the loader is new enough for the controls that came with [`Ui::orb`].
    fn has_new_controls(&self) -> bool {
        self.has(offset_of!(raw::Host, edited))
    }

    /// Whether the loader has the function at this place in [`raw::Host`].
    pub(crate) fn has(&self, offset: usize) -> bool {
        self.host.struct_size as usize >= offset + size_of::<usize>()
    }

    /// A floating button that the user can drag, and that shows and hides your windows. Call it once in every draw,
    /// outside of them. Without a picture it is the winged orb of the app. Returns whether it was tapped.
    ///
    /// A loader that does not have it yet shows nothing, and leaves your windows to its menu.
    pub fn orb(&self, picture: Option<&Path>) -> bool {
        let path = picture.map(|file| CString::new(file.as_os_str().as_bytes()).unwrap_or_default());
        let pointer = path.as_ref().map_or(ptr::null(), |path| path.as_ptr());
        // SAFETY: see above. The path lives through the call.
        let tapped = self.has_new_controls() && unsafe { (self.host.orb)(pointer) };
        self.stay_disabled();
        tapped
    }

    /// Pages of a window. Returns whether `index` changed.
    pub fn tabs(&self, index: &mut usize, names: &[&str]) -> bool {
        if !self.has_new_controls() {
            return self.choice("##tabs", index, names);
        }
        let texts: Vec<_> = names.iter().map(|name| c_text(name)).collect();
        let pointers: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let count = i32::try_from(pointers.len()).unwrap_or(i32::MAX);
        let mut chosen = i32::try_from(*index).unwrap_or(0);
        // SAFETY: see above. The names live through the call.
        let changed = unsafe { (self.host.tabs)(&mut chosen, pointers.as_ptr(), count) };
        *index = usize::try_from(chosen).unwrap_or(0);
        changed
    }

    /// A tile with a tick, two in a row. An empty `help` leaves out the (?). Returns whether `value` changed.
    pub fn toggle(&self, label: &str, help: &str, value: &mut bool) -> bool {
        if !self.has_new_controls() {
            return self.checkbox(label, value);
        }
        // SAFETY: see above. Both texts live through the call.
        unsafe { (self.host.toggle)(c_text(label).as_ptr(), c_text(help).as_ptr(), value) }
    }

    /// Whether the finger just left the last slider or text field after changing it. For work that is too slow for
    /// every step of a drag.
    pub fn edited(&self) -> bool {
        // SAFETY: see above.
        self.has_new_controls() && unsafe { (self.host.edited)() }
    }

    /// Whether the loader has the controls that came with version 0.2 of the app.
    fn has_styled_controls(&self) -> bool {
        self.has(offset_of!(raw::Host, tiles))
    }

    /// A picture you draw yourself with OpenGL ES 3, for something to look at from all sides.
    ///
    /// While `draw` runs the loader's OpenGL context is current. Render into `texture` (a `GL_TEXTURE_2D`, rows from
    /// the bottom up, alpha showing the backdrop) at `view.width` by `view.height` pixels, then call this to show it
    /// full width and `height` dp tall (0: square). Colours are taken as multiplied by alpha already, which is what
    /// blending with `glBlendFuncSeparate(SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ONE_MINUS_SRC_ALPHA)` onto a clear of
    /// zeros gives. Add one to `view.revision` with each new picture, or it is not shown while nothing else in the
    /// menu changes. Put back the framebuffer and state you found. Dragging turns
    /// `view.yaw` and `view.pitch`, a flick keeps it spinning, the view's + and - change `view.zoom`, and a double tap
    /// puts it all back. Returns whether it is being touched. An older loader shows a line saying it needs a newer one.
    pub fn view3d(&self, label: &str, texture: u32, height: f32, view: &mut View) -> bool {
        if !self.has(offset_of!(raw::Host, view3d)) {
            self.text("This view needs a newer Winglight.");
            return false;
        }
        let label = c_text(label);
        // SAFETY: the loader has this function (checked above); the label and view live through the call.
        unsafe { (self.host.view3d)(label.as_ptr(), texture, height, view) }
    }

    /// The same without a window: a figure that stands over the game, at the side of the screen until it is dragged
    /// away by the ring at its feet. Call it before your windows, in every frame it is to be there. Render a square of
    /// `view.width` pixels with the feet a tenth above its lower edge. `place` holds where it is and how large, to save
    /// when this stops returning true. An older loader shows nothing.
    pub fn figure(&self, label: &str, texture: u32, view: &mut View, place: &mut Place) -> bool {
        if !self.has(offset_of!(raw::Host, figure)) {
            return false;
        }
        let label = c_text(label);
        // SAFETY: the loader has this function (checked above); the label, view and place live through the call.
        unsafe { (self.host.figure)(label.as_ptr(), texture, view, place) }
    }

    /// A heading for the controls that follow. An older loader shows it as text.
    pub fn section(&self, title: &str) {
        if !self.has_styled_controls() {
            return self.text(title);
        }
        // SAFETY: see above.
        unsafe { (self.host.section)(c_text(title).as_ptr()) }
    }

    /// One of several, as pills that wrap onto more rows. An empty label shows none. Returns whether `index` changed.
    pub fn pills(&self, label: &str, index: &mut usize, options: &[&str]) -> bool {
        if !self.has_styled_controls() {
            return self.choice(if label.is_empty() { "##pills" } else { label }, index, options);
        }
        let texts: Vec<_> = options.iter().map(|option| c_text(option)).collect();
        let pointers: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let label = (!label.is_empty()).then(|| c_text(label));
        let mut chosen = i32::try_from(*index).unwrap_or(-1);
        let count = i32::try_from(pointers.len()).unwrap_or(i32::MAX);
        // SAFETY: see above. The texts live through the call.
        let changed = unsafe {
            (self.host.pills)(label.as_ref().map_or(ptr::null(), |label| label.as_ptr()), &mut chosen, pointers.as_ptr(), count)
        };
        *index = usize::try_from(chosen).unwrap_or(*index);
        changed
    }

    /// One of several, as tiles of colour (`0xRRGGBB`) with the name in each. Returns whether `index` changed.
    pub fn swatches(&self, label: &str, index: &mut usize, options: &[(&str, u32)]) -> bool {
        let names: Vec<_> = options.iter().map(|(name, _)| *name).collect();
        if !self.has_styled_controls() {
            return self.choice(if label.is_empty() { "##swatches" } else { label }, index, &names);
        }
        let texts: Vec<_> = names.iter().map(|name| c_text(name)).collect();
        let pointers: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let colors: Vec<_> = options.iter().map(|(_, color)| *color).collect();
        let label = (!label.is_empty()).then(|| c_text(label));
        let mut chosen = i32::try_from(*index).unwrap_or(-1);
        let count = i32::try_from(pointers.len()).unwrap_or(i32::MAX);
        // SAFETY: see above. The names and colours are as many as `count`, and live through the call.
        let changed = unsafe {
            (self.host.swatches)(
                label.as_ref().map_or(ptr::null(), |label| label.as_ptr()),
                &mut chosen,
                pointers.as_ptr(),
                colors.as_ptr(),
                count,
            )
        };
        *index = usize::try_from(chosen).unwrap_or(*index);
        changed
    }

    /// One of several, as pictures with the name over each. Each picture is read when it first comes into sight. An
    /// older loader shows the names as pills. Returns whether one was tapped, which may be the chosen one again.
    pub fn cards(&self, label: &str, index: &mut usize, cards: &[Card<'_>]) -> bool {
        if !self.has(offset_of!(raw::Host, cards)) {
            let names: Vec<_> = cards.iter().map(|card| card.name).collect();
            return self.pills(label, index, &names);
        }
        let texts: Vec<_> = cards.iter().map(|card| c_text(card.name)).collect();
        let files: Vec<_> = cards.iter().map(|card| c_path(card.picture)).collect();
        let names: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let pictures: Vec<_> = files.iter().map(|file| file.as_ptr()).collect();
        let colors: Vec<_> = cards.iter().map(|card| card.color).collect();
        let label = (!label.is_empty()).then(|| c_text(label));
        let mut chosen = i32::try_from(*index).unwrap_or(-1);
        let count = i32::try_from(cards.len()).unwrap_or(i32::MAX);
        // SAFETY: see above. The names, pictures and colours are as many as `count`, and live through the call.
        let changed = unsafe {
            (self.host.cards)(
                label.as_ref().map_or(ptr::null(), |label| label.as_ptr()),
                &mut chosen,
                names.as_ptr(),
                pictures.as_ptr(),
                colors.as_ptr(),
                count,
            )
        };
        *index = usize::try_from(chosen).unwrap_or(*index);
        changed
    }

    /// A wide, lit button for the main thing a page does.
    pub fn action(&self, label: &str) -> bool {
        if !self.has_styled_controls() {
            return self.button(label);
        }
        // SAFETY: see above.
        unsafe { (self.host.action)(c_text(label).as_ptr()) }
    }

    /// The night sky and the winged orb over the whole screen, `amount` from 0 to 1, for as long as it is called in
    /// each draw. Touches still go through. An older loader shows nothing.
    pub fn veil(&self, amount: f32, title: &str, subtitle: &str) {
        if !self.has_styled_controls() {
            return;
        }
        let (title, subtitle) = (c_text(title), c_text(subtitle));
        // SAFETY: see above.
        unsafe { (self.host.veil)(amount, title.as_ptr(), subtitle.as_ptr()) }
    }

    /// Pages down the left of the window, each `(name, icon)`, and the chosen one beside them, drawn by `page`. See
    /// `skymod.h` for the icons the loader knows. `page` is given the chosen page. Returns whether `index` changed. An
    /// older loader shows tabs above it.
    pub fn rail<F: FnOnce(usize)>(&self, index: &mut usize, pages: &[(&str, &str)], page: F) -> bool {
        let names: Vec<_> = pages.iter().map(|(name, _)| *name).collect();
        if !self.has_styled_controls() {
            let changed = self.tabs(index, &names);
            page(*index);
            return changed;
        }
        struct Call<F> {
            page: Option<F>,
            /// The page the loader has chosen by the time it asks for it.
            chosen: *const i32,
            panic: Option<Box<dyn Any + Send>>,
        }
        // A panic must not unwind through the loader, so it is carried over and resumed on this side.
        unsafe extern "C" fn draw_page<F: FnOnce(usize)>(context: *mut c_void) {
            // SAFETY: `context` is the `Call<F>` below, which outlives the loader's call, and so does `chosen`.
            let call = unsafe { &mut *context.cast::<Call<F>>() };
            let chosen = usize::try_from(unsafe { *call.chosen }).unwrap_or(0);
            if let Some(page) = call.page.take() {
                call.panic = catch_unwind(AssertUnwindSafe(|| page(chosen))).err();
            }
        }
        let texts: Vec<_> = names.iter().map(|name| c_text(name)).collect();
        let icons: Vec<_> = pages.iter().map(|(_, icon)| c_text(icon)).collect();
        let name_pointers: Vec<_> = texts.iter().map(|text| text.as_ptr()).collect();
        let icon_pointers: Vec<_> = icons.iter().map(|text| text.as_ptr()).collect();
        let count = i32::try_from(name_pointers.len()).unwrap_or(i32::MAX);
        let mut chosen = i32::try_from(*index).unwrap_or(0);
        // One pointer for the loader to write and the page to read, so that neither borrow outlives the other.
        let chosen_at: *mut i32 = &raw mut chosen;
        let mut call = Call { page: Some(page), chosen: chosen_at, panic: None };
        // SAFETY: see above. The names, icons and `call` live through the call.
        let changed = unsafe {
            (self.host.rail)(
                chosen_at,
                name_pointers.as_ptr(),
                icon_pointers.as_ptr(),
                count,
                draw_page::<F>,
                (&raw mut call).cast(),
            )
        };
        *index = usize::try_from(chosen).unwrap_or(*index);
        if let Some(panic) = call.panic {
            resume_unwind(panic);
        }
        changed
    }

    /// Switches as tiles of light, three in a row. `on` is as long as `tiles`. Returns which one the user switched. An
    /// older loader shows toggles.
    pub fn tiles(&self, label: &str, tiles: &[Tile<'_>], on: &mut [bool]) -> Option<usize> {
        let count = tiles.len().min(on.len());
        if !self.has_styled_controls() {
            let mut switched = None;
            for (index, (tile, value)) in tiles.iter().zip(on.iter_mut()).enumerate() {
                if self.toggle(tile.name, tile.help, value) {
                    switched = Some(index);
                }
            }
            return switched;
        }
        let texts: Vec<_> = tiles[..count].iter().map(|tile| (c_text(tile.name), c_text(tile.icon), c_text(tile.help))).collect();
        let names: Vec<_> = texts.iter().map(|text| text.0.as_ptr()).collect();
        let icons: Vec<_> = texts.iter().map(|text| text.1.as_ptr()).collect();
        let helps: Vec<_> = texts.iter().map(|text| text.2.as_ptr()).collect();
        let colors: Vec<_> = tiles[..count].iter().map(|tile| tile.color).collect();
        let label = c_text(label);
        // SAFETY: see above. Every list has `count` entries, and all of them live through the call.
        let switched = unsafe {
            (self.host.tiles)(
                label.as_ptr(),
                on.as_mut_ptr(),
                names.as_ptr(),
                icons.as_ptr(),
                colors.as_ptr(),
                helps.as_ptr(),
                i32::try_from(count).unwrap_or(i32::MAX),
            )
        };
        usize::try_from(switched).ok()
    }

    /// A PNG, JPEG or WebP picture. The size is in pixels of the screen, of which a phone has about 1000 to 1400 from
    /// top to bottom. Returns whether it could be shown.
    pub fn image(&self, file: &Path, width: f32, height: f32) -> bool {
        let path = c_path(file);
        // SAFETY: see above.
        unsafe { (self.host.image)(path.as_ptr(), width, height) }
    }
}

fn c_path(file: &Path) -> CString {
    CString::new(file.as_os_str().as_bytes()).unwrap_or_default()
}
