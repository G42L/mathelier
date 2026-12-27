#!/bin/sh
# Runs the device tests on the connected device or emulator, from `android/`.
set -u
adb logcat -c
./gradlew connectedDebugAndroidTest "-Pbuild=${1:-1}"
status=$?
adb logcat -d > device.log
grep -E "QuireTest" device.log | sed 's/^.*QuireTest *: */timing: /'
if [ $status -ne 0 ]; then
    grep -E "FATAL|AndroidRuntime|DEBUG   :|dev\\.quire|linker" device.log | tail -80
fi
exit $status
