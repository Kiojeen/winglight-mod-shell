#!/bin/sh
# Builds the mod and packs it into target/mymod.skymod.
# Needs Python, the Android NDK (ANDROID_NDK_HOME), and Rust with the aarch64-linux-android target. If you moved this
# folder, set SKYMOD_SDK to the SDK and change the path in Cargo.toml.
set -eu
cd "$(dirname "$0")"
: "${ANDROID_NDK_HOME:?set it to the folder of the Android NDK}"
sdk="${SKYMOD_SDK:-$(cd ../.. && pwd)}"

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android30-clang)"
cargo build --release --target aarch64-linux-android --target-dir target
python3 "$sdk/tools/pack.py" . target/aarch64-linux-android/release/libmymod.so -o target/mymod.skymod
