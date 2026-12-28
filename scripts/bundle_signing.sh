#!/usr/bin/env bash
# Builds and signs what a release needs, on Linux:
#
#   dist/mathelier-<version>-<code>.aab            for the Google Play Console
#   dist/mathelier-<version>-<code>-phone.apk      to install directly
#   dist/mathelier-<version>-<code>-emulator.apk   for emulators on Intel
#
# Usage: scripts/bundle_signing.sh [version code]
#
# Google Play wants a higher version code for every upload. Without one, the
# number of commits is used.
#
# The signing key is made the first time and kept outside the project. Settings:
#   RELEASE_KEYSTORE_FILE      where it is (~/.mathelier/release.keystore)
#   RELEASE_KEYSTORE_PASSWORD  its password (otherwise the script asks)
#   ANDROID_HOME               the Android SDK (~/Android/Sdk)
set -euo pipefail
cd "$(dirname "$0")/.."

NDK_VERSION=28.2.13676358
KEYSTORE=${RELEASE_KEYSTORE_FILE:-$HOME/.mathelier/release.keystore}
ALIAS=release

fail() { echo "Error: $*" >&2; exit 1; }
need() { command -v "$1" > /dev/null || fail "$1 is missing. $2"; }

# --- Tools ---

need java "Install JDK 21."
need keytool "Install JDK 21, not only the runtime."
need jarsigner "Install JDK 21, not only the runtime."
need cargo "Install Rust from https://rustup.rs."
need rustup "Install Rust from https://rustup.rs."
need unzip "Install it with your package manager."

export ANDROID_HOME=${ANDROID_HOME:-$HOME/Android/Sdk}
[ -d "$ANDROID_HOME" ] || fail "no Android SDK in $ANDROID_HOME. Install Android Studio, or set ANDROID_HOME."
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/$NDK_VERSION
[ -d "$ANDROID_NDK_HOME" ] ||
    fail "NDK $NDK_VERSION is missing. In Android Studio: SDK Manager, SDK Tools, Show Package Details, NDK."
APKSIGNER=$(ls "$ANDROID_HOME"/build-tools/*/apksigner 2> /dev/null | sort -V | tail -1)
[ -n "$APKSIGNER" ] || fail "no Android build tools. Install version 36 in the SDK Manager."

rustup target add aarch64-linux-android x86_64-linux-android
command -v cargo-ndk > /dev/null || cargo install cargo-ndk --locked
scripts/fetch-giac.sh
[ -d third_party/gmp-android-x86_64 ] || scripts/build-gmp-x86_64.sh

# --- Version ---

if [ $# -gt 0 ]; then
    CODE=$1
else
    [ "$(git rev-parse --is-shallow-repository)" = false ] ||
        fail "this copy of the project has no history. Give a version code: $0 42"
    CODE=$(git rev-list --count HEAD)
fi
[[ $CODE =~ ^[1-9][0-9]{0,8}$ ]] || fail "the version code must be a whole number, not '$CODE'"
VERSION=$(sed -n 's/^ *versionName = "\(.*\)"$/\1/p' android/app/build.gradle.kts)
[ -n "$VERSION" ] || fail "no versionName in android/app/build.gradle.kts"
[ -z "$(git status --porcelain)" ] || echo "Note: there are changes that aren't committed. They will be part of this build."

# --- Key ---

case "$(realpath -m "$KEYSTORE")" in
    "$PWD"/*) fail "keep the key outside the project, which is public" ;;
esac

password_from_user() {
    [ -t 0 ] || fail "set RELEASE_KEYSTORE_PASSWORD"
    read -rsp "$1: " REPLY
    echo
}

if [ ! -f "$KEYSTORE" ]; then
    echo "There is no signing key in $KEYSTORE, so a new one is made."
    if [ -z "${RELEASE_KEYSTORE_PASSWORD:-}" ]; then
        password_from_user "Choose a password, at least 6 characters"
        RELEASE_KEYSTORE_PASSWORD=$REPLY
        password_from_user "Again"
        [ "$REPLY" = "$RELEASE_KEYSTORE_PASSWORD" ] || fail "the passwords differ"
    fi
    [ ${#RELEASE_KEYSTORE_PASSWORD} -ge 6 ] || fail "the password is too short"
    export RELEASE_KEYSTORE_PASSWORD
    mkdir -p "$(dirname "$KEYSTORE")"
    (umask 077 && keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -alias "$ALIAS" \
        -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Mathelier" \
        -storepass:env RELEASE_KEYSTORE_PASSWORD)
    echo
    echo "IMPORTANT: back up $KEYSTORE and its password now, in two places."
    echo "Without them you can't publish updates."
    echo
elif [ -z "${RELEASE_KEYSTORE_PASSWORD:-}" ]; then
    password_from_user "Password of $KEYSTORE"
    RELEASE_KEYSTORE_PASSWORD=$REPLY
fi
export RELEASE_KEYSTORE_PASSWORD
export RELEASE_KEYSTORE_FILE=$(realpath "$KEYSTORE")
export RELEASE_KEY_ALIAS=$ALIAS
FINGERPRINT=$(keytool -list -v -keystore "$KEYSTORE" -alias "$ALIAS" -storepass:env RELEASE_KEYSTORE_PASSWORD 2> /dev/null |
    sed -n 's/^.*SHA256: *//p' | head -1)
[ -n "$FINGERPRINT" ] || fail "wrong password, or no key '$ALIAS' in $KEYSTORE"

# --- Build ---

echo "Building Mathelier $VERSION, version code $CODE"
(
    cd android
    ./gradlew bundleRelease -Pbundle=true "-Pbuild=$CODE"
    ./gradlew assembleRelease "-Pbuild=$CODE"
)
NAME=mathelier-$VERSION-$CODE
OUT=android/app/build/outputs
mkdir -p dist
cp "$OUT/bundle/release/app-release.aab" "dist/$NAME.aab"
cp "$OUT/apk/release/app-arm64-v8a-release.apk" "dist/$NAME-phone.apk"
cp "$OUT/apk/release/app-x86_64-release.apk" "dist/$NAME-emulator.apk"

# --- Check what was built ---

plain() { tr -d ': \n' | tr 'A-F' 'a-f'; }
WANTED=$(echo "$FINGERPRINT" | plain)

jarsigner -verify "dist/$NAME.aab" > /dev/null || fail "the bundle isn't signed properly"
FOUND=$(keytool -printcert -jarfile "dist/$NAME.aab" | sed -n 's/^.*SHA256: *//p' | head -1 | plain)
[ "$FOUND" = "$WANTED" ] || fail "the bundle is signed with another key"
for apk in "dist/$NAME-phone.apk" "dist/$NAME-emulator.apk"; do
    FOUND=$("$APKSIGNER" verify --print-certs "$apk" | sed -n 's/^.*certificate SHA-256 digest: //p' | head -1 | plain)
    [ "$FOUND" = "$WANTED" ] || fail "$apk is signed with another key"
done

# Exactly the processors that the app has its own code for: with others,
# Google Play would offer it to phones where it can't start.
LIBS=$(unzip -Z1 "dist/$NAME.aab" 'base/lib/*')
ABIS=$(echo "$LIBS" | cut -d/ -f3 | sort -u | xargs)
[ "$ABIS" = "arm64-v8a x86_64" ] || fail "the bundle is for the wrong processors: $ABIS"
for abi in $ABIS; do
    for lib in cas core python; do
        grep -qx "base/lib/$abi/lib${lib}_jni.so" <<< "$LIBS" || fail "lib${lib}_jni.so for $abi is missing"
    done
done

# Google Play requires this for phones with memory pages of 16 KB.
READELF=$(ls "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf | head -1)
TEMP=$(mktemp -d)
trap 'rm -rf "$TEMP"' EXIT
unzip -q "dist/$NAME.aab" 'base/lib/*' -d "$TEMP"
while IFS= read -r lib; do
    while read -r align; do
        [ $((align)) -ge 16384 ] || fail "$(basename "$lib") doesn't support memory pages of 16 KB"
    done < <("$READELF" -lW "$lib" | awk '$1 == "LOAD" { print $NF }')
done < <(find "$TEMP" -name '*.so')

echo
echo "Signed and checked:"
ls -lh dist/"$NAME"* | awk '{ print "  " $NF "  (" $5 ")" }'
echo
echo "Key (SHA-256): $FINGERPRINT"
echo "Upload dist/$NAME.aab in the Google Play Console, under Test and release."
