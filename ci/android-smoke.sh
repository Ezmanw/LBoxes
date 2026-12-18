#!/usr/bin/env bash
# Install + launch the APK on the running emulator; record whether it survives and what it logged.
mkdir -p smoke
APK=$(ls apk/*.apk | head -1)
echo "apk: $APK" | tee smoke/summary.txt
adb install -r "$APK" 2>&1 | tee -a smoke/summary.txt
adb logcat -c
adb shell monkey -p app.lboxes.dotsandboxes -c android.intent.category.LAUNCHER 1 2>&1 | tee -a smoke/summary.txt
sleep 25
PID=$(adb shell pidof app.lboxes.dotsandboxes | tr -d '\r')
if [ -n "$PID" ]; then echo "RESULT: app still running (pid $PID)" | tee -a smoke/summary.txt; else echo "RESULT: app is NOT running (crashed or exited)" | tee -a smoke/summary.txt; fi
adb logcat -d > smoke/logcat_full.txt 2>&1
grep -iE "lboxes|quad|miniquad|FATAL|AndroidRuntime|UnsatisfiedLink|panicked|signal 11|SIGSEGV|DEBUG" smoke/logcat_full.txt | head -300 > smoke/logcat_filtered.txt
adb exec-out screencap -p > smoke/screen.png 2>/dev/null || true
adb shell dumpsys activity activities 2>/dev/null | grep -iE "lboxes|dotsandboxes" | head -10 > smoke/activities.txt
exit 0
