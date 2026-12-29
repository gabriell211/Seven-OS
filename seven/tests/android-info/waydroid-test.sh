#!/bin/sh
set -eu
case $1 in
    -q) shift ;;
    *) exit 1 ;;
esac
scenario="$DEVICE_TEST"
echo "$scenario $*" >> "$DEVICE_LOG"
case "$*" in
    status) printf 'Session:\tRUNNING\nContainer:\tRUNNING\n' ;;
    'prop get sys.boot_completed') echo 1 ;;
    'prop get persist.waydroid.multi_windows') echo true ;;
    'prop get ro.product.cpu.abilist')
        case "$scenario" in
            arm32) echo 'x86_64,x86,armeabi-v7a' ;;
            missingabi) echo 'x86_64,x86,arm64-v8a-extra' ;;
            emptyabi) : ;;
            failedabi) echo 'x86,arm64-v8a'; exit 1 ;;
            *) echo 'x86_64,x86,arm64-v8a' ;;
        esac ;;
    'prop get ro.dalvik.vm.native.bridge')
        case "$scenario" in
            nobridge) echo 0 ;;
            invalidbridge) echo 'libbad.so extra' ;;
            emptybridge) : ;;
            failedbridge) echo 'libhoudini.so'; exit 1 ;;
            *) echo libndk_translation.so ;;
        esac ;;
    'app version com.google.android.gms')
        case "$scenario" in services|gsfready|gsferror) ;; *) exit 1 ;; esac
        if [ -e "$DEVICE_LOG.$scenario" ]; then printf '12 %064d\n' 2; fi ;;
    'app version com.google.android.gsf')
        case "$scenario" in
            services) : ;;
            gsfready) printf '33 %064d\n' 3 ;;
            *) exit 1 ;;
        esac ;;
    'app version org.example.notes'|'app version org.exemplo.calculadora')
        if [ -e "$DEVICE_LOG.$scenario" ] && [ "$scenario" != "stale" ]; then
            code=12
            if [ "$scenario" = wrong ]; then code=9; fi
            printf '%s %064d\n' "$code" 2
        elif [ "$scenario" != gone ] && [ "$scenario" != fresh ]; then
            printf '12 %064d\n' 1
        fi ;;
    'app install '*)
        [ "$#" = 3 ] && [ -f "$3" ] && [ "$scenario" != rejected ] || exit 1
        if [ "$scenario" = storage ]; then
            echo 'Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]' >&2
            exit 1
        fi
        touch "$DEVICE_LOG.$scenario" ;;
    'app list')
        id=org.example.notes
        if [ "$scenario" = other ]; then id="$id.extra"; fi
        printf 'Name: Notes\npackageName: %s\ncategories:\n\tandroid.intent.category.LAUNCHER\n' "$id" ;;
    'app launch org.example.notes') [ "$scenario" != denied ] ;;
    *) echo invalid >> "$DEVICE_LOG"; exit 1 ;;
esac
