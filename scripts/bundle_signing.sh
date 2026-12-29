#!/usr/bin/env bash
# Builds and signs what a release needs, on Linux or macOS:
#
#   dist/mathelier-<version>-<code>.aab            for the Google Play Console
#   dist/mathelier-<version>-<code>-phone.apk      to install directly
#   dist/mathelier-<version>-<code>-emulator.apk   for emulators on Intel
#
# Usage: scripts/bundle_signing.sh [version code]
#
# Google Play wants a higher version code for every upload. The last one is kept
# beside the signing key, and the next build gets the number after it. After an
# upload from another computer, give the number yourself.
#
# The signing key is made the first time and kept outside the project. Settings:
#   RELEASE_KEYSTORE_FILE      where it is (~/.mathelier/release.keystore)
#   RELEASE_KEYSTORE_PASSWORD  its password (otherwise the script asks)
#   ANDROID_HOME               the Android SDK (where Android Studio puts it)
set -euo pipefail
cd "$(dirname "$0")/.."

# shellcheck source=scripts/tools.sh
. scripts/tools.sh

KEYSTORE=${RELEASE_KEYSTORE_FILE:-$HOME/.mathelier/release.keystore}
ALIAS=release

# --- Tools ---

find_tools arm64-v8a x86_64
for tool in keytool jarsigner; do
    need $tool "Install JDK 21, not only the runtime."
done
need unzip "Install it with your package manager."
APKSIGNER=$(ls "$ANDROID_HOME"/build-tools/*/apksigner 2> /dev/null | sort -V | tail -1)
[ -n "$APKSIGNER" ] || fail "no Android build tools. Install version 36 in Android Studio's SDK Manager."

# --- Version ---

LAST_CODE_FILE=$(dirname "$KEYSTORE")/last-code
if [ $# -gt 0 ]; then
    CODE=$1
elif [ -s "$LAST_CODE_FILE" ]; then
    CODE=$(($(cat "$LAST_CODE_FILE") + 1))
elif [ -t 0 ]; then
    read -rp "Version code of your last upload to Google Play (0 if there is none): " LAST_CODE
    [[ $LAST_CODE =~ ^(0|[1-9][0-9]{0,8})$ ]] || fail "that isn't a whole number"
    CODE=$((LAST_CODE + 1))
else
    fail "give the version code: scripts/bundle_signing.sh 2"
fi
[[ $CODE =~ ^[1-9][0-9]{0,8}$ ]] || fail "the version code must be a whole number, not '$CODE'"
VERSION=$(sed -n 's/^ *versionName = "\(.*\)"$/\1/p' android/app/build.gradle.kts)
[ -n "$VERSION" ] || fail "no versionName in android/app/build.gradle.kts"
COMMIT=$(commit_name)
case $COMMIT in *+) echo "Note: there are changes that aren't committed. They will be part of this build." ;; esac

# --- Key ---

mkdir -p "$(dirname "$KEYSTORE")"
KEYSTORE=$(cd "$(dirname "$KEYSTORE")" && pwd -P)/$(basename "$KEYSTORE")
case $KEYSTORE in
    "$(pwd -P)"/*) fail "keep the key outside the project, which is public" ;;
esac

password_from_user() {
    [ -t 0 ] || fail "set RELEASE_KEYSTORE_PASSWORD"
    read -rsp "$1: " REPLY
    echo
}

if [ ! -f "$KEYSTORE" ]; then
    echo "There is no signing key in $KEYSTORE, so a new one is made."
    echo "If you already have one on another computer, press Ctrl+C and copy it there first."
    if [ -z "${RELEASE_KEYSTORE_PASSWORD:-}" ]; then
        password_from_user "Choose a password, at least 6 characters"
        RELEASE_KEYSTORE_PASSWORD=$REPLY
        password_from_user "Again"
        [ "$REPLY" = "$RELEASE_KEYSTORE_PASSWORD" ] || fail "the passwords differ"
    fi
    [ ${#RELEASE_KEYSTORE_PASSWORD} -ge 6 ] || fail "the password is too short"
    export RELEASE_KEYSTORE_PASSWORD
    (umask 077 && keytool -genkeypair -keystore "$KEYSTORE" -storetype PKCS12 -alias "$ALIAS" \
        -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=Mathelier" \
        -storepass:env RELEASE_KEYSTORE_PASSWORD)
    echo
    echo "IMPORTANT: back up $KEYSTORE and its password now, in two places."
    echo "Without them you can't publish updates. See \"The signing key\" in README.md."
    echo
elif [ -z "${RELEASE_KEYSTORE_PASSWORD:-}" ]; then
    password_from_user "Password of $KEYSTORE"
    RELEASE_KEYSTORE_PASSWORD=$REPLY
fi
export RELEASE_KEYSTORE_PASSWORD
export RELEASE_KEYSTORE_FILE=$KEYSTORE
export RELEASE_KEY_ALIAS=$ALIAS
FINGERPRINT=$(keytool -list -v -keystore "$KEYSTORE" -alias "$ALIAS" -storepass:env RELEASE_KEYSTORE_PASSWORD 2> /dev/null |
    sed -n 's/^.*SHA256: *//p' | head -1)
[ -n "$FINGERPRINT" ] || fail "wrong password, or no key '$ALIAS' in $KEYSTORE"

# --- Build ---

echo "Building Mathelier $VERSION, version code $CODE, from commit ${COMMIT:-unknown}"
(
    cd android
    ./gradlew bundleRelease -Pbundle=true "-Pbuild=$CODE" "-Pcommit=$COMMIT"
    ./gradlew assembleRelease "-Pbuild=$CODE" "-Pcommit=$COMMIT"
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

# With the history, say what is new: useful for the release notes.
LAST_FILE=$(dirname "$KEYSTORE")/last-bundle
LAST=$(cat "$LAST_FILE" 2> /dev/null || true)
if [ -n "$LAST" ] && has_history && git merge-base --is-ancestor "$LAST" HEAD 2> /dev/null; then
    NEW=$(git --no-pager log --no-merges --format='  - %s' "$LAST..HEAD")
    echo
    echo "New since the last bundle, from commit $LAST:"
    echo "${NEW:-  nothing}"
fi
echo "$CODE" > "$LAST_CODE_FILE"
[ -z "$COMMIT" ] || echo "${COMMIT%+}" > "$LAST_FILE"
echo
echo "Upload dist/$NAME.aab in the Google Play Console, under Test and release."
