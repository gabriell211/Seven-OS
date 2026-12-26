#!/bin/sh
# Protocol fixture only. Never call the workstation's adb server or target a phone.
set -eu
mode=${DEVICE_TEST:-boot}
invalid() { echo invalid >> "$DEVICE_LOG"; exit 1; }
[ "$1" = -P ] && [ "$2" = 15037 ] && [ "$3" = -s ] && [ "$4" = 127.0.0.1:14555 ] || invalid
shift 4
case "$*" in
    get-state) echo device ;;
    'shell getprop sys.boot_completed') echo 1 ;;
    'push /tmp/An app/package.apk /data/local/tmp/seven-'*.apk)
        [ "$#" = 3 ] || invalid
        printf '%s' "$3" > "$DEVICE_LOG.path"
        [ "$mode" != "failed-push" ] || exit 1 ;;
    'shell rm -f /data/local/tmp/seven-'*.apk)
        [ "$4" = "$(cat "$DEVICE_LOG.path")" ] || invalid
        echo "$mode cleanup" >> "$DEVICE_LOG" ;;
    'shell pm install -r /data/local/tmp/seven-'*.apk)
        [ "$5" = "$(cat "$DEVICE_LOG.path")" ] || invalid
        echo "$mode install" >> "$DEVICE_LOG"
        case "$mode" in
            signature) echo 'Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE]' ;;
            wrong-abi) echo 'Failure [INSTALL_FAILED_NO_MATCHING_ABIS]' ;;
            *) printf 'Performing Install\r\nSuccess\r\n' ;;
        esac ;;
    'shell pm path org.example.notes')
        case "$mode" in
            unconfirmed|gone) exit 0 ;;
            *) echo 'package:/data/app/notes/base.apk' ;;
        esac ;;
    'shell am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -p org.example.notes')
        echo "$mode launch" >> "$DEVICE_LOG"
        if [ "$mode" = no-launcher ]; then echo 'Error: no activity'; else echo 'Status: ok'; fi ;;
    *) invalid ;;
esac
