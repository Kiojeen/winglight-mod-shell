# Making mods

A mod is an arm64 library and a `mod.json`, packed into one `.skymod` file. The quickest start is to copy a template
from the SDK: `templates/cpp` or `templates/rust`. `build.sh` in each builds and packs it.

## mod.json

```json
{
    "id": "your.name.mod",
    "name": "My mod",
    "version": "1.0.0",
    "author": "You",
    "description": "One sentence about what it does.",
    "library": "libmymod.so",
    "icon": "assets/icon.png"
}
```

`id` never changes: it is how an update finds the mod it replaces. It has 2 to 64 characters from a-z, 0-9, dot, dash
and underscore. `icon` is optional. Everything in an `assets` folder next to `mod.json` is packed too, except `.svg`
files: the app and the game show PNG, JPEG and WebP.

## What is called when

| | |
| --- | --- |
| load (the constructor in C++) | Once, when the mod is on and the game starts, or when it is turned on for the first time while playing |
| `draw` | Every frame while the mod is on, also while its window is hidden |
| `enabled_changed` | When the mod is turned off in the game, and when it is turned on again. Not the first time, which is what load is for, and not when the game ends |

Nothing tells a mod that the game ends, because Android can end it at any moment. Save when something changes.

## C++

```cpp
#include "skymod/skymod.hpp"

namespace {

skymod::hook<int(int)> on_jump;

int higher_jump(int height) { return on_jump(height * 2); }

struct my_mod {
    explicit my_mod(skymod::context loader) {
        on_jump.install(loader, {.name = "Jump", .symbol = "the_function_name"}, higher_jump);
    }
    void draw(const skymod::ui& ui) {
        ui.window("My mod", [&] { ui.text("Jumping twice as high"); });
    }
};

}  // namespace

SKYMOD_EXPORT_MOD(my_mod)
```

Add `include` to the include path. The flags to build with are in `templates/cpp/CMakeLists.txt`. Throwing
from the constructor refuses to run, and the user sees the message.

## Rust

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
skymod = { path = "path/to/the/sdk/rust/skymod" }
```

```rust
use skymod::{Hook, Loader, Mod, Result, Target, Ui};

type Jump = unsafe extern "C" fn(i32) -> i32;
static ON_JUMP: Hook<Jump> = Hook::new();

unsafe extern "C" fn higher_jump(height: i32) -> i32 {
    // SAFETY: calls the game's function the way the game does.
    unsafe { ON_JUMP.original()(height * 2) }
}

struct MyMod;

impl Mod for MyMod {
    fn load(loader: &Loader) -> Result<Self> {
        let target = Target { name: "Jump", symbol: Some("the_function_name"), ..Default::default() };
        // SAFETY: the signature is the one the function has in the game.
        unsafe { ON_JUMP.install(loader, &target, higher_jump)? };
        Ok(Self)
    }
    fn draw(&mut self, ui: &Ui) {
        ui.window("My mod", || ui.text("Jumping twice as high"));
    }
}

skymod::export!(MyMod);
```

Do not panic inside a hook: the game would close. A panic in `load` or `draw` only turns the mod off.

Any other language works too, as long as it can export a C function. `include/skymod/skymod.h` is the whole
interface.

## The window and the orb

Open your window with `window` in every draw. It is hidden each time the game starts, and the tick in the menu shows it.
Call `orb` in every draw too, and your mod gets a floating button for that: the user can drag it anywhere, and a tap
shows or hides your window. It is the app's own orb unless you give it a picture.

The user can drag your window off any edge of the screen, out of the way of the game, by its header or any empty part of
it. A small piece always stays, and once the header is gone, your orb (or an arrow, for a window without one) waits at
the edge: a tap brings the whole window back. So does showing it again from the menu. Your window has a × beside its −. The − shrinks it back into the orb, and the × closes it, which
turns your mod off just as taking away its tick in the menu does: `enabled_changed(false)` is called. A control is
pressed only by a tap: a finger that starts on it and then drags, to scroll for example, presses nothing.

```cpp
void draw(const skymod::ui& ui) {
    ui.orb();                                             // or ui.orb(loader.package_folder() / "assets/icon.png")
    ui.window("My mod", [&] {
        ui.tabs(page_, std::array{"Colours", "Sounds"});  // pages of a window
        if (ui.toggle("Rain", rain_, "What the (?) says")) apply();
        ui.slider("Strength", strength_, 0.0F, 1.0F);
        if (ui.edited()) apply();                         // once the finger lets go, not at every step
    });
}
```

More for your window:

| C++ | Rust | |
| --- | --- | --- |
| `ui.text("{} clicks", clicks)` | `ui.text(format!("{clicks} clicks"))` | The log takes values in the same way |
| `ui.text_colored(0xFF9A7A, "No")` | `ui.text_colored(0xFF9A7A, "No")` | A colour, as red, green and blue |
| `ui.disabled(busy, [&] { ... })` | `ui.disabled(busy, \|\| { ... })` | Greys out what is inside, if `busy` |
| `ui.choose("Size", size, {{size::small, "Small"}, {size::large, "Large"}})` | `ui.choose("Size", &mut size, &[(Size::Small, "Small"), (Size::Large, "Large")])` | One of several values. `choice` does the same with an index |
| `ui.cards("Place", place, std::array{skymod::ui::card{"Cave", file}, ...})` | `ui.cards("Place", &mut place, &[Card { name: "Cave", picture: &file, color: 0x3480F0 }, ...])` | One of several, as pictures of 16:9 with the name over each, best about 480 by 270. Returns true also when the chosen one is tapped again. An older version of the app shows the names |
| `ui.image(file, 200, 200)` | `ui.image(&file, 200.0, 200.0)` | In pixels of the screen, of which a phone has about 1000 to 1400 from top to bottom |

**Join controls with `|`, not `||`.** `ui.checkbox(...) || ui.slider(...)` does not even draw the slider in a frame in
which the box is ticked, so the window flickers. The same goes for an early `return` in the middle of a window.

`tabs`, `toggle` and `slider` look like the menu. In an older version of the app the new controls fall back to plain
ones, and there is no orb.

### A figure over the game

`figure` shows a picture your mod renders with OpenGL ES 3, such as a model, straight over the game and without a
window. Dragging it turns it, dragging the ring at its feet moves it, and a double tap turns it back. Draw what is turned
by `view` into a square picture of `view.width` by `view.height` with nothing behind it (alpha 0), with the feet a tenth
above its lower edge. Call it in every draw, before your windows. Light Orb's 3D avatar stands on it.

| C++ | Rust |
| --- | --- |
| `ui.figure("kid", texture, view_, place_);` | `ui.figure("kid", texture, &mut self.view, &mut self.place);` |

`place` says where it stands and how tall it is. Start from zeros (`Place::default()`), and save it to have the figure at
the same spot next time. With `let_touches_through`, touches reach the game behind it. Winglight 0.5.0 and newer have it.

### The look of your window

Your window has Dear ImGui's own dark look, so that you can make anything of it. To have the look of the app's menu
instead, with its dark glass, blue light and night sky, ask for it once while loading:

| C++ | Rust |
| --- | --- |
| `loader.use_winglight_style();` | `loader.use_winglight_style(true);` |

The user may want your window larger, or its text. Put sliders for it on a settings page of your own, and hand the values
over when one is let go. Each is a multiple of what the user chose for the whole menu: `text` (0.7 to 1.8), `size`, which
is how much a window shows at once (0.7 to 1.6), and `opacity` of the glass (0.1 to 1). Winglight 0.5.0 and newer.

| C++ | Rust |
| --- | --- |
| `loader.set_window_look({.text = 1.2F, .size = 1, .opacity = 0.8F});` | `loader.set_window_look(WindowLook { text: 1.2, opacity: 0.8, ..Default::default() });` |

Either way you can change ImGui's colours and sizes for what you draw next, and take them back after. Colours are
`0xRRGGBB` with an alpha from 0 to 1, sizes are in dp. The names are ImGui's: `SKYMOD_COLOR_BUTTON` and
`StyleColor::Button` are `ImGuiCol_Button`, `SKYMOD_STYLE_FRAME_ROUNDING` and `StyleVar::FrameRounding` are
`ImGuiStyleVar_FrameRounding`; `skymod.h` lists them all.

```cpp
ui.push_color(SKYMOD_COLOR_BUTTON, 0xC03030);           // a red button
ui.push_style(SKYMOD_STYLE_FRAME_ROUNDING, 6);
const bool stop = ui.button("Stop");
ui.pop_style();
ui.pop_color();
ui.with_color(SKYMOD_COLOR_TEXT, 0xFFD060, [&] { ui.text("Gold"); });  // only for what is inside
```

```rust
ui.push_style_color(StyleColor::Button, 0xC03030, 1.0);
ui.push_style_var(StyleVar::FramePadding, 12.0, 6.0);  // sizes with two values take both
let stop = ui.button("Stop");
ui.pop_style_var(1);
ui.pop_style_color(1);
ui.with_style_color(StyleColor::Text, 0xFFD060, 1.0, || ui.text("Gold"));
```

What is left changed when a window (or a rail's page) ends, or at the end of `draw`, is taken back for you, so it never
reaches another window or another mod. These change ImGui's
own parts: windows, buttons, checkboxes, lists, text and the like. The controls of the menu (`toggle`, `tabs`, `pills`,
`swatches`, `cards`, `action`, `rail`, `tiles`, `view3d`, `figure` and the orb) keep their light in either look; leave them out, or draw
your own with `image`, for a look that is all yours. An older version of the app has only the menu's look, and ignores
the rest.

## Settings

`settings` keeps values as lines of `name = value`, which are easy to read and to repair by hand:

```cpp
skymod::settings settings_{loader_.data_folder() / "settings.txt"};

rain_ = settings_.get("rain", false);  // the second is for when there is none yet
settings_.set("rain", rain_);
settings_.save();                      // does nothing if nothing changed
```

```rust
let mut settings = Settings::open(loader.data_folder().join("settings.txt"))?;
let rain = settings.get("rain", false);
settings.set("rain", rain);
settings.save()?;
```

A value that no longer fits its type counts as missing. A crash while saving leaves the old file. After a slider or text
field, save when `edited` says so.

## Finding a function

Give a `symbol` if the function has one, or a `pattern` of its machine code such as `FD 7B ?? A9`, or both. The mod
runs only if the place is certain: a pattern that matches twice is refused, not guessed.

Once a function was found, the loader remembers what it looks like. If a game update breaks the symbol or the pattern,
the loader searches for the function itself. The Log page of the menu says so.

## Lua

The game has a Lua 5.2 engine. `run_lua` runs a script in it as soon as the game allows, and hands you what it printed
and returned:

```rust
context.run_lua("_VERSION", move |answer| match answer {
    Ok(text) => context.info(format!("the game has {text}")),
    Err(error) => context.warning(error),
});
```

```cpp
loader.run_lua("_VERSION", [loader](const skymod::lua_answer& answer) { loader.info(answer.text); });
```

The answer arrives on a thread of the game, so be quick there and guard what you share with `draw`. If the game never
uses Lua again, there is none. In C, check `SKYMOD_HAS(host, run_lua)` first. Try scripts out with the console described
in [tools.md](tools.md).

`ask_lua` takes care of both: ask once, then look for the answer in every draw. After a while (10 seconds if you do not say how long in C++) it
ends with an error that is `late`. The game may still run the script after that, so leave a switch as it is then.

```cpp
if (ui.button("Where am I?")) question_ = loader_.ask_lua("sky.level()");  // std::optional<skymod::lua_question>
if (question_) {
    if (const auto answer = question_->poll()) place_ = answer->ok ? answer->text : answer->problem().message;
}
```

```rust
if ui.button("Where am I?") {
    self.question = Some(self.context.ask_lua("sky.level()", Duration::from_secs(10)));  // Option<Question>
}
if let Some(answer) = self.question.as_mut().and_then(Question::poll) {
    self.place = answer.unwrap_or_else(|error| error.message);
}
```

An error comes in parts: `message`, the `line` of the script, what it `printed` before, and the `trace` of calls. With
`run_lua` you get them from `answer.problem()` in C++ and `LuaError::from(error)` in Rust.

### Effects of the game

The game has well over a thousand effects, which it calls events: filters, weather, calls, looks. Each is a table of its
name in Lua, and its `__vars` lists the fields. Used by hand they crash the game easily, so scripts have `sky`:

| | |
| --- | --- |
| `sky.can(name, fields)` | Whether this version of the game has the effect and these fields, and why not |
| `sky.start(name, fields)` | Starts one that ends by itself, such as a call |
| `sky.hold(name, fields)` | Starts one that stays until `sky.stop(name)`, and brings it back in the next level |
| `sky.keep(name, fields, undo)` | For one that changes something and is over at once. Does it again in every next level, and once with the fields in `undo` when it stops |
| `sky.stop(name)`, `sky.held(name)` | Ends what your mod holds or keeps, and asks for it |
| `sky.level()` | The name of the level, or `nil` while there is none |
| `sky.constants(prefix)` | The game's numbers whose names start like this, such as `kFilterType_` |
| `sky.call(name, ...)` | Calls a function of the game that wants the game first |

```lua
sky.hold("CameraDesaturationEffect", { filterType = "kFilterType_Infrared" })
sky.start("AvatarDoShout", { intensity = "kShoutIntensity_Large", color = { 1, 0.7, 0.2 } })
sky.keep("SetCloudsEnabled", { enableClouds = false }, { enableClouds = true })
```

Fields you leave out get the game's own defaults, and constants are given by name, so numbers that change in an update
do not matter. Everything your mod holds ends when it is turned off.

**Hold an effect that stays.** Some end by themselves, and the game frees those. Since 0.4.1 the loader notices and leaves
them alone: stopping one later is safe, and it starts again in the next level. Touching one yourself still crashes the
game. To find out, start it from the console, keep it in a global, and ask `event:GetEnabled()` twice within a second or
two: `false` both times means it was over at once, and is one for `start` or `keep`.

## Rules

- Hook and patch from `load` or `draw` only.
- Save files in the data folder. It is kept when the mod is updated.
- Two mods can hook the same function. They cannot patch the same bytes: the second one is refused.
- A patch of one aligned instruction is safe while the game runs. Use longer ones only where it cannot be running.

## Test on your PC

Starting the game for every change is slow. Keep what your mod decides apart from what it draws, and test that part on
the PC, where neither the game nor the app is needed.

- **Rust:** `cargo test` builds for the PC and runs your `#[test]` functions. `Settings` and `LuaError` work there too.
  A `Context` or a `Ui` exists only in the game, so give your functions the values they need instead.
- **C++:** put it in a header and write a small program that includes it. `skymod.hpp` compiles on a PC with C++20.

A script for the game can be tried in the Lua console, or on a PC with `lua5.2` and tables that stand in for the game's.

## Pack and try it

```sh
python3 tools/pack.py folder/with/mod.json libmymod.so -o mymod.skymod
```

Send the file to the phone and open it with the app. Messages from the mod are on the Log page of the menu. If the mod
crashes the game, the app says so, turns only that mod off, and shows the address inside its library.
