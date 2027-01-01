# Usuários e pastas pessoais

## Entrar e administrar

O primeiro cadastro em uma instalação GPT cria a conta proprietária. O PIN obrigatório de quatro dígitos controla o acesso à sessão. Bloquear com Super + L preserva as janelas e exige o PIN da mesma pessoa. Para mudar de usuário, encerre a sessão com Ctrl + Alt + Delete, confirme, escolha o nome com Tab ou clique no campo de nome e informe o PIN correspondente.

Em **Configurações → Perfil local → Gerenciar usuários** (F6, U, G), selecione uma linha ou pressione S para alternar. A lista destaca a seleção e identifica a sessão atual. Alterações administrativas pedem o PIN de quem está usando a sessão.

| Operação | Como usar |
| --- | --- |
| Adicionar | Clique em **+ Usuário** ou pressione N. Informe o nome, o novo PIN duas vezes e seu PIN atual. Confirme cada passo com Enter. |
| Alterar PIN | Selecione a conta e use P. A conta padrão só pode mudar o próprio PIN. |
| Administrar | Em **Acesso** (A), pressione A para alternar entre administrador e padrão. A primeira conta e a sessão atual são protegidas contra remoção e mudança de função. |
| Convidado | Em **Acesso**, use V numa conta sem arquivos ou notas. O PIN continua obrigatório. A árvore de arquivos é descartada na saída. |
| Suspender | Use D em **Acesso**. Uma conta desativada sai da seleção de entrada e pode ser reativada. |
| Arquivar | Em **Acesso**, use X e depois V. As pastas ficam no catálogo e a conta não pode entrar. **Restaurar** exige cadastrar um novo PIN e devolve acesso padrão. |
| Excluir | Em **Acesso**, use X e confirme a opção de apagar os arquivos. Para uma conta já arquivada, X leva diretamente à confirmação. Esc cancela. A exclusão é lógica e a geração anterior pode conter dados. |

A interface usa lista de perfis, barra lateral contínua e ações agrupadas. As referências foram [macOS 27 Golden Gate](https://support.apple.com/en-us/127257), [pastas do Finder](https://support.apple.com/pt-br/guide/mac-help/mchlp1143/mac), [criação de usuários](https://support.apple.com/pt-br/guide/mac-help/mchl3e281fc9/mac) e [opções ao remover uma conta](https://support.apple.com/pt-br/guide/mac-help/mchlp1557/mac). O Genesis mantém seus próprios controles, o PIN para convidados e o arquivamento interno.

## Onde ficam os dados

Na GPT de teste de 500 MiB, Seven Dados começa em 371 MiB e ocupa 128 MiB. O [modelo](../assets/dados/README.md) é um pool ZFS exportado. O Genesis valida as quatro etiquetas, a raiz conhecida, a pasta Contas e os dois objetos de 32 KiB. A base Seven A continua protegida contra gravações pelo driver.

As pastas que aparecem no painel Arquivos são entradas do catálogo dentro de `Contas/A.s7` e `Contas/B.s7`. Cada arquivo guarda uma geração. O kernel grava o corpo no arquivo inativo, solicita FLUSH, relê o corpo, publica o cabeçalho, solicita outro FLUSH e confere os 32 KiB. A soma SHA-256 cobre o registro exceto o próprio resumo. Os dois blocos de conteúdo foram criados sem a soma interna do ZFS. Os metadados continuam com as verificações do pool. O caminho de gravação não implementa transações de metadados ZFS, cópia na escrita ou snapshots. Não importe nem monte esse modelo simultaneamente com o Genesis.

Nome, preferências e verificador de PIN do proprietário continuam no diário da instalação. O segundo pool armazena as demais contas, os dados de aplicativos compatíveis e as árvores pessoais. Se houver apenas uma geração válida e a outra estiver corrompida, a recuperação do catálogo restringe a entrada ao proprietário e impede novas gravações no catálogo. Sem geração confiável, o acesso é bloqueado. Volumes antigos com Seven Dados vazio mantêm o funcionamento legado.

## Limites

- Seis contas no total, incluindo o proprietário e as arquivadas. Cada árvore comporta quinze itens, contando as seis pastas iniciais. Nomes de arquivo ocupam até 16 bytes e arquivos de texto até 120 bytes.
- A separação é feita pelo sistema na sessão. O disco e os nomes não são criptografados. O PIN curto não impede leitura ou adulteração por alguém com acesso ao dispositivo. As duas gerações ficam no mesmo disco e não substituem uma cópia de segurança.
- Ainda não há grupos com permissões compartilhadas, sessões simultâneas, contas de rede, exportação da pasta como imagem de disco ou diretórios ZFS individuais para as pastas do painel.

## Reproduzir no Cloud

Use as [dependências do projeto](metodo.md), zstd e uma pasta de saída nova. O teste de instalação usa a ISO e um destino marcado. O de usuários parte de uma cópia anônima do mesmo modelo GPT instalado e reinicia sem rede. Os PINs são fictícios.

```sh
export GENESIS_OUT="$PWD/out/contas"
make unit iso
python3 -B tools/test_seven_disk.py
python3 -B tools/test_pack_gpt.py
python3 -B tools/check_capsule.py
python3 -B tools/first_run_checks.py
python3 -B tools/locked_checks.py
python3 -B tools/session_checks.py
python3 -B tools/account_checks.py
python3 -B tools/folder_views.py
GENESIS_ZDB_TEST=1 python3 -B tools/people_checks.py
```

Com o zdb do OpenZFS 2.4.5 disponível, o teste independente abaixo confere os mapas de espaço, extrai os dois arquivos e verifica as gerações 5 e 6, capturadas após a suspensão e o arquivamento da segunda conta. O script verifica que as duas árvores contêm `projetos` e apenas uma contém `pessoal`. Sem a variável GENESIS_ZDB_TEST, a bateria não guarda cópias do pool.

```sh
for fw in bios uefi
do
    python3 -B tests/zfs/producer/check_homes.py "$GENESIS_OUT/usuarios/$fw/oracle"
done
```

## Resultado da validação no Cloud

A execução com QEMU em BIOS e UEFI, sem rede, cobriu sete inicializações por firmware no teste de usuários. A segunda conta recusou o PIN do proprietário. As duas criaram uma pasta com o mesmo nome. Uma tentativa de recriar a pasta na própria conta foi recusada após reiniciar. A restauração da conta arquivada preservou sua pasta e recusou o PIN antigo. A exclusão permitiu cadastrar o mesmo nome novamente. O convidado criou uma pasta sem modificar um byte do pool.

O teste externo leu os dois arquivos pelo OpenZFS nos dois firmwares, verificou os mapas de espaço e confirmou os resumos das gerações 5 e 6. A instalação a partir da ISO passou nos dois firmwares. O teste de mídia recusou oito variantes ausentes, truncadas, corrompidas ou duplicadas sem alterar o disco de destino. A cápsula mediu 952.832 bytes, abaixo da meta de 940 KiB.

| Artefato ensaiado | SHA-256 |
| --- | --- |
| ISO | `2dc89ecf85c4cb4f0463d5b1da26b4661516268965aaa93ae43d405cdde04276` |
| GPT de referência | `57c00737f6cda77dc5ce341e59f9f36e9a9c430e616705099c6496a4e61c3079` |
| Núcleo | `f98e10550fc5cb4119ce396e3a82435e5a858b3b44a4186f17d4182d9fcdec2d` |

Os hashes identificam a montagem testada. Uma nova compilação pode gerar identificadores diferentes.
