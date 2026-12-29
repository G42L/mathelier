# Shared by the scripts for Linux and macOS: finds the Android SDK, the NDK,
# Java and Rust, and says what to install if something is missing.
# Written for bash 3.2, the version that macOS has.
# shellcheck shell=bash

NDK_VERSION=28.2.13676358

fail() { echo "Error: $*" >&2; exit 1; }
need() { command -v "$1" > /dev/null || fail "$1 is missing. $2"; }

# Gradle 9.1 runs on Java 17 to 25. macOS has a "java" that only says that
# Java isn't installed, so the version has to be asked.
java_works() {
    local major
    major=$("$1" -version 2>&1 | sed -n 's/^.*version "\([0-9]*\).*$/\1/p' | head -1)
    [ -n "$major" ] && [ "$major" -ge 17 ] && [ "$major" -le 25 ]
}

find_java() {
    if [ -n "${JAVA_HOME:-}" ] && java_works "$JAVA_HOME/bin/java"; then
        export PATH=$JAVA_HOME/bin:$PATH
        return
    fi
    if command -v java > /dev/null && java_works java; then
        unset JAVA_HOME
        return
    fi
    # The one that comes with Android Studio.
    local dir
    for dir in \
        "/Applications/Android Studio.app/Contents/jbr/Contents/Home" \
        "$HOME/Applications/Android Studio.app/Contents/jbr/Contents/Home" \
        "$HOME/android-studio/jbr" /opt/android-studio/jbr /usr/local/android-studio/jbr \
        /snap/android-studio/current/jbr; do
        if [ -x "$dir/bin/java" ] && java_works "$dir/bin/java"; then
            export JAVA_HOME=$dir PATH=$dir/bin:$PATH
            return
        fi
    done
    fail "no Java 17 to 25. Install Android Studio, or JDK 21."
}

# Everything needed to build the app for the given processors.
find_tools() {
    case "$(uname -s)" in
        Darwin)
            : "${ANDROID_HOME:=$HOME/Library/Android/sdk}"
            xcode-select -p > /dev/null 2>&1 || fail "Apple's command line tools are missing. Run: xcode-select --install"
            ;;
        Linux) : "${ANDROID_HOME:=$HOME/Android/Sdk}" ;;
        *) fail "this script is for Linux and macOS" ;;
    esac
    export ANDROID_HOME
    [ -d "$ANDROID_HOME" ] || fail "no Android SDK in $ANDROID_HOME. Start Android Studio once, or set ANDROID_HOME."
    export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/$NDK_VERSION
    [ -d "$ANDROID_NDK_HOME" ] || fail "NDK $NDK_VERSION is missing. In Android Studio: Settings, Languages & Frameworks,
Android SDK, SDK Tools, tick Show Package Details, then NDK (Side by side) $NDK_VERSION."
    find_java
    export PATH=$PATH:$HOME/.cargo/bin
    need rustup "Install Rust from https://rustup.rs."
    need cargo "Install Rust from https://rustup.rs."

    local abi
    for abi in "$@"; do
        case $abi in
            arm64-v8a) rustup target add aarch64-linux-android ;;
            x86_64)
                rustup target add x86_64-linux-android
                [ -e third_party/gmp-android-x86_64/lib/libmpfr.a ] || need make "Install it with your package manager."
                ;;
            *) fail "Mathelier isn't made for $abi processors" ;;
        esac
    done
    command -v cargo-ndk > /dev/null || cargo install cargo-ndk --locked
    scripts/fetch-giac.sh
    case " $* " in *" x86_64 "*) scripts/build-gmp-x86_64.sh ;; esac
}

# Minutes since 1 December 2026, such as 40881. Grows all the time, on
# any computer, and also in a copy of the project without its history.
version_code() { echo $((($(date +%s) - 1796083200) / 60)); }

# Whether this is a clone, and not a ZIP inside some other repository.
has_history() {
    [ "$(git rev-parse --is-inside-work-tree 2> /dev/null)" = true ] && [ -z "$(git rev-parse --show-prefix)" ]
}

# The commit that this copy of the project is, with a + if files were changed.
# In a ZIP, GitHub has written it into commit.txt. Nothing if nobody knows.
commit_name() {
    local name
    if has_history; then
        name=$(git rev-parse --short HEAD) || return 0
        [ -z "$(git status --porcelain)" ] || name=$name+
    else
        name=$(cat scripts/commit.txt 2> /dev/null) || return 0
    fi
    case $name in *Format*) ;; *) echo "$name" ;; esac
}
