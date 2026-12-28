#!/usr/bin/env bash
# Builds the debug version of the app, installs it on an Android emulator and
# starts it. For Linux and macOS, with Android Studio installed.
#
# Usage: scripts/build_apk_emu_install.sh [emulator name]
#
# Uses the emulator that is running. If there is none, it starts the one with
# the given name, or else the first one of Android Studio's Device Manager.
# Phones are left alone.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=scripts/tools.sh
. scripts/tools.sh

APP=io.github.g42l.mathelier
WANTED=${1:-}

# The emulator comes first: its processor decides what has to be built.
case "$(uname -s)" in
    Darwin) SDK=${ANDROID_HOME:-$HOME/Library/Android/sdk} ;;
    *) SDK=${ANDROID_HOME:-$HOME/Android/Sdk} ;;
esac
ADB=$SDK/platform-tools/adb
EMULATOR=$SDK/emulator/emulator
[ -x "$ADB" ] || fail "no Android SDK in $SDK. Start Android Studio once, or set ANDROID_HOME."

name_of() { "$ADB" -s "$1" emu avd name 2> /dev/null | head -1 | tr -d '\r' || true; }

running() {
    local serial
    for serial in $("$ADB" devices | awk '/^emulator-/ { print $1 }'); do
        if [ -z "$WANTED" ] || [ "$(name_of "$serial")" = "$WANTED" ]; then
            echo "$serial"
            return
        fi
    done
}

"$ADB" start-server > /dev/null 2>&1
SERIAL=$(running)
if [ -z "$SERIAL" ]; then
    [ -x "$EMULATOR" ] || fail "the Android emulator is missing. Install it in Android Studio's SDK Manager, SDK Tools."
    AVDS=$("$EMULATOR" -list-avds 2> /dev/null | grep -E '^[A-Za-z0-9._-]+$' || true)
    [ -n "$AVDS" ] || fail "there is no emulator yet. Create one in Android Studio's Device Manager (Android 8 or later)."
    if [ -z "$WANTED" ]; then
        WANTED=$(echo "$AVDS" | head -1)
    elif ! grep -qxF -- "$WANTED" <<< "$AVDS"; then
        fail "no emulator is called '$WANTED'. There are: $(echo "$AVDS" | xargs)"
    fi
    echo "Starting the emulator $WANTED"
    LOG=${TMPDIR:-/tmp}/mathelier-emulator.log
    # It keeps running after this script. EMULATOR_OPTIONS is for tests.
    # shellcheck disable=SC2086
    nohup "$EMULATOR" -avd "$WANTED" ${EMULATOR_OPTIONS:-} > "$LOG" 2>&1 < /dev/null &
    PID=$!
    for ((i = 0; i < 120 && ${#SERIAL} == 0; i++)); do
        kill -0 $PID 2> /dev/null || { tail -20 "$LOG" >&2; fail "the emulator didn't start"; }
        sleep 1
        SERIAL=$(running)
    done
    [ -n "$SERIAL" ] || fail "the emulator doesn't answer; see $LOG"
fi

get() { "$ADB" -s "$SERIAL" shell getprop "$1" 2> /dev/null | tr -d '\r' || true; }

echo "Waiting for $SERIAL"
BOOTED=
for ((i = 0; i < 900; i++)); do
    BOOTED=$(get sys.boot_completed)
    [ "$BOOTED" != 1 ] || break
    sleep 1
done
[ "$BOOTED" = 1 ] || fail "Android didn't finish starting within 15 minutes"
ABI=$(get ro.product.cpu.abi)
API=$(get ro.build.version.sdk)
[ "$API" -ge 26 ] || fail "this emulator has Android API $API; Mathelier needs 26 (Android 8) or later"

find_tools "$ABI"
CODE=$(commit_count) || CODE=1
echo "Building for $ABI. The first time takes long, because it compiles Giac."
(cd android && ./gradlew assembleDebug "-Pabis=$ABI" "-Pbuild=$CODE")

APK=android/app/build/outputs/apk/debug/app-$ABI-debug.apk
# -d allows going back to an older version.
if ! RESULT=$("$ADB" -s "$SERIAL" install -r -d "$APK" 2>&1); then
    echo "$RESULT" >&2
    case $RESULT in
        *INSTALL_FAILED_UPDATE_INCOMPATIBLE*)
            fail "the emulator has a Mathelier that was signed with another key. Removing it
also deletes its document. If that's fine, run this and try again:
  \"$ADB\" -s $SERIAL uninstall $APP" ;;
        *) fail "the app couldn't be installed" ;;
    esac
fi
RESULT=$("$ADB" -s "$SERIAL" shell am start -W -n "$APP/$APP.ui.MainActivity" 2>&1 || true)
if [[ $RESULT != *"Status: ok"* ]]; then
    # Slow computers need longer than "am start" waits: look for the window.
    [[ $RESULT == *"Status: timeout"* ]] || fail "the app was installed, but didn't start: $RESULT"
    echo "The emulator is slow. Waiting for the app"
    SHOWN=
    for ((i = 0; i < 60 && ${#SHOWN} == 0; i++)); do
        sleep 2
        SHOWN=$("$ADB" -s "$SERIAL" shell dumpsys window 2> /dev/null | grep "mCurrentFocus.*$APP/$APP.ui.MainActivity" || true)
    done
    [ -n "$SHOWN" ] || fail "the app was installed, but didn't start within 2 minutes"
fi
echo "Mathelier is running on $SERIAL. The APK is $APK"
