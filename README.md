# Sea Shell

<img src="assets/icon.png" width="96" alt="">

A sea shell written in C++. It knows where you are, sings the sea in the colour of its shell, and remembers you.

It is a mod for Winglight. Get it there under Mods, "Get our mods", or add the `.skymod` file from the releases of
this repository. Like every mod, it starts switched off when the game opens: tick it in the menu to wake it.

It does what [Rusty Crab](https://github.com/Kiojeen/winglight-mod-crab) does, in C++ instead of Rust:

- a temper (Calm, Shy or Dramatic) that changes what it says,
- "Sing!", a loud call by your kid in the colour of the shell, checked with the game before it is made,
- "Where are we?", which asks the game for the level,
- a name, a coral tint, a picture of itself and its size, kept in its data folder along with how often it sang.

## Build

```sh
cmake -S . -B build/tests && cmake --build build/tests && ctest --test-dir build/tests   # the tests
ANDROID_NDK_HOME=/path/to/ndk sh build.sh                                                # makes build/seashell.skymod
```

| File | |
| --- | --- |
| `src/shell.hpp` | Its colour, its temper, and what it says |
| `src/game.hpp` | What it asks of the game, as scripts for its Lua |
| `src/settings.hpp` | What it remembers |
| `src/mod.cpp` | The window, the questions, and saving |
| `tests/tests.cpp` | The tests, run on the computer that builds it |

`sdk` is a copy of the Winglight SDK for C++ (from a6c8fa2), so nothing else is needed. To use a newer one, replace the
folder. `sdk/making-mods.md` explains how mods are made.

## Release

Raise the version in `mod.json`, then push a tag with the same number: `git tag v0.1.0 && git push origin v0.1.0`.
GitHub builds the mod and publishes it, and the app offers it as an update.
