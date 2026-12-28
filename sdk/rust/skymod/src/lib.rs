//! Write mods for the Sky mod loader.
//!
//! ```no_run
//! use skymod::{Loader, Mod, Result, Ui};
//!
//! struct Hello {
//!     clicks: u32,
//! }
//!
//! impl Mod for Hello {
//!     fn load(_loader: &Loader) -> Result<Self> {
//!         Ok(Self { clicks: 0 })
//!     }
//!
//!     fn draw(&mut self, ui: &Ui) {
//!         ui.window("Hello", || {
//!             if ui.button("Click me") {
//!                 self.clicks += 1;
//!             }
//!             ui.text(format!("{} clicks", self.clicks));
//!         });
//!     }
//! }
//!
//! skymod::export!(Hello);
//! ```

mod context;
#[doc(hidden)]
pub mod entry;
mod hook;
mod lua;
pub mod raw;
mod settings;
mod style;
mod ui;

pub use context::{Context, Error, Loader, Result, ScreenStyle, Target};
pub use hook::{Function, Hook};
pub use lua::{LuaError, Question};
pub use settings::Settings;
pub use style::{StyleColor, StyleVar};
pub use ui::{Card, Place, Tile, Ui, View};
pub use raw::WindowLook;

/// A mod. One value is created when the user first turns it on, and it is kept until the game ends.
pub trait Mod: Sized + Send + 'static {
    /// Find and hook what the mod needs. An error keeps the mod off and is shown to the user.
    fn load(loader: &Loader) -> Result<Self>;

    /// Called every frame while the mod is on.
    fn draw(&mut self, _ui: &Ui) {}

    /// The user turned the mod off in the game, or on again. Turning it on for the first time calls
    /// [`load`](Self::load) instead, and the end of the game calls nothing. Hooks are switched by the loader.
    fn enabled_changed(&mut self, _enabled: bool) {}
}

/// Makes a type that implements [`Mod`] the mod of this library.
#[macro_export]
macro_rules! export {
    ($type:ty) => {
        const _: () = {
            static MOD: $crate::entry::Slot<$type> = $crate::entry::Slot::new();

            impl $crate::entry::Exported for $type {
                fn slot() -> &'static $crate::entry::Slot<Self> {
                    &MOD
                }
            }

            static DEFINITION: $crate::raw::Definition = $crate::entry::definition::<$type>();

            #[unsafe(no_mangle)]
            extern "C" fn skymod_entry() -> *const $crate::raw::Definition {
                &DEFINITION
            }
        };
    };
}
