#!/usr/bin/env bash
# Build the APK: the Rust library for each ABI, then the Java side with Gradle.
#
#   android/build.sh [debug|release] [--install]
#
# debug: the emulator (x86_64) and the phone (arm64), quick Rust build.
# release: optimized Rust (fat LTO, slow to build), for battery and speed on the phone,
# with the dependencies that don't run every frame built for size (profile `android`).
# --install: adb install the APK on the connected device or emulator.
# ABIS="arm64-v8a" builds only the phone's (default: arm64-v8a and x86_64 for debug,
# arm64-v8a alone for release: phones are arm64, x86_64 is the emulator).
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
[[ -f "$HOME/.local/opt/android-env.sh" ]] && source "$HOME/.local/opt/android-env.sh"
if [[ -z "${ANDROID_HOME:-}" ]]; then
    if [[ -d "C:/Users/Noah/AppData/Local/Android/Sdk" ]]; then
        ANDROID_HOME="C:/Users/Noah/AppData/Local/Android/Sdk"
    elif [[ -n "${ANDROID_SDK_ROOT:-}" ]]; then
        ANDROID_HOME="$ANDROID_SDK_ROOT"
    else
        ANDROID_HOME="$HOME/Android/Sdk"
    fi
fi
export ANDROID_HOME
# The machine's own java is 25, which Gradle's Groovy cannot load; Studio's jbr is 21.
if [[ -z "${JAVA_HOME:-}" && -d "C:/Program Files/Android/Android Studio/jbr" ]]; then
    export JAVA_HOME="C:/Program Files/Android/Android Studio/jbr"
fi
# The NDK is whichever one is installed here, not a number from a machine that is gone.
ndk="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1 || true)}"
prebuilt="$ndk/toolchains/llvm/prebuilt/windows-x86_64"
[[ -d "$prebuilt" ]] || prebuilt="$ndk/toolchains/llvm/prebuilt/linux-x86_64"
export ANDROID_NDK_HOME="$ndk"
# bindgen wants libclang; Windows has no system one, so fall back to the Python clang package.
# LOCALAPPDATA does not exist off Windows, and `set -u` would end the script here. `|| true`
# matters too: `ls` with no match exits 2, and pipefail + set -e make that the script's exit.
LIBCLANG_LIKELY="$(ls -d "${LOCALAPPDATA:-/nonexistent}"/Programs/Python/*/Lib/site-packages/clang/native 2>/dev/null | head -1 || true)"
if [ -n "$LIBCLANG_LIKELY" ] && [ -f "$LIBCLANG_LIKELY/libclang.dll" ]; then
    export LIBCLANG_PATH="$LIBCLANG_LIKELY"
fi


profile="${1:-debug}"
install=false
[[ "${2:-}" == "--install" || "${1:-}" == "--install" ]] && install=true
[[ "$profile" == "--install" ]] && profile=debug

cargo_flags=()
case "$profile" in
    debug) ;;
    # The `android` profile: `release`, with cold dependencies built for size (Cargo.toml).
    release) cargo_flags+=(--profile android) ;;
    *) echo "usage: $0 [debug|release] [--install]" >&2; exit 2 ;;
esac

cd "$here/.."
targets=()
default_abis="arm64-v8a x86_64"
[[ "$profile" == release ]] && default_abis="arm64-v8a"
for abi in ${ABIS:-$default_abis}; do targets+=(-t "$abi"); done
# Libraries from an earlier build for other ABIs would end up in the APK too.
rm -rf "$here/app/src/main/jniLibs"
# cargo-ndk is a native binary: an /f/... path becomes F:\f\... — give it Windows paths.
here_win="$(cygpath -m "$here" 2>/dev/null || echo "$here")"
cargo ndk "${targets[@]}" -P 33 -o "$here_win/app/src/main/jniLibs" build --lib "${cargo_flags[@]}"
# Debug info would make the APK over a gigabyte; the symbols stay for readable crash logs.
# llvm-strip is a native binary: hand it Windows-style paths, not the shell's /f/... ones.
strip="$prebuilt/bin/llvm-strip"
for so in "$here_win"/app/src/main/jniLibs/*/libytm_rs.so; do
    "$strip" --strip-debug "$so"
done

cd "$here"
apk="$here/app/build/outputs/apk/$profile/app-$profile.apk"
# Packaged incrementally over an old APK, the file keeps the old libraries' size.
rm -f "$apk"
./gradlew --quiet "assemble${profile^}"
echo "APK: $apk ($(du -h "$apk" | cut -f1))"

if $install; then
    adb install -r "$apk"
fi
