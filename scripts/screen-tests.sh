#!/bin/bash
# Runs the screen tests and builds the APKs, from `android/`. Arguments go to
# Gradle. Robolectric's simulator occasionally dies while it starts, unable to
# find a class that is part of Java. Only that is worth a second try.
set -o pipefail
log=$(mktemp)
run() { ./gradlew testDebugUnitTest assembleDebug assembleDebugAndroidTest assembleRelease "$@" 2>&1 | tee "$log"; }
run "$@" && exit
grep -q "JniConstants: Class not found: java/" "$log" || exit 1
echo "::warning::The simulator died while starting. Trying again."
run "$@"
