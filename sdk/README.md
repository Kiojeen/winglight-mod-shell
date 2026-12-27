# SDK for mods

Everything a mod is made with. It works on its own, without the source of the app.

| Folder | |
| --- | --- |
| `templates/cpp`, `templates/rust` | A small mod to copy and start from. `build.sh` in each builds and packs it. |
| `include` | The interface for C and C++ |
| `rust/skymod` | The same for Rust |
| `tools/pack.py` | Packs a library and its `mod.json` into a `.skymod` file |

`making-mods.md`, next to this file in the download and in `docs` in the project, explains how it all works.
