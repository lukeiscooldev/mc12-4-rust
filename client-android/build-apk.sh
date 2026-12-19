#!/usr/bin/env bash
# Builds the minecraft-rs Android client APK.
#
# Works in two environments:
#   * Termux (on-device):  pkg install openjdk-17 aapt apksigner d8 rust
#     -> uses the Termux tools and the host rust target (aarch64-linux-android).
#   * CI / desktop with an Android SDK+NDK: env ANDROID_HOME (+ ANDROID_NDK_HOME)
#     -> cross-compiles native libs for arm64/armv7/x86_64 with the NDK.
#
# Output: client-android/out/minecraft-rs.apk
set -euo pipefail

cd "$(dirname "$0")"
ROOT="$(cd .. && pwd)"
OUT="out"
JNI_LIBS="jniLibs"
mkdir -p "$OUT" "$JNI_LIBS"

# ---------------------------------------------------------------------------
# Tool discovery
# ---------------------------------------------------------------------------
IS_TERMUX=0
if [ -n "${TERMUX_VERSION:-}" ] || [ -d /data/data/com.termux ]; then
    IS_TERMUX=1
fi

find_tool() { # find_tool <name> <search-dirs...>
    local name="$1"; shift
    if [ -n "${!name:-}" ] && [ -x "${!name}" ]; then
        echo "${!name}"; return 0
    fi
    for dir in "$@"; do
        if [ -x "$dir/$name" ]; then
            echo "$dir/$name"; return 0
        fi
    done
    command -v "$name" || true
}

BT_DIRS=()
if [ -n "${ANDROID_HOME:-}" ] && [ -d "$ANDROID_HOME/build-tools" ]; then
    for d in "$ANDROID_HOME"/build-tools/*; do
        [ -d "$d" ] && BT_DIRS+=("$d")
    done
    if [ "${#BT_DIRS[@]}" -gt 0 ]; then
        BT_DIRS=("$(printf '%s\n' "${BT_DIRS[@]}" | sort -V | tail -1)")
    fi
fi

AAPT2="$(find_tool aapt2 "$PREFIX/bin" "${BT_DIRS[@]:-}")"
AAPT="$(find_tool aapt "$PREFIX/bin" "${BT_DIRS[@]:-}")"
APKSIGNER="$(find_tool apksigner "$PREFIX/bin" "${BT_DIRS[@]:-}")"
ZIPALIGN="$(find_tool zipalign "$PREFIX/bin" "${BT_DIRS[@]:-}")"
JAVAC="$(find_tool javac "$PREFIX/opt/openjdk/bin" "${JAVA_HOME:-/nonexistent}/bin" /usr/lib/jvm/*/bin 2>/dev/null || true)"
KEYTOOL="$(find_tool keytool "$PREFIX/opt/openjdk/bin" "${JAVA_HOME:-/nonexistent}/bin" /usr/lib/jvm/*/bin 2>/dev/null || true)"

echo "==> aapt2:     ${AAPT2:-MISSING}"
echo "==> apksigner: ${APKSIGNER:-MISSING}"
echo "==> javac:     ${JAVAC:-MISSING}"

# android.jar: Termux doesn't ship platforms; fetch platform-34 once.
ANDROID_JAR="${ANDROID_JAR:-}"
if [ -z "$ANDROID_JAR" ]; then
    for cand in "${ANDROID_HOME:-/nonexistent}/platforms/android-34/android.jar" \
                "$PREFIX/share/android.jar" \
                "$PWD/out/android.jar"; do
        [ -f "$cand" ] && ANDROID_JAR="$cand" && break
    done
fi
if [ -z "$ANDROID_JAR" ] || [ ! -f "$ANDROID_JAR" ]; then
    echo "==> downloading android platform 34 (android.jar) ..."
    mkdir -p "$OUT/platform"
    curl -fsSL -o "$OUT/platform.zip" \
        "https://dl.google.com/android/repository/platform-34-ext7_r03.zip"
    unzip -oq "$OUT/platform.zip" -d "$OUT/platform"
    ANDROID_JAR="$(find "$OUT/platform" -name android.jar | head -1)"
fi
echo "==> android.jar: $ANDROID_JAR"

# ---------------------------------------------------------------------------
# 1. Native library (Rust)
# ---------------------------------------------------------------------------
if [ "$IS_TERMUX" = "1" ]; then
    echo "==> [termux] building cdylib for host target (aarch64-linux-android)"
    (cd "$ROOT/client-android/rust-jni" && cargo build --release)
    mkdir -p "$JNI_LIBS/arm64-v8a"
    cp "$ROOT/client-android/rust-jni/target/release/libminecraft_jni.so" \
       "$JNI_LIBS/arm64-v8a/"
else
    NDK="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/26.3.11579264}"
    TC="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
    echo "==> [ci] building cdylibs with NDK at $NDK"
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/aarch64-linux-android26-clang"
    export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$TC/armv7a-linux-androideabi26-clang"
    export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$TC/x86_64-linux-android26-clang"
    for triple in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android; do
        (cd "$ROOT/client-android/rust-jni" && cargo build --release --target "$triple")
    done
    mkdir -p "$JNI_LIBS/arm64-v8a" "$JNI_LIBS/armeabi-v7a" "$JNI_LIBS/x86_64"
    cp "$ROOT/client-android/rust-jni/target/aarch64-linux-android/release/libminecraft_jni.so" "$JNI_LIBS/arm64-v8a/"
    cp "$ROOT/client-android/rust-jni/target/armv7-linux-androideabi/release/libminecraft_jni.so" "$JNI_LIBS/armeabi-v7a/"
    cp "$ROOT/client-android/rust-jni/target/x86_64-linux-android/release/libminecraft_jni.so" "$JNI_LIBS/x86_64/"
fi

# ---------------------------------------------------------------------------
# 2. Java -> dex
# ---------------------------------------------------------------------------
echo "==> compiling java"
rm -rf "$OUT/classes" && mkdir -p "$OUT/classes"
# shellcheck disable=SC2046
"$JAVAC" --release 8 -nowarn -cp "$ANDROID_JAR" -d "$OUT/classes" \
    $(find java -name '*.java')

D8="$(find_tool d8 "$PREFIX/bin" "${BT_DIRS[@]:-}")"
if [ -z "$D8" ]; then
    # build-tools ship d8 as a jar wrapper; fall back to java -cp
    D8_JAR="$(find "${BT_DIRS[@]:-}" -name 'd8.jar' | head -1)"
    D8="java -cp $D8_JAR com.android.tools.r8.D8"
fi
echo "==> dexing with $D8"
if [ "$IS_TERMUX" = "1" ]; then
    "$D8" --min-api 26 --lib "$ANDROID_JAR" --output "$OUT" \
        $(find "$OUT/classes" -name '*.class')
else
    "$D8" --release --min-api 26 --lib "$ANDROID_JAR" --output "$OUT" \
        $(find "$OUT/classes" -name '*.class')
fi

# ---------------------------------------------------------------------------
# 3. APK assembly
# ---------------------------------------------------------------------------
echo "==> packaging"
UNALIGNED="$OUT/minecraft-rs.unaligned.apk"
rm -f "$UNALIGNED"
# aapt2 link compiles the manifest into an APK skeleton (no resources used).
"$AAPT2" link -o "$UNALIGNED" -I "$ANDROID_JAR" --manifest AndroidManifest.xml

STAGE="$OUT/stage"
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp "$OUT/classes.dex" "$STAGE/"
cp -r "$JNI_LIBS" "$STAGE/lib"
# Relative paths inside the APK, computed before changing directory.
LIB_ENTRIES=""
for f in $(find "$STAGE" -type f -name '*.so'); do
    LIB_ENTRIES="$LIB_ENTRIES ${f#"$STAGE"/}"
done
(cd "$STAGE" && "$AAPT" add "../$(basename "$UNALIGNED")" classes.dex $LIB_ENTRIES)

# ---------------------------------------------------------------------------
# 4. Align + sign
# ---------------------------------------------------------------------------
ALIGNED="$OUT/minecraft-rs.aligned.apk"
if [ -n "$ZIPALIGN" ]; then
    "$ZIPALIGN" -f 4 "$UNALIGNED" "$ALIGNED"
else
    cp "$UNALIGNED" "$ALIGNED"
fi

KS="debug.keystore"
if [ ! -f "$KS" ]; then
    echo "==> generating debug keystore"
    "$KEYTOOL" -genkeypair -keystore "$KS" -storepass android -keypass android \
        -alias androiddebugkey -dname "CN=Android Debug,O=Android,C=US" \
        -keyalg RSA -keysize 2048 -validity 10000
fi
"$APKSIGNER" sign --ks "$KS" --ks-pass pass:android \
    --key-pass pass:android --out "$OUT/minecraft-rs.apk" "$ALIGNED"

rm -f "$UNALIGNED" "$ALIGNED"
echo "==> done: $OUT/minecraft-rs.apk"
