# Sea Shell

<img src="assets/icon.png" width="96" alt="The Sea Shell icon">

Sea Shell is a mod for [Winglight](https://github.com/Kiojeen/winglight), the mod loader for *Sky: Children of the
Light* on Android. It is a sea shell written in C++. It knows where you are, sings the sea in the colour of its shell,
and remembers you.

It does what [Rusty Crab](https://github.com/Kiojeen/winglight-mod-crab) does, in C++ instead of Rust, so it is a good
example of a mod in C++.

Author: [Kiojeen](https://github.com/Kiojeen)

## What it does

When you tick it in the menu inside the game, it opens a window with:

- **Sing!**: your kid makes a loud call in the colour of the shell. The mod checks with the game that the call is
  possible before making it.
- **Where are we?**: asks the game for the name of the level.
- **Temper**: Calm, Shy or Dramatic. It changes what the shell says.
- **Name**, **Coral** (a tint for the shell), **Show the shell** and **Size**.

It keeps its settings and how often it sang in `settings.txt` in its own data folder, so they are still there next
time.

## What you need

| Tool | Version | Why |
| --- | --- | --- |
| CMake | 3.22 or newer | Builds the tests and the mod |
| A C++23 compiler for your computer | GCC 13 or Clang 18, or newer (CI uses both, on Ubuntu 24.04) | Builds and runs the tests |
| Android NDK | 28.2.13676358 (the one CI uses) | Builds the mod for Android 11 (API 30) and newer |
| Python | 3 | `sdk/tools/pack.py` packs the `.skymod`. It only uses the standard library. |

You can install the NDK with Android Studio (SDK Manager → SDK Tools → NDK) or on the command line:

```sh
sdkmanager --install "ndk;28.2.13676358"
```

The folder `sdk` is a copy of the Winglight SDK (from Winglight commit `9ba16c0`), so you don't need the
Winglight project itself. To use a newer SDK, replace the folder with a newer copy, or point CMake at another one with
`-DSKYMOD_SDK=/path/to/sdk`.

## Build

```sh
# Build and run the tests on your computer
cmake -S . -B build/tests -DCMAKE_BUILD_TYPE=Debug
cmake --build build/tests
ctest --test-dir build/tests --output-on-failure

# Build the mod for the phone and pack it
ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/28.2.13676358 sh build.sh
```

The test build also compiles `src/mod.cpp` with the same strict warnings (`-Werror`), so most mistakes show up without
the NDK. To test with a certain compiler, set `CXX`, for example `CXX=clang++ cmake -S . -B build/tests-clang`.

`build.sh` builds `libseashell.so` for arm64 (`arm64-v8a`, Android API 30) and packs it with `mod.json` and `assets`
into `build/seashell.skymod`. It leaves out `assets/icon.svg`, because the app shows only PNG, JPEG and WebP pictures.
The SVG is just what the icon was drawn from.

## Install and try it

1. Copy `build/seashell.skymod` to the phone, for example:

   ```sh
   adb push build/seashell.skymod /sdcard/Download/
   ```

2. In Winglight, open the **Mods** tab and press **+** (Add a mod). Pick `seashell.skymod`.
3. Switch the mod on in the app, then press **Start Sky**.
4. In the game, pull the bar at the left edge to the right to open the menu, and tick **Sea Shell**. Every mod starts
   switched off when the game opens.

You can also get it in the app under **Mods → Get our mods**. While this repository is private, the app needs a GitHub
key that can read it (a fine-grained token with read-only access to Contents).

## Releases and CI

The workflow `.github/workflows/build.yml` has two jobs:

| Job | When it runs | What it does |
| --- | --- | --- |
| Test and build | Every push to `main`, every tag that starts with `v`, and every pull request | Installs NDK 28.2.13676358, builds and runs the tests with both `g++` and `clang++`, runs `build.sh`, and uploads `seashell.skymod` as the artifact `mod` |
| Publish | Only for tags that start with `v` | Checks that the tag matches the version in `mod.json`, then makes a GitHub release with `seashell.skymod` attached |

It needs no secrets of your own. Publishing uses the token GitHub gives every run (`github.token`).

To release a new version:

1. Raise `version` in `mod.json`.
2. Commit and push.
3. Tag it with the same number and push the tag:

   ```sh
   git tag v0.1.1
   git push origin v0.1.1
   ```

If the tag and `mod.json` don't match, the Publish job fails and nothing is released. Once the release is out,
Winglight offers it as an update under **Get our mods**.

## Project layout

| Path | What is in it |
| --- | --- |
| `src/mod.cpp` | The mod: its window, the questions to the game, and saving |
| `src/shell.hpp` | Its colour, its temper, and what it says |
| `src/game.hpp` | What it asks the game, as scripts for the game's Lua |
| `src/settings.hpp` | What it remembers |
| `tests/tests.cpp` | The tests, run on the computer that builds it |
| `assets/` | `icon.png` (packed) and `icon.svg` (the drawing it came from, not packed) |
| `mod.json` | The mod's id, name, version, author, description, library and icon |
| `CMakeLists.txt` | Builds the mod with the NDK, or the tests on your computer |
| `build.sh` | Builds and packs the mod |
| `sdk/` | A copy of the Winglight SDK: C headers, the `skymod` Rust crate, templates and `pack.py` |
| `.github/workflows/build.yml` | CI and releases |

## Read more

- [Winglight documentation](https://winglight-docs.vercel.app), with
  [Your first mod in C++](https://winglight-docs.vercel.app/first-mod-cpp), the
  [C++ guide](https://winglight-docs.vercel.app/cpp) and the
  [C++ reference](https://winglight-docs.vercel.app/cpp-api).
- `sdk/making-mods.md` explains how mods are made.
