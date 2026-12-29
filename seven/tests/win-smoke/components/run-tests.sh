#!/bin/sh
# Linux, inside the disposable Wine QA session. Reuse one explicit prefix.
set -eu
cd "$(dirname "$0")"
prefix=${SEVEN_WINDOWS_PREFIX:-${WINEPREFIX:-}}
case "$prefix" in
    /*) ;;
    *) echo "Informe WINEPREFIX ou SEVEN_WINDOWS_PREFIX com caminho absoluto de teste." >&2; exit 2 ;;
esac
export WINEPREFIX="$prefix" SEVEN_WINDOWS_PREFIX="$prefix"
runner=${RUNNER:-seven-winexec}
run_test() {
    file=$1
    expected=$2
    result=0
    output=$("$runner" "$PWD/$file") || result=$?
    printf '%s\n' "$output"
    if [ "$result" -ne 0 ]; then
        printf '%s terminou com código %s\n' "$file" "$result" >&2
        return "$result"
    fi
    if ! printf '%s\n' "$output" | grep -Fq "$expected"; then
        printf '%s encerrou sem a confirmação esperada\n' "$file" >&2
        return 3
    fi
}
run_test vc-x86.exe SEVEN_VC140_X86_OK
run_test vc-x64.exe SEVEN_VC140_X64_OK
run_test framework.exe SEVEN_DOTNET4_OK
run_test range-clr2.exe SEVEN_NET_CLR2_OK
run_test range-clr4.exe SEVEN_NET_CLR4_OK
run_test dx-x86.exe SEVEN_DX_X86_OK
run_test dx-x64.exe SEVEN_DX_X64_OK
printf '%s\n' SEVEN_WINDOWS_RUNTIMES_OK
