#!/usr/bin/env python3
"""Uses the installed release build like a person would, by looking at the
screen and tapping. The other tests need the debug build; this one shows that
nothing is missing after the release build has removed what looks unused."""

import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ElementTree

PACKAGE = "com.mathelier"
ACTIVITY = "io.github.g42l.mathelier.ui.MainActivity"


def adb(*arguments):
    return subprocess.run(["adb", *arguments], capture_output=True, text=True, timeout=120).stdout


def screen():
    """What is on the screen: names or texts, and where they are."""
    for _ in range(10):
        adb("shell", "rm", "-f", "/sdcard/screen.xml")
        adb("shell", "uiautomator", "dump", "/sdcard/screen.xml")
        text = adb("shell", "cat", "/sdcard/screen.xml")
        if text.startswith("<?xml"):
            found = []
            for node in ElementTree.fromstring(text.encode()).iter("node"):
                left, top, right, bottom = map(int, re.findall(r"-?\d+", node.get("bounds")))
                for name in (node.get("content-desc"), node.get("text")):
                    if name:
                        found.append((name, ((left + right) // 2, (top + bottom) // 2)))
            return found
        time.sleep(1)
    sys.exit("the screen can't be read")


def wait_for(*names, seconds=60):
    """The place of the first of these names that is on the screen."""
    end = time.time() + seconds
    while True:
        found = screen()
        for n, at in found:
            if n in names:
                return at
        # On slow emulators, Android's home screen may hang, which isn't ours.
        shown = dict(found)
        if "Quickstep isn't responding" in shown and "Wait" in shown:
            tap_at(shown["Wait"])
        if time.time() > end:
            print(adb("logcat", "-d", "-t", "300", "*:E"))
            sys.exit(f"{names} doesn't appear, only {[n for n, _ in found]}")


def tap_at(position):
    adb("shell", "input", "tap", *map(str, position))


def tap(name):
    tap_at(wait_for(name))


def main():
    print(adb("install", "-r", sys.argv[1]).strip())
    # The app says so in its settings.
    if "android.permission.INTERNET" in adb("shell", "dumpsys", "package", PACKAGE):
        sys.exit("the app asks for the internet")
    adb("logcat", "-c")
    adb("shell", "am", "start", "-W", "-n", f"{PACKAGE}/{ACTIVITY}")
    tap("Start")  # below the introduction, which only appears the first time
    for key in ("7", "Times", "8", "Enter"):
        tap(key)
    wait_for("56")  # Giac, in its process
    print("the calculator works")
    tap("Python")
    tap("Run")
    # Python, in its process, and back. The picture may push the text out of sight.
    wait_for("3 squared is 9", "Picture with 400 points")
    print("Python works")
    tap("Settings")
    tap("Degrees")
    tap("Back")
    tap("Calculator")
    wait_for("Angles in degrees")
    print("the settings work")
    # Turning the phone makes Android build the whole screen again.
    adb("shell", "settings", "put", "system", "accelerometer_rotation", "0")
    for rotation in ("1", "0"):
        adb("shell", "settings", "put", "system", "user_rotation", rotation)
        time.sleep(3)
        wait_for("56")
        tap("9")
    tap("Enter")
    wait_for("99")  # one digit from each way up
    print("turning the phone works")
    crashes = [line for line in adb("logcat", "-d").splitlines() if "FATAL" in line]
    if crashes:
        sys.exit("\n".join(crashes))


main()
