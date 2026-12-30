#!/bin/sh
# Runs the device tests on the connected device or emulator, from `android/`.
set -u
# When the emulator's own home screen hangs, its dialog would lie on top of the
# app and take the keys. Hanging of the app itself still makes the tests fail.
adb shell settings put global hide_error_dialogs 1
adb logcat -c
./gradlew connectedDebugAndroidTest "-Pbuild=${1:-1}"
status=$?
adb logcat -d > device.log
grep -E "MathelierTest" device.log | sed 's/^.*MathelierTest *: */timing: /'
grep -E " ANR in " device.log | sed 's/^.* ANR in/hanging: /'
if [ $status -ne 0 ]; then
    # Crashes first: everything else is less telling.
    grep -E " (E|F) (AndroidRuntime|linker|libc|DEBUG|MathelierPython) |FATAL| DEBUG +:|has died|lowmemorykiller|lmkd|died at" device.log | grep -v "Force stopping" | head -120
fi
[ $status -eq 0 ] || exit $status

abi=$(adb shell getprop ro.product.cpu.abi | tr -d '\r')
exec ../scripts/release-smoke.py "app/build/outputs/apk/release/app-$abi-release.apk"
