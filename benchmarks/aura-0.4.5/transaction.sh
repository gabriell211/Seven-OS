#!/bin/sh
# Teste de um único pacote local, sem rede, dependências ou scripts de instalação.
# A reversão reinstala a versão anterior. Não testa reversão do SO nem slots A/B.
set -eu
umask 077
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
printf '%s\n' 'TX BEGIN scope=local_deb versions=1-2-1 os_rollback=not_tested'
stage=setup
work=
finish() {
    rc=$?
    trap - 0 HUP INT TERM
    case "$work" in
        /tmp/seven-tx.????????) rm -rf -- "$work" || rc=1 ;;
    esac
    if [ "$rc" -ne 0 ]; then
        printf 'TX FAIL stage=%s rc=%s\n' "$stage" "$rc"
    else
        printf '%s\n' 'TX PASS scope=local_deb versions=1-2-1 os_rollback=not_tested'
    fi
    exit "$rc"
}
trap finish 0
trap 'exit 1' HUP INT TERM
for tool in mktemp dpkg dpkg-deb dpkg-query date sha256sum env grep; do
    command -v "$tool" >/dev/null || { stage="missing-$tool"; exit 1; }
done
# dpkg reads system configuration even when installing in a separate root.
# Do not run global integration hooks during this isolated measurement.
for cfg in /etc/dpkg/dpkg.cfg /etc/dpkg/dpkg.cfg.d/*; do
    [ -f "$cfg" ] || continue
    if grep -Eq '^[[:space:]]*(-{1,2})?(pre-invoke|post-invoke|status-logger)([=[:space:]]|$)' "$cfg"; then
        stage=global-hooks
        exit 1
    else
        [ "$?" -eq 1 ] || exit 1
    fi
done
work=$(mktemp -d /tmp/seven-tx.XXXXXXXX)
root="$work/root"
db="$root/var/lib/dpkg"
name=seven-tx-probe
payload="usr/share/$name/version"
mkdir -p "$db/updates" "$db/info" "$db/triggers" "$work/home" "$work/tmp"
: > "$db/status"
cd "$work"
isolated() {
    env -i PATH="$PATH" LC_ALL=C HOME="$work/home" TMPDIR="$work/tmp" \
        SOURCE_DATE_EPOCH=1700000000 "$@"
}
sha() {
    value=$(sha256sum < "$1") || return 1
    printf '%s\n' "${value%% *}"
}
stage=build
for v in 1 2; do
    mkdir -p "$v/DEBIAN" "$v/usr/share/$name"
    chmod 755 "$v" "$v/DEBIAN" "$v/usr" "$v/usr/share" "$v/usr/share/$name"
    printf 'Package: %s\nVersion: %s\nArchitecture: all\nMaintainer: QA <qa@example.invalid>\nDescription: Local transaction probe\n' \
        "$name" "$v" > "$v/DEBIAN/control"
    printf 'Seven transaction probe v%s\n' "$v" > "$v/$payload"
    chmod 644 "$v/DEBIAN/control" "$v/$payload"
    # Keep the caller's uid/gid so a normal user can unpack the test package.
    isolated dpkg-deb -Zgzip --build "$v" "$v.deb" >build.log 2>&1
    sha "$v/$payload" > "$v.expected"
done
v1=$(sha 1.deb)
v2=$(sha 2.deb)
[ "$v1" != "$v2" ]

# The same digest gate protects the install, update and downgrade. A mismatch
# is rejected by this harness before invoking dpkg, not by dpkg itself.
apply_package() {
    actual=$(sha "$1.deb") || return 1
    [ "$actual" = "$2" ] || return 70
    isolated dpkg --root="$root" --admindir="$db" --log="$work/dpkg.log" \
        --no-triggers --force-not-root --install "$work/$1.deb" >install.log 2>&1 || return 1
}
verify_state() {
    state=$(isolated dpkg-query --admindir="$db" --show --showformat='${Status} ${Version}' "$name")
    [ "$state" = "install ok installed $1" ]
    [ -f "$root/$payload" ] && [ ! -L "$root/$payload" ] || exit 1
    read -r expected < "$1.expected"
    digest=$(sha "$root/$payload")
    [ "$digest" = "$expected" ]
}
measure() {
    stage=$1
    start=$(date +%s%3N)
    apply_package "$2" "$3"
    verify_state "$2"
    end=$(date +%s%3N)
    [ "$end" -ge "$start" ]
    printf 'TX OK stage=%s version=%s verified_ms=%s sha256=%s\n' "$stage" "$2" "$((end-start))" "$digest"
}
measure install 1 "$v1"
stage=invalid-digest
log_before=$(sha dpkg.log)
if apply_package 2 "$v1"; then exit 1; else [ "$?" -eq 70 ] || exit 1; fi
[ "$(sha dpkg.log)" = "$log_before" ]
verify_state 1
printf 'TX OK stage=invalid-digest rejected_before_dpkg=yes version=1 sha256=%s\n' "$digest"
measure update 2 "$v2"
measure rollback 1 "$v1"
