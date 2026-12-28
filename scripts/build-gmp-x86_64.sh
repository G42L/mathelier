#!/bin/sh
# Builds GMP and MPFR for Android on Intel processors (x86_64), for emulators.
# Giac's repository only has them for ARM. Needs ANDROID_NDK_HOME.
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/third_party/gmp-android-x86_64"
if [ -e "$OUT/lib/libmpfr.a" ]; then
    echo "$OUT already exists; delete it to build again."
    exit 0
fi
case "$(uname -s)" in
    Darwin) HOST=darwin-x86_64 ;; # also on Apple's own processors
    *) HOST=linux-x86_64 ;;
esac
BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST/bin"
JOBS="$(getconf _NPROCESSORS_ONLN)"
export CC="$BIN/x86_64-linux-android26-clang" AR="$BIN/llvm-ar" RANLIB="$BIN/llvm-ranlib" NM="$BIN/llvm-nm"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"

fetch() { # name, SHA-256
    curl -fsSL --retry 5 --retry-all-errors -o "$1" "https://ftpmirror.gnu.org/gnu/${1%%-*}/$1" ||
        curl -fsSL --retry 5 --retry-all-errors -o "$1" "https://ftp.gnu.org/gnu/${1%%-*}/$1"
    echo "$2  $1" | if command -v sha256sum > /dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi
    tar xf "$1"
}
fetch gmp-6.3.0.tar.xz a3c2b80201b89e68616f4ad30bc66aee4927c3ce50e33929ca819d5c43538898
fetch mpfr-4.2.2.tar.gz 826cbb24610bd193f36fde172233fb8c009f3f5c2ad99f644d0dea2e16a20e42

COMMON="--host=x86_64-linux-android --prefix=$OUT --disable-shared --with-pic"
# Assembly is off: it isn't written for Android, and emulators don't need it.
# shellcheck disable=SC2086
(cd gmp-6.3.0 && ./configure $COMMON --disable-assembly && make -j"$JOBS" && make install) > gmp.log 2>&1 ||
    { tail -40 gmp.log; exit 1; }
# shellcheck disable=SC2086
(cd mpfr-4.2.2 && ./configure $COMMON --with-gmp="$OUT" && make -j"$JOBS" && make install) > mpfr.log 2>&1 ||
    { tail -40 mpfr.log; exit 1; }
echo "GMP and MPFR for x86_64 ready."
