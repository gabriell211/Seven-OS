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
    'app version com.google.android.gms')
        [ "$scenario" = services ] || exit 1
        if [ -e "$DEVICE_LOG.$scenario" ]; then printf '12 %064d\n' 2; fi ;;
    'app version org.example.notes')
        if [ -e "$DEVICE_LOG.$scenario" ] && [ "$scenario" != "stale" ]; then
            code=12
            if [ "$scenario" = wrong ]; then code=9; fi
            printf '%s %064d\n' "$code" 2
        elif [ "$scenario" != gone ] && [ "$scenario" != fresh ]; then
            printf '12 %064d\n' 1
        fi ;;
    'app install '*)
        [ "$#" = 3 ] && [ -f "$3" ] && [ "$scenario" != rejected ] || exit 1
        touch "$DEVICE_LOG.$scenario" ;;
    'app list')
        id=org.example.notes
        if [ "$scenario" = other ]; then id="$id.extra"; fi
        printf 'Name: Notes\npackageName: %s\ncategories:\n\tandroid.intent.category.LAUNCHER\n' "$id" ;;
    'app launch org.example.notes') [ "$scenario" != denied ] ;;
    *) echo invalid >> "$DEVICE_LOG"; exit 1 ;;
esac
