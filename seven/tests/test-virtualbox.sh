#!/usr/bin/env bash
# Linux, Bash e VirtualBox 7.2.24. Execute como usuário comum, sem sudo.
# bash seven/tests/test-virtualbox.sh ./seven-os-live.iso ./resultados
# A ISO de validação (SEVEN_VALIDATE_VM=1) envia os marcos por COM1 e desliga
# sozinha. Uma ISO comum também gera capturas, mas não comprova o boot pelo log.
# A validação de imagem exige Python 3 com Pillow. Inspecione os PNGs
# para verificar a aparência. SEVEN_VBOX_TIMEOUT limita cada boot em segundos.
set -Eeuo pipefail
umask 077
export LC_ALL=C

if [[ $# != 2 || -z $1 || -z $2 ]]; then
    echo "Uso: bash $0 CAMINHO_DA_ISO PASTA_DE_RESULTADOS" >&2
    exit 2
fi
tests=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
iso=$(realpath -e -- "$1")
[[ -f $iso && -r $iso && -s $iso ]] || { echo "ISO vazia ou ilegível." >&2; exit 2; }
limit=${SEVEN_VBOX_TIMEOUT:-2100}
[[ $limit =~ ^[1-9][0-9]{0,4}$ ]] || { echo "Informe o limite em segundos." >&2; exit 2; }
command -v VBoxManage >/dev/null || { echo "VBoxManage não encontrado." >&2; exit 2; }
mkdir -p -- "$2"
out=$(mktemp -d "$(realpath -e -- "$2")/seven-vbox.XXXXXXXX")
echo "Resultados em $out"
sha256sum -- "$iso" > "$out/iso.sha256"

vbox() {
    timeout --kill-after=10s 60s VBoxManage "$@"
}

capturar() {
    local arquivo=$1
    if vbox controlvm "$id" screenshotpng "$pasta/quadro.png" && [[ -s $pasta/quadro.png ]]; then
        mv -- "$pasta/quadro.png" "$pasta/$arquivo.png"
        printf '%ds %s.png\n' "$((SECONDS-inicio))" "$arquivo" >> "$pasta/capturas.log"
    fi
    return 0
}

conferir_imagem() {
    # O log identifica a sessão. A captura identifica saídas pretas ou uniformes.
    python3 -I - "$1" <<'PY'
import sys
from PIL import Image, ImageStat

with Image.open(sys.argv[1], formats=["PNG"]) as imagem:
    cinza = imagem.convert("L")
    estatistica = ImageStat.Stat(cinza)
    print("Captura", imagem.size, "brilho médio", estatistica.mean[0], "desvio", estatistica.stddev[0])
    if estatistica.mean[0] < 3 or estatistica.stddev[0] < 3:
        sys.exit("Saída preta ou quase uniforme. Inspecione a captura.")
PY
}

limpar() {
    local rc=$?
    trap - EXIT HUP INT TERM
    set +e
    if [[ $criada == 1 ]]; then
        vbox showvminfo "$id" --machinereadable > "$pasta/final.txt"
        if ! grep -Fxq 'VMState="poweroff"' "$pasta/final.txt"; then
            vbox controlvm "$id" poweroff
        fi
        # Preserve o log antes de remover a máquina. A mídia nunca é excluída.
        if [[ -f $pasta/vms/$nome/Logs/VBox.log ]]; then
            cp -- "$pasta/vms/$nome/Logs/VBox.log" "$pasta/VBox.log" || rc=1
        fi
        if [[ $anexada == 1 ]] && ! vbox storageattach "$id" --storagectl SATA \
                --port 0 --device 0 --type dvddrive --medium none; then
            echo "Falha ao ejetar a ISO. Perfil preservado para inspeção." >&2
            rc=1
        elif vbox unregistervm "$id" --delete; then
            touch "$pasta/removida"
        else
            echo "Não foi possível remover a VM de teste $id." >&2
            rc=1
        fi
    fi
    exit "$rc"
}

testar_placa() (
    set -Eeuo pipefail
    placa=$1
    pasta=$out/$placa
    serial=$pasta/serial.log
    id=$(cat /proc/sys/kernel/random/uuid)
    nome=Seven-$placa-$id
    criada=0
    anexada=0
    mkdir "$pasta"/{perfil,vms}
    export VBOX_USER_HOME="$pasta/perfil" VBOX_IPC_SOCKETID="seven-$id"
    trap limpar EXIT
    trap 'exit 130' INT TERM HUP
    vbox --version
    vbox createvm --name "$nome" --uuid "$id" --ostype Linux_64 --basefolder "$pasta/vms" --register
    criada=1
    printf '%s\n' "$id" > "$pasta/uuid"
    vbox modifyvm "$id" --memory=8192 --cpus=2 --vram=128 --firmware=efi64 \
        --ioapic=on --graphicscontroller="$placa" --accelerate-3d=off \
        --nic1=none --audio-enabled=off --boot1=dvd --boot2=none --boot3=none --boot4=none \
        --uart1 0x3F8 4 --uart-mode1 file "$serial"
    # Somente a imagem de validação reconhece esses dados de teste em guest-smoke.sh.
    vbox setextradata "$id" VBoxInternal/Devices/efi/0/Config/DmiSystemProduct SevenOS-Validation
    vbox setextradata "$id" VBoxInternal/Devices/efi/0/Config/DmiSystemSerial live
    vbox storagectl "$id" --name SATA --add sata --controller IntelAhci --portcount 1
    vbox storageattach "$id" --storagectl SATA --port 0 --device 0 --type dvddrive --medium "$iso"
    anexada=1
    vbox showvminfo "$id" --machinereadable > "$pasta/configuracao.txt"
    for linha in 'memory=8192' 'vram=128' 'cpus=2' 'firmware="EFI64"' 'nic1="none"' \
                 'boot1="dvd"' "graphicscontroller=\"$placa\""; do
        grep -Fxq "$linha" "$pasta/configuracao.txt" || { echo "Configuração ausente: $linha"; exit 1; }
    done
    if grep -E '^nic[0-9]+=' "$pasta/configuracao.txt" | grep -Ev '^nic[0-9]+="none"$'; then
        echo "Adaptador de rede ativo. Teste interrompido."
        exit 1
    fi

    : > "$serial"
    vbox startvm "$id" --type=headless
    inicio=$SECONDS
    proxima=2
    while :; do
        estado=$(vbox showvminfo "$id" --machinereadable | sed -n 's/^VMState="\([^"]*\)"$/\1/p')
        decorrido=$((SECONDS-inicio))
        if (( decorrido >= limit )); then
            echo "Tempo esgotado após $decorrido segundos."
            exit 1
        fi
        case "$estado" in
            poweroff) break ;;
            running|starting|stopping) ;;
            *) echo "Estado inesperado da máquina: $estado"; exit 1 ;;
        esac
        if [[ $estado == running ]]; then
            tr -d '\r' < "$serial" > "$pasta/parcial.txt"
            if [[ ! -s $pasta/desktop.png ]] && grep -Eq '^SEVEN_(FRAME_VISIBLE|DESKTOP_OK) live$' "$pasta/parcial.txt"; then
                capturar desktop
            elif [[ ! -s $pasta/aplicativos.png ]] && grep -Eq '^SEVEN_APP_FRAME_READY seven-' "$pasta/parcial.txt"; then
                capturar aplicativos
            elif (( decorrido >= proxima )); then
                if [[ -s $pasta/inicio.png ]]; then capturar ultima; else capturar inicio; fi
                proxima=$((decorrido+15))
            fi
            if grep -Eq 'Kernel panic|not syncing|VFS: Unable to mount root|SEVEN_BOOT_FAILED|SEVEN_APFS_FAILED' "$pasta/parcial.txt"; then
                capturar falha
                echo "O convidado registrou uma falha de inicialização."
                exit 1
            fi
        fi
        sleep 1
    done

    # O próprio convidado precisa desligar após a sequência completa.
    # Uma captura do firmware, do GRUB ou de uma VM ligada não basta.
    if ! SEVEN_BUILD_DIR="$pasta" bash "$tests/test-boot.sh" --check-log "$serial" live 0; then
        echo "Inicialização não confirmada. Confira o log serial e as capturas."
        exit 1
    fi
    case "$placa" in
        vboxvga) driver=vboxvideo ;;
        vmsvga) driver=vmwgfx ;;
    esac
    if ! tr -d '\r' < "$serial" | grep -E "^SEVEN_DRM card[0-9]+ $driver$"; then
        echo "Não foi possível confirmar o driver $driver no convidado."
        exit 1
    fi
    imagem="$pasta/desktop.png"
    if [[ ! -s $imagem ]]; then imagem="$pasta/aplicativos.png"; fi
    if [[ ! -s $imagem ]] || ! conferir_imagem "$imagem"; then
        echo "Imagem do desktop não confirmada. Confira as capturas e a disponibilidade do Pillow."
        exit 1
    fi
)

resultado=0
for gpu in vboxvga vmsvga; do
    mkdir "$out/$gpu"
    echo "Testando $gpu"
    # Preserve o segundo diagnóstico se a primeira máquina falhar.
    set +e
    testar_placa "$gpu" > "$out/$gpu/execucao.log" 2>&1
    codigo=$?
    set -e
    cat "$out/$gpu/execucao.log"
    if (( codigo == 130 )); then exit 130; fi
    if [[ -e $out/$gpu/uuid && ! -e $out/$gpu/removida ]]; then
        echo "Limpeza incompleta. Não será iniciada outra máquina." >&2
        exit 1
    fi
    if (( codigo == 0 )); then
        echo "SEVEN_VBOX_BOOT_OK $gpu" | tee -a "$out/$gpu/execucao.log"
    else
        echo "Teste de $gpu inconclusivo ou com falha. Confira $out/$gpu." >&2
        resultado=1
    fi
done
exit "$resultado"
