#!/usr/bin/env bash
# Runs the tests that use Giac as 64-bit ARM code for Android, like on phones,
# on an Intel computer with Linux. The programs contain Android's own C
# library, so problems with its memory management show up here too.
set -euo pipefail
cd "$(dirname "$0")/.."

command -v qemu-aarch64 > /dev/null || { sudo apt-get update -q && sudo apt-get install -yq qemu-user; }
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C target-feature=+crt-static"
export CARGO_TARGET_DIR=$PWD/target/arm-test
cargo ndk -t arm64-v8a --platform 26 test --release --locked --no-run \
    -p cas-giac --test known_answers --test degrees
cargo ndk -t arm64-v8a --platform 26 test --release --locked --no-run -p mathelier-core --test with_giac --test answers
for name in known_answers degrees with_giac answers; do
    program=$(find "$CARGO_TARGET_DIR/aarch64-linux-android/release" -type f -executable -name "$name-*" -printf "%T@ %p\n" | sort -rn | sed -n "1s/^[^ ]* //p")
    [ -n "$program" ] || { echo "$name wasn't built" >&2; exit 1; }
    echo "$name"
    qemu-aarch64 "$program"
done
