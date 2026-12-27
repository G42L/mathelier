# Quire (working title)

An open-source CAS calculator for Android. This is milestone 1: type an
expression, get Giac's answer through Rust, with Giac isolated in its own
process.

    Compose UI -> CasClient -> [process :cas] CasService -> JNI -> Rust -> Giac

## Build the APK

**On GitHub:** push this folder to a repository. The `build` workflow runs the
tests and attaches `quire-debug-apk` to the run (Actions tab).

**On your computer:** you need Rust (via rustup), Android Studio with SDK 36
and NDK 28.2.13676358, and JDK 17 or later.

    scripts/fetch-giac.sh
    rustup target add aarch64-linux-android
    cargo install cargo-ndk --locked
    cd android && ./gradlew assembleDebug

Only 64-bit ARM devices are supported (Android 8 or later).

## Run the tests (x86-64 Linux, no Android tools needed)

    scripts/fetch-giac.sh
    cargo test --release --workspace

The first build compiles Giac and takes several minutes.

## Layout

| Path | Role |
|---|---|
| `crates/cas-core` | Engine-neutral trait, result types, input checks |
| `crates/cas-giac` | Compiles Giac; C bridge and safe wrapper |
| `crates/cas-jni` | `libcas_jni.so` for the app |
| `crates/cas-worker` | Same process isolation on desktop, used by the tests |
| `android/` | Kotlin/Compose app |

## Time limits

Giac is asked to stop after 10 seconds. If it doesn't within 2 more, its
process is killed and restarted. Some inputs need this: with `f(x):=f(x+1)`,
`f(1)` never checks Giac's own limit.

## Known limits

- Killing the engine clears stored variables. They will move to the Rust
  document model in a later milestone.
- Input uses Xcas syntax, not TI syntax.
- On Android, Giac runs without permissions or access to the app's files. The
  desktop worker is a test tool without that sandbox: don't give it untrusted
  input.

## Licence

GPL-3.0-or-later. Giac is by Bernard Parisse and contributors, built from
GeoGebra's repository at the revision pinned in `scripts/fetch-giac.sh`. It is
linked with GMP and MPFR (LGPL). Not affiliated with Texas Instruments.
