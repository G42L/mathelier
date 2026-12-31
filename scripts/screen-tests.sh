#!/bin/bash
# Runs the screen tests and builds the APKs, from `android/`. Arguments go to
# Gradle. Robolectric's simulator occasionally dies while it starts, unable to
# find a class that is part of Java. Only that is worth another try.
set -o pipefail
log=$(mktemp)
run() { ./gradlew testDebugUnitTest assembleDebug assembleDebugAndroidTest assembleRelease "$@" 2>&1 | tee "$log"; }
for _ in 1 2 3 4; do
  run "$@" && exit
  grep -q "JniConstants: Class not found: java/" "$log" || exit 1
  echo "::warning::The simulator died while starting. Trying again."
done
run "$@"
