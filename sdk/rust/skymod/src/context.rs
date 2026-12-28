use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::mem::offset_of;
use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr;
use std::time::Duration;

use crate::lua::Question;
use crate::raw;

/// Why something did not work, in words the user can read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    /// An error with a message of your own.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

/// The result of anything that can go wrong in a mod.
pub type Result<T> = std::result::Result<T, Error>;

/// A function in the game, described so it can be found again after an update.
///
/// Give a symbol, a pattern, or both.
#[derive(Debug, Clone, Copy, Default)]
pub struct Target<'a> {
    /// Unique within your mod, and shown to the user.
    pub name: &'a str,
    /// The name it is exported under.
    pub symbol: Option<&'a str>,
    /// arm64 code such as `"FD 7B ?? A9"`, where `??` matches anything.
    pub pattern: Option<&'a str>,
    /// Bytes from the start of the match to the start of the function.
    pub pattern_offset: i32,
    /// The library it is in. The game's main one if not given.
    pub library: Option<&'a str>,
}

/// One of the loader's styles for the whole picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenStyle {
    /// Such as "Oil paint".
    pub name: String,
    /// Such as "Painted", for keeping similar ones together.
    pub group: String,
    /// What it looks like, in a sentence.
    pub description: String,
    /// `0xRRGGBB` that stands for it.
    pub color: u32,
}

/// The loader, as seen by one mod. Cheap to copy, and usable from any thread.
#[derive(Clone, Copy)]
pub struct Context {
    myself: *mut raw::Myself,
    host: &'static raw::Host,
}

// SAFETY: the loader's record of a mod lives until the game ends, and the loader synchronises everything a `Context`
// offers. What it does not synchronise is only on `Loader`.
unsafe impl Send for Context {}
// SAFETY: as above.
unsafe impl Sync for Context {}

impl Context {
    /// # Safety
    /// Both must come from the loader's call to `load`.
    pub(crate) unsafe fn new(myself: *mut raw::Myself, host: &'static raw::Host) -> Self {
        Self { myself, host }
    }

    /// A context for Rust code inside a mod made in another language, such as a library linked into a C++ mod.
    ///
    /// # Safety
    /// `myself` and `host` must be what the loader gave that mod's `load`, and `host` must not be null.
    pub unsafe fn from_raw(myself: *mut raw::Myself, host: *const raw::Host) -> Self {
        // SAFETY: the caller passes the loader's table, which lives until the game ends.
        unsafe { Self::new(myself, &*host) }
    }

    pub(crate) fn host(self) -> &'static raw::Host {
        self.host
    }

    /// A folder for files that are kept when the mod is updated.
    pub fn data_folder(self) -> PathBuf {
        // SAFETY: `myself` is valid, and the loader returns a string that outlives this call.
        PathBuf::from(unsafe { text_from((self.host.data_dir)(self.myself)) })
    }

    /// The mod's own folder, with the files from its package.
    pub fn package_folder(self) -> PathBuf {
        // SAFETY: as in `data_folder`.
        PathBuf::from(unsafe { text_from((self.host.package_dir)(self.myself)) })
    }

    /// The game's version, such as `"0.35.6"`.
    pub fn game_version(self) -> String {
        // SAFETY: as in `data_folder`.
        unsafe { text_from((self.host.game_version)(self.myself)) }
    }

    /// Writes a line to the log, which the user can read in the game. For one with values in it, use
    /// `context.info(format!("{clicks} clicks"))`.
    pub fn info(self, message: impl fmt::Display) {
        self.log(raw::LOG_INFO, message);
    }

    /// Writes a warning to the log.
    pub fn warning(self, message: impl fmt::Display) {
        self.log(raw::LOG_WARNING, message);
    }

    /// Writes an error to the log.
    pub fn error(self, message: impl fmt::Display) {
        self.log(raw::LOG_ERROR, message);
    }

    /// # Safety
    /// Must be called from one of the loader's calls to the mod.
    pub(crate) unsafe fn fail(self, reason: &str) -> raw::Status {
        // SAFETY: `myself` is valid and the text lives through the call.
        unsafe { (self.host.fail)(self.myself, c_text(reason).as_ptr()) }
    }

    fn log(self, level: i32, message: impl fmt::Display) {
        // SAFETY: `myself` is valid and the text lives through the call.
        unsafe { (self.host.log)(self.myself, level, c_text(&message.to_string()).as_ptr()) }
    }

    /// Gives your windows the look of the app's menu: dark glass, blue light and a night sky. Without it they have
    /// Dear ImGui's own dark look, for you to make anything of with [`Ui::push_style_color`](crate::Ui::push_style_color)
    /// and [`Ui::push_style_var`](crate::Ui::push_style_var). Best called from [`Mod::load`](crate::Mod::load). An older
    /// loader has only the menu's look.
    pub fn use_winglight_style(self, use_it: bool) {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, use_winglight_style) + size_of::<usize>() {
            return;
        }
        // SAFETY: `myself` is valid, and the loader has this function (checked above).
        unsafe { (self.host.use_winglight_style)(self.myself, use_it) }
    }

    /// How large your windows are and how much of the game shows through them, for a settings page of your own. Call it
    /// when a slider is let go (see [`Ui::edited`](crate::Ui::edited)), for it moves the slider too. An older loader
    /// ignores it.
    pub fn set_window_look(self, look: raw::WindowLook) {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, set_window_look) + size_of::<usize>() {
            return;
        }
        // SAFETY: `myself` is valid, the loader has this function (checked above) and copies the look.
        unsafe { (self.host.set_window_look)(self.myself, &raw const look) }
    }

    /// Presses and releases a button. Codes are Android key codes, such as 96 for gamepad A.
    pub fn press_button(self, key_code: i32) {
        // SAFETY: takes any value, from any thread.
        unsafe { (self.host.press_button)(key_code) }
    }

    /// Moves the camera closer, or further away when negative.
    pub fn scroll_camera(self, amount: f32) {
        // SAFETY: takes any value, from any thread.
        unsafe { (self.host.scroll_camera)(amount) }
    }

    /// Changes how the camera follows a finger. 1.0 and `false` is how the game does it, and
    /// what it goes back to when the mod is turned off.
    pub fn set_look(self, speed: f32, invert_vertical: bool) {
        // SAFETY: takes any value, from any thread.
        unsafe { (self.host.set_look)(speed, invert_vertical) }
    }

    /// The loader's styles for the whole picture, as name, group, description and a colour that stands for each.
    /// Empty when the game draws in a way they cannot work with.
    pub fn screen_styles(self) -> Vec<ScreenStyle> {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, set_screen_style) + size_of::<usize>() {
            return Vec::new();
        }
        let mut first = ptr::null();
        // SAFETY: the loader sets `first` to as many styles as it returns, which live until the game ends.
        let count = unsafe { (self.host.screen_styles)(&mut first) };
        let count = usize::try_from(count).unwrap_or(0);
        if first.is_null() || count == 0 {
            return Vec::new();
        }
        // SAFETY: as above.
        let styles = unsafe { std::slice::from_raw_parts(first, count) };
        styles
            .iter()
            .map(|style| ScreenStyle {
                // SAFETY: the loader's texts are never null and end in a zero byte.
                name: unsafe { text_from(style.name) },
                group: unsafe { text_from(style.group) },
                description: unsafe { text_from(style.description) },
                color: style.color,
            })
            .collect()
    }

    /// Which OpenGL context the menu draws in: 1 for the first, one more each time its surface is made again (the
    /// screen turns, or the game comes back to the front). 0 from a loader too old to say.
    ///
    /// OpenGL names made under an earlier one are gone and may already belong to someone else: forget them without
    /// deleting them (`std::mem::forget`), then make new ones.
    pub fn graphics_generation(self) -> u32 {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, graphics_generation) + size_of::<usize>() {
            return 0;
        }
        // SAFETY: the loader has this function (checked above), and it takes nothing.
        unsafe { (self.host.graphics_generation)() }
    }

    /// Shows one of [`Context::screen_styles`] at `strength` from 0 to 1, or none. It goes back to none when the mod
    /// is turned off.
    pub fn set_screen_style(self, index: Option<usize>, strength: f32) -> Result<()> {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, set_screen_style) + size_of::<usize>() {
            return if index.is_some() { Err(Error::new("needs a newer version of the app")) } else { Ok(()) };
        }
        let chosen = index.and_then(|index| i32::try_from(index).ok()).unwrap_or(-1);
        // SAFETY: `myself` is valid, and the loader takes any index.
        let status = unsafe { (self.host.set_screen_style)(self.myself, chosen, strength) };
        if status == raw::OK {
            return Ok(());
        }
        // SAFETY: as above, and the loader never returns null here.
        Err(Error(unsafe { text_from((self.host.last_error)(self.myself)) }))
    }

    /// Runs a script in the game's own Lua as soon as the game allows it, and does not wait. An expression gives its
    /// value without `return`.
    ///
    /// `done` gets what the script printed and returned. It is called on a thread of the game, so it must be quick:
    /// store the answer or send it through a channel. If the game never uses Lua again it is not called.
    ///
    /// ```no_run
    /// # fn ask(context: skymod::Context) {
    /// context.run_lua("_VERSION", move |answer| match answer {
    ///     Ok(text) => context.info(format!("the game has {text}")),
    ///     Err(error) => context.warning(error),
    /// });
    /// # }
    /// ```
    pub fn run_lua(self, script: &str, done: impl FnOnce(Result<String>) + Send + 'static) {
        if (self.host.struct_size as usize) < offset_of!(raw::Host, run_lua) + size_of::<usize>() {
            return done(Err(Error::new("needs a newer version of the loader")));
        }
        let call = Box::into_raw(Box::new(LuaCall { context: self, done: Box::new(done) }));
        // SAFETY: the loader has this function, copies the script, and hands `call` to `lua_done` at most once.
        unsafe { (self.host.run_lua)(self.myself, c_text(script).as_ptr(), Some(lua_done), call.cast()) }
    }

    /// The same, for an answer you wait for in [`draw`](crate::Mod::draw). Without one after `timeout` the question
    /// ends with an error.
    ///
    /// ```no_run
    /// # use std::time::Duration;
    /// # struct MyMod { context: skymod::Context, question: Option<skymod::Question>, place: String }
    /// # impl MyMod { fn draw(&mut self, ui: &skymod::Ui) {
    /// if ui.button("Where am I?") {
    ///     self.question = Some(self.context.ask_lua("sky.level()", Duration::from_secs(10)));
    /// }
    /// if let Some(answer) = self.question.as_mut().and_then(|question| question.poll()) {
    ///     self.place = answer.unwrap_or_else(|error| error.message);
    /// }
    /// # } }
    /// ```
    pub fn ask_lua(self, script: &str, timeout: Duration) -> Question {
        let (question, answers) = Question::new(timeout);
        // Fails only if nobody waits any more.
        self.run_lua(script, move |answer| drop(answers.send(answer)));
        question
    }
}

struct LuaCall {
    context: Context,
    done: Box<dyn FnOnce(Result<String>) + Send>,
}

/// # Safety
/// `call` must be a [`LuaCall`] from [`Context::run_lua`] that was not used yet, and `text` a string.
unsafe extern "C" fn lua_done(call: *mut c_void, ok: bool, text: *const c_char) {
    // SAFETY: promised by the caller.
    let (call, text) = unsafe { (Box::from_raw(call.cast::<LuaCall>()), text_from(text)) };
    let LuaCall { context, done } = *call;
    let answer = if ok { Ok(text) } else { Err(Error(text)) };
    // A panic must not reach the game.
    if catch_unwind(AssertUnwindSafe(|| done(answer))).is_err() {
        context.error("it had an error while handling an answer from Lua");
    }
}

/// The loader while it loads your mod: a [`Context`] that can also find and change the game's code.
pub struct Loader {
    context: Context,
    not_send: PhantomData<*const ()>,
}

impl Deref for Loader {
    type Target = Context;

    fn deref(&self) -> &Context {
        &self.context
    }
}

impl Loader {
    pub(crate) fn new(context: Context) -> Self {
        Self { context, not_send: PhantomData }
    }

    /// The part to keep for later.
    pub fn context(&self) -> Context {
        self.context
    }

    /// Finds a function in the game.
    pub fn find(&self, target: &Target) -> Result<*mut c_void> {
        let name = c_text(target.name);
        let [library, symbol, pattern] =
            [target.library, target.symbol, target.pattern].map(|value| value.map(c_text));
        let wanted = raw::Target {
            struct_size: size_of::<raw::Target>() as u32,
            name: name.as_ptr(),
            library: pointer_to(&library),
            symbol: pointer_to(&symbol),
            pattern: pointer_to(&pattern),
            pattern_offset: target.pattern_offset,
        };
        let mut address = ptr::null_mut();
        // SAFETY: `wanted` and the strings it points to live through the call.
        self.check(unsafe { (self.host.find)(self.myself, &wanted, &mut address) })?;
        Ok(address)
    }

    /// Replaces bytes in the game. They are restored when the mod is turned off.
    ///
    /// # Safety
    /// `address` must point to at least `bytes.len()` bytes of the game, and the new bytes must make sense there.
    pub unsafe fn patch(&self, address: *mut c_void, bytes: &[u8]) -> Result<()> {
        // SAFETY: promised by the caller.
        self.check(unsafe { (self.host.patch)(self.myself, address, bytes.as_ptr().cast(), bytes.len()) })
    }

    /// # Safety
    /// `target` must be the start of a function and `detour` one with the same signature. `original` must stay valid
    /// until the game ends.
    pub(crate) unsafe fn hook(&self, target: *mut c_void, detour: *mut c_void, original: *mut *mut c_void) -> Result<()> {
        // SAFETY: promised by the caller.
        self.check(unsafe { (self.host.hook)(self.myself, target, detour, original) })
    }

    fn check(&self, status: raw::Status) -> Result<()> {
        if status == raw::OK {
            return Ok(());
        }
        // SAFETY: `myself` is valid, and the loader never returns null here.
        Err(Error(unsafe { text_from((self.host.last_error)(self.myself)) }))
    }
}

fn pointer_to(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(ptr::null(), |text| text.as_ptr())
}

/// Text for C, which ends at the first zero byte.
pub(crate) fn c_text(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

/// # Safety
/// `text` must point to a string that ends in a zero byte.
unsafe fn text_from(text: *const c_char) -> String {
    // SAFETY: promised by the caller.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::entry::tests::host_with;

    fn ask(change: impl FnOnce(&mut raw::Host), done: impl FnOnce(Result<String>) + Send + 'static) {
        // SAFETY: the test host accepts a null record.
        unsafe { Context::new(ptr::null_mut(), host_with(change)) }.run_lua("1 + 1", done);
    }

    fn answer_to(change: impl FnOnce(&mut raw::Host)) -> Option<Result<String>> {
        let answer = Arc::new(Mutex::new(None));
        let kept = Arc::clone(&answer);
        ask(change, move |given| *kept.lock().unwrap() = Some(given));
        answer.lock().unwrap().take()
    }

    fn with_lua(host: &mut raw::Host, run: unsafe extern "C" fn(*const raw::Myself, *const c_char, Option<raw::LuaDone>, *mut c_void)) {
        host.struct_size = size_of::<raw::Host>() as u32;
        host.run_lua = run;
    }

    unsafe extern "C" fn repeat(_: *const raw::Myself, script: *const c_char, done: Option<raw::LuaDone>, call: *mut c_void) {
        // SAFETY: as the loader does it.
        unsafe { done.unwrap()(call, true, script) }
    }
    unsafe extern "C" fn refuse(_: *const raw::Myself, _: *const c_char, done: Option<raw::LuaDone>, call: *mut c_void) {
        // SAFETY: as the loader does it.
        unsafe { done.unwrap()(call, false, c"no Lua".as_ptr()) }
    }

    #[test]
    fn lua_answers_and_problems_come_back() {
        assert_eq!(answer_to(|host| with_lua(host, repeat)), Some(Ok("1 + 1".to_owned())));
        assert_eq!(answer_to(|host| with_lua(host, refuse)), Some(Err(Error::new("no Lua"))));
    }

    #[test]
    fn an_older_loader_is_not_asked_for_lua() {
        let answer = answer_to(|host| host.struct_size = offset_of!(raw::Host, run_lua) as u32);
        assert_eq!(answer, Some(Err(Error::new("needs a newer version of the loader"))));
    }

    #[test]
    fn a_panic_after_lua_stays_in_the_mod() {
        ask(|host| with_lua(host, repeat), |_| panic!("in the answer"));
    }
}
