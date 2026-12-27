#!/bin/sh
# Builds the mod and packs it into build/mymod.skymod.
# Needs CMake, Python and the Android NDK (ANDROID_NDK_HOME). If you moved this folder, set SKYMOD_SDK to the SDK.
set -eu
cd "$(dirname "$0")"
: "${ANDROID_NDK_HOME:?set it to the folder of the Android NDK}"
sdk="${SKYMOD_SDK:-$(cd ../.. && pwd)}"

cmake -S . -B build -DSKYMOD_SDK="$sdk" -DCMAKE_BUILD_TYPE=Release -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-30 \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake"
cmake --build build
python3 "$sdk/tools/pack.py" . build/libmymod.so -o build/mymod.skymod
