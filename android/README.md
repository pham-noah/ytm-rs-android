# The Android project

The same egui app, built as `libytm_rs.so` and run by a `NativeActivity`. The Java side
(`app/src/main/java/...`) is small and uses platform APIs only (minSdk 33, no AndroidX):

| Class | Does |
|---|---|
| `MainActivity` | Runs the Rust app; Back sends it to the background (the player keeps going) |
| `Bridge` | JNI calls both ways (Rust side: `src/android/`) |
| `LoginActivity` | Google sign-in in a WebView; hands the youtube.com cookies to Rust |
| `Turnstile` | The lyrics API's Cloudflare check, in a hidden WebView (shown only if it asks for a tap) |
| `TextInput` | The on-screen keyboard for egui's text fields |
| `Player` | MediaSession (lock screen, headset), audio focus, unplugged headphones, wake/Wi-Fi locks |
| `PlaybackService` | Foreground service while music plays, and the media notification |

On the Rust side `src/lib.rs` (Android only; empty on desktop) declares the same modules
as `main.rs`, with Android versions of the desktop-only ones in `src/android/`. The phone
layout is `src/ui/mobile.rs`. While the app has no window (screen off), a thread runs
`App::tick` so the queue keeps moving.

## Build

Needs the NDK, `cargo-ndk`, JDK 17 and `LIBCLANG_PATH` pointing at the NDK's
`toolchains/llvm/prebuilt/linux-x86_64/lib` (rquickjs generates its bindings for Android).

```sh
android/build.sh                   # debug APK (arm64 phone + x86_64 emulator)
android/build.sh release           # optimized; slow to build (fat LTO)
android/build.sh debug --install   # and adb install it
```

The APK lands in `android/app/build/outputs/apk/<profile>/`. With more than one device
connected, set `ANDROID_SERIAL` for `--install`.

### Windows hosts

The NDK ships no `libclang.dll` on Windows, and bindgen needs one that can see the NDK's
headers, so a Windows build takes a hand:

1. `LIBCLANG_PATH` to a libclang DLL of its own (a PyPI `libclang` wheel works: it has
   `clang/native/libclang.dll`).
2. That libclang looks for its resource dir *relative to the build's working directory*
   (`lib/clang/<its version>/include`), which is the crate's own directory, so copy the
   NDK's headers there, sysroot and per-ABI ones included:
   ```sh
   d=~/.cargo/registry/src/*/rquickjs-sys-0.14.0/lib/clang/18/include
   cp -r $NDK/toolchains/llvm/prebuilt/windows-x86_64/lib/clang/19/include/. $d/
   cp -r $NDK/toolchains/llvm/prebuilt/windows-x86_64/sysroot/usr/include/. $d/
   cp -r $NDK/toolchains/llvm/prebuilt/windows-x86_64/sysroot/usr/include/x86_64-linux-android/. $d/
   ```
3. `cargo build --target x86_64-linux-android --lib` with `CC_x86_64_linux_android`,
   `AR_x86_64_linux_android` and `CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER` pointing into
   the NDK's `toolchains/llvm/prebuilt/windows-x86_64/bin`, then `llvm-strip.exe` the
   library into `app/src/main/jniLibs/<abi>/` and run `./gradlew assembleDebug`.
   `cargo ndk` panics on a Windows host here (its own header detection), so the plain
   `cargo build` is the path that works.

## Releases

The app's version is `version.properties`, which tracks the ytm-rs version in `Cargo.toml`;
releases are tagged `android-v<versionName>` — one APK per ABI the app ships — because the merged
history already carries ytm-rs's own `v<versionName>` tags and a release would shadow one of them.
Release builds are signed with the key `keystore.properties` names (`storeFile`,
`storePassword`, `keyAlias`, `keyPassword`; not in git), or with the debug key without it.

## Updates

Settings → About reads releases from this fork (`pham-noah/ytm-rs-android`), not from
upstream's desktop installers, and installs the APK itself:

- the asset it takes is the `.apk` for the phone's ABI (arm64-v8a, else x86_64), or the
  first `.apk` in the release if neither is named;
- the download streams into the app's `files/updates` and is checked against the release's
  size and `sha256` digest before anything is offered;
- "Install update" hands the APK to Android's own installer through a `PackageInstaller`
  session — no FileProvider, no exposed path — and the system asks before replacing the
  app. Only a build signed with the same key is accepted, so a debug build can't overwrite
  a release one;
- the first time, Android sends the user to "Install unknown apps" for the app
  (`REQUEST_INSTALL_PACKAGES`); after that the prompt is a single "Do you want to update
  this app?".

To try a release before publishing it, put a URL to a release list in
`files/update-feed.txt` (the desktop uses `YTM_UPDATE_FEED`, a phone has no environment
to set). `adb shell run-as io.github.gabialonso.ytmrs` can write that file on a debug
build; a debug manifest also allows plain http for such a feed, release builds don't.

## Limits

- Swiping the app away from Recents ends it, music included: winit can make only one
  event loop per process, so the Rust side can't start over without a new process.
- No themes beyond the default, no Spotify/jam/Last.fm/Discord/translation/SponsorBlock,
  no video, uploads or downloads.
