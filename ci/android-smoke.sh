#!/usr/bin/env bash
# Boot-test the APK twice on the emulator: once with its native x86_64 libs, and once forced onto the
# arm64-v8a libs (the ABI real phones use) through the image's ARM translation layer.
mkdir -p smoke
APK=$(ls apk/*.apk | head -1)
PKG=app.dotsandboxes.lboxes
adb root >/dev/null 2>&1 || true
sleep 3
{
  echo "apk: $APK"
  echo "device abilist: $(adb shell getprop ro.product.cpu.abilist | tr -d '\r')"
  echo "sdk: $(adb shell getprop ro.build.version.sdk | tr -d '\r')"
} | tee smoke/summary.txt

run_case() {
  local name=$1; shift
  local selftest=${SELFTEST:-0}
  mkdir -p "smoke/$name"
  adb uninstall "$PKG" >/dev/null 2>&1 || true
  { echo "== case $name (install flags: $*)"; adb install -r "$@" "$APK" 2>&1; } | tee "smoke/$name/summary.txt"
  adb shell setprop debug.lboxes.selftest "$selftest"
  adb logcat -c
  adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 2>&1 | tail -2 | tee -a "smoke/$name/summary.txt"
  sleep ${WAIT:-25}
  local PID
  PID=$(adb shell pidof "$PKG" | tr -d '\r')
  if [ -n "$PID" ]; then
    echo "RESULT[$name]: app still running (pid $PID)" | tee -a "smoke/$name/summary.txt" smoke/summary.txt
    # which native library did the process actually map? (arm64 path => ARM code is executing)
    adb shell "cat /proc/$PID/maps" 2>/dev/null | grep -m4 -E "liblboxes|lib/(arm64|x86_64)" > "smoke/$name/maps.txt" || true
    echo "primary ABI: $(adb shell dumpsys package "$PKG" | grep -m1 primaryCpuAbi | tr -d '\r')" | tee -a "smoke/$name/summary.txt" smoke/summary.txt
  else
    echo "RESULT[$name]: app is NOT running (crashed or exited)" | tee -a "smoke/$name/summary.txt" smoke/summary.txt
  fi
  adb logcat -d > "smoke/$name/logcat_full.txt" 2>&1
  if [ "$selftest" = "1" ]; then
    grep -E "LBOXES_SELFTEST" "smoke/$name/logcat_full.txt" > "smoke/$name/selftest.txt" || true
    if grep -q "LBOXES_SELFTEST done" "smoke/$name/selftest.txt" 2>/dev/null; then
      echo "SELFTEST[$name]: a whole game was played by the app itself ($(tail -1 "smoke/$name/selftest.txt" | sed 's/.*LBOXES_SELFTEST//'))" | tee -a "smoke/$name/summary.txt" smoke/summary.txt
    else
      echo "SELFTEST[$name]: DID NOT COMPLETE (property unreadable by the app, or it crashed mid-game)" | tee -a "smoke/$name/summary.txt" smoke/summary.txt
    fi
  fi
  grep -iE "FATAL|AndroidRuntime|UnsatisfiedLink|panicked|SIGSEGV|signal 11|Fatal signal|native_bridge|ndk_translation|houdini|lboxes" "smoke/$name/logcat_full.txt" | head -200 > "smoke/$name/logcat_filtered.txt"
  adb exec-out screencap -p > "smoke/$name/screen.png" 2>/dev/null || true
  adb shell am force-stop "$PKG" || true
}

run_case native_x86_64
SELFTEST=1 WAIT=60 run_case selftest_x86_64
if adb shell getprop ro.product.cpu.abilist | grep -q arm64; then
  run_case arm64 --abi arm64-v8a
else
  echo "SKIPPED[arm64]: this emulator image has no ARM translation (abilist: $(adb shell getprop ro.product.cpu.abilist | tr -d '\r'))" | tee -a smoke/summary.txt
fi
exit 0
