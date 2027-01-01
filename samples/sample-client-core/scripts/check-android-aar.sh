#!/usr/bin/env bash
set -euo pipefail

usage() {
  echo "Usage: $0 AAR_PATH" >&2
}

if [ $# -ne 1 ]; then
  echo "error: exactly one argument is required: the AAR path" >&2
  usage
  exit 2
fi

AAR_PATH="$1"

# Resolve the AAR path to an absolute path.
case "$AAR_PATH" in
  /*) ;;
  *) AAR_PATH="$(pwd)/$AAR_PATH" ;;
esac

if [ ! -f "$AAR_PATH" ]; then
  echo "error: AAR file does not exist: $AAR_PATH" >&2
  exit 1
fi

AAR_FILENAME="$(basename "$AAR_PATH")"

# Require gradle on PATH.
if ! command -v gradle >/dev/null 2>&1; then
  echo "error: gradle not found in PATH" >&2
  exit 1
fi

# Require an Android SDK via ANDROID_HOME or ANDROID_SDK_ROOT.
if [ -z "${ANDROID_HOME:-}" ] && [ -z "${ANDROID_SDK_ROOT:-}" ]; then
  echo "error: no Android SDK found; set ANDROID_HOME or ANDROID_SDK_ROOT" >&2
  exit 1
fi

# Create a private work directory, cleaned up on exit.
if [ -n "${TMPDIR:-}" ]; then
  TMP_PARENT="$TMPDIR"
else
  TMP_PARENT="$HOME/.cache"
fi
mkdir -p "$TMP_PARENT"

WORK_DIR="$(mktemp -d "$TMP_PARENT/check-android-aar.XXXXXX")"

cleanup() {
  if [ -n "${WORK_DIR:-}" ] && [ -d "$WORK_DIR" ]; then
    rm -rf "$WORK_DIR"
  fi
}
trap cleanup EXIT

# Create the minimal Android library project.
mkdir -p "$WORK_DIR/src/main/kotlin/consumer" "$WORK_DIR/libs"

cat > "$WORK_DIR/settings.gradle.kts" <<'EOF'
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "aar-consumer"
EOF

cat > "$WORK_DIR/build.gradle.kts" <<EOF
plugins {
    id("com.android.library") version "8.7.3"
    id("org.jetbrains.kotlin.android") version "2.1.10"
}

android {
    namespace = "com.aidmvvm.aarconsumer"
    compileSdk = 35

    defaultConfig {
        minSdk = 24
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation(files("libs/$AAR_FILENAME"))
    implementation("net.java.dev.jna:jna:5.16.0@aar")
}
EOF

cat > "$WORK_DIR/src/main/AndroidManifest.xml" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" />
EOF

cat > "$WORK_DIR/src/main/kotlin/consumer/AarConsumer.kt" <<'EOF'
package consumer

import uniffi.sample_client_core.SampleApp

fun consumeSampleApp(app: SampleApp): SampleApp {
    return app
}
EOF

cp -- "$AAR_PATH" "$WORK_DIR/libs/$AAR_FILENAME"

# Compile the library's Kotlin, using a Gradle home inside the work
# directory so the user's Gradle home is not required.
export GRADLE_USER_HOME="$WORK_DIR/.gradle"

echo "Compiling AAR consumer against $AAR_PATH..." >&2
if ! (cd "$WORK_DIR" && gradle --no-daemon compileDebugKotlin); then
  echo "error: gradle compileDebugKotlin failed for AAR: $AAR_PATH" >&2
  exit 1
fi

# Verify the compiled output exists.
if [ -z "$(find "$WORK_DIR/build" -type f -name 'AarConsumer*.class' -print -quit 2>/dev/null)" ]; then
  echo "error: expected AarConsumer class file not found under $WORK_DIR/build" >&2
  exit 1
fi

echo "OK: AAR consumer compiled successfully against $AAR_PATH" >&2
