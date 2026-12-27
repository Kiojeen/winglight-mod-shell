#!/bin/sh
# Builds the mod and packs it into build/seashell.skymod.
# Needs CMake, Python and the Android NDK (ANDROID_NDK_HOME).
set -eu
cd "$(dirname "$0")"
: "${ANDROID_NDK_HOME:?set it to the folder of the Android NDK}"

cmake -S . -B build/android -DCMAKE_BUILD_TYPE=Release -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-30 \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" > /dev/null
cmake --build build/android
python3 sdk/tools/pack.py . build/android/libseashell.so -o build/seashell.skymod
