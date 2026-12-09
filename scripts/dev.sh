#!/usr/bin/env bash
# One command for the phone loop: build the Rust UI into a small, fast library, pack it,
# install it. The debug library is 700 MB — packaging and installing it took longer than
# the compile. This one is optimised and small, so the loop is a minute or two.
#
#   scripts/dev.sh          build, install, launch
#   scripts/dev.sh --run    same, then start the app
set -e
cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-C:/Users/Noah/AppData/Local/Android/Sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"
export JAVA_HOME="${YTM_JAVA_HOME:-C:/Program Files/Android/Android Studio/jbr}"
# bindgen needs libclang, and the machine's own Python clang package is usually where it is
# when there is no LLVM install. A path that isn't there fails every build at bindgen with a
# message about clang.dll, so fall back to the package.
LIBCLANG_LIKELY="$(ls -d "$LOCALAPPDATA"/Programs/Python/*/Lib/site-packages/clang/native 2>/dev/null | head -1)"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$LIBCLANG_LIKELY}"
if [ ! -f "$LIBCLANG_PATH/libclang.dll" ] && [ -n "$LIBCLANG_LIKELY" ]; then
  export LIBCLANG_PATH="$LIBCLANG_LIKELY"
fi
PRE="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/windows-x86_64"
export CC_x86_64_linux_android="$PRE/bin/x86_64-linux-android33-clang.cmd"
export AR_x86_64_linux_android="$PRE/bin/llvm-ar.exe"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$PRE/bin/x86_64-linux-android33-clang.cmd"

PROFILE="${PROFILE:-androidfast}"
ADB="$ANDROID_HOME/platform-tools/adb.exe"
PKG=io.github.gabialonso.ytmrs

echo "== rust ($PROFILE)"
cargo build --profile "$PROFILE" --target x86_64-linux-android --lib
SO="target/x86_64-linux-android/$PROFILE/libytm_rs.so"
[ "$PROFILE" = "release" ] && SO="target/x86_64-linux-android/release/libytm_rs.so"

echo "== strip $(du -h "$SO" | cut -f1)"
"$PRE/bin/llvm-strip.exe" --strip-debug "$SO"
cp "$SO" android/app/src/main/jniLibs/x86_64/

echo "== apk"
# The arm64 library is not needed for the emulator, and gradle would spend minutes
# compressing it.
if [ -d android/app/src/main/jniLibs/arm64-v8a ]; then
  mv android/app/src/main/jniLibs/arm64-v8a .arm64-parked
  trap 'mv .arm64-parked android/app/src/main/jniLibs/arm64-v8a' EXIT
fi
(cd android && ./gradlew -q assembleDebug)
APK=android/app/build/outputs/apk/debug/app-debug.apk
echo "== install $(du -h "$APK" | cut -f1)"
"$ADB" install -r "$APK" | tail -1

if [ "${1:-}" = "--run" ]; then
  "$ADB" shell am force-stop $PKG
  "$ADB" shell am start -n $PKG/.MainActivity >/dev/null
fi
