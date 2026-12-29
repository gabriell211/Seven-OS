# Snapshots pessoais do Seven OS

O comando `seven-snapshots` requer um console administrativo. Cada ID identifica dois snapshots Btrfs somente para leitura, um de `@home` (`/home`) e outro de `@apps` (`/opt/seven-apps`). Ambos ficam em `@snapshots` no mesmo volume LUKS2. A reversão dos sistemas A/B é independente.

## Criar e consultar

Feche os aplicativos e interrompa as gravações. O Btrfs cria os dois snapshots em sequência. Para dados que exigem consistência entre pastas, prefira a sessão Live com o volume em repouso. A ferramenta recusa subvolumes aninhados porque o Btrfs não os inclui no snapshot do diretório pai.

```sh
seven-snapshots criar
seven-snapshots listar
```

Use apenas um ID indicado como *somente leitura*. A data no ID está em UTC. O sistema instalado usa o nível superior do Btrfs em `/run/seven-root/data`. Os snapshots compartilham blocos com os arquivos e ocupam mais espaço à medida que eles mudam. Mantenha também uma cópia em outro dispositivo.

## Restaurar pela mídia Live

1. Inicie uma sessão Live confiável, fora do instalador. Identifique o disco e desbloqueie o volume pessoal pelo console local. Digite a senha somente quando o utilitário de desbloqueio solicitar. Confirme que o mapeamento correto é `/dev/mapper/seven-data` e que nenhum subvolume dele está montado. Use a sessão de recuperação sem outros usuários ou serviços acessando o disco.
2. Em um console administrativo, monte apenas o nível superior. Se já estiver montado nesse local com as mesmas opções, passe direto à listagem.

```sh
mkdir -m 0700 /run/seven-resgate
mount -t btrfs -o subvolid=5,rw,nosuid,nodev,noexec /dev/mapper/seven-data /run/seven-resgate
seven-snapshots listar
```

3. Substitua `ID` pelo identificador completo. Confira a escolha antes de confirmar no console.

```sh
seven-snapshots restaurar ID
```

A ferramenta cria duas cópias graváveis, troca os nomes dos subvolumes e guarda os originais completos em `@snapshots/anteriores-…`. O par somente para leitura continua disponível. Nenhuma cópia é excluída automaticamente. Confira a procedência dos dados e aplicativos antes de voltar a usá-los.

Se faltar energia durante a troca, o sistema instalado bloqueia a partida ao encontrar `@snapshots/.restaurando`. Repita a montagem na mídia Live, consulte `seven-snapshots listar` e retome a restauração com o mesmo ID. Preserve o marcador e os originais. Uma preparação incompleta ainda não publicada fica separada das cópias válidas.

4. Após a confirmação de sucesso, saia da pasta montada, desmonte o volume e feche o mapeamento antes de reiniciar.

```sh
umount /run/seven-resgate
cryptsetup close seven-data
```
