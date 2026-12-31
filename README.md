# Seven OS Aura

**[Baixar a ISO 0.4.5 em ZIP · 1,58 GB][zip]** · [Guia de instalação][guia] · [Notas da versão][release] · [Resultados dos testes][testes] · [Comparativo com Ubuntu e Mint](benchmarks/aura-0.4.5/)

O Seven OS Aura é um sistema operacional para computadores x86-64 com área de trabalho em português do Brasil. A versão **0.4.5** é uma prévia de testes. Escolha **Seven OS Live** para experimentar o sistema antes de instalar.

![Área de trabalho do Seven OS Aura 0.4.5 em modo Live, com atalhos à esquerda e barra de tarefas na base da tela](seven/docs/aura-0.4.5.webp)

## Como começar

1. Baixe o [ZIP da ISO][zip] e confira o [SHA-256 do ZIP][hashzip]. Os arquivos automáticos de código-fonte do GitHub servem para desenvolvimento.
2. Extraia `seven-os-aura-0.4.5-x86_64.iso` em uma unidade que aceite arquivos maiores que 4 GB. Reserve **12 GB livres** para a extração e confira o [SHA-256 da ISO][hashiso].
3. Na máquina virtual, conecte a **ISO extraída** à unidade óptica. Inicie pela mídia e escolha **Seven OS Live** no [menu de inicialização][menu].

<details>
<summary>Conferir os arquivos no PowerShell</summary>

Na pasta do download, execute o primeiro comando antes da extração e o segundo depois. Compare a coluna <code>Hash</code> com os valores abaixo.

```powershell
Get-FileHash .\seven-os-aura-0.4.5-x86_64.iso.zip -Algorithm SHA256
Get-FileHash .\seven-os-aura-0.4.5-x86_64.iso -Algorithm SHA256
```

| Arquivo | SHA-256 |
| --- | --- |
| ZIP | `6d1caaf76298cab50223f2c41e32b2b48aa112c7a4628348cbfc80f8312633cc` |
| ISO | `137d9bb155368a551bf6bc61571530355b30cca0c9fca22abd6fc08889d3ed2a` |

</details>

### Instalação em disco

> [!WARNING]
> **Confirmar a instalação apaga todas as partições do disco escolhido.** Faça uma cópia dos dados antes de continuar. Para o primeiro teste, use um disco virtual vazio de pelo menos 32 GB.

| Etapa | Configuração |
| --- | --- |
| Experimentar o modo Live | BIOS ou UEFI. Inicie a mídia com o Secure Boot desligado. |
| Abrir o [instalador gráfico][instalador] | Use UEFI e escolha **Instalar Seven OS**. Confira o nome e a capacidade do disco. |
| Iniciar pelo disco instalado | Use UEFI com o certificado público do Seven cadastrado em `db`, modo de configuração desativado e Secure Boot ativo. |

Antes de instalar, confira no [guia][guia] se o firmware permite cadastrar o certificado. Se esse recurso estiver indisponível, use o modo Live. O arquivo `Seven-certificado.img` serve apenas para cadastrar o certificado.

## No dia a dia

- **Área de trabalho** — pressione **Super** para pesquisar, **Super + E** para abrir Arquivos e **Super + G** para ver os jogos instalados pela Steam.
- **Seven Store** — instale e atualize aplicativos. A loja cria atalhos na área de trabalho para os programas com interface gráfica.
- **Seven Browser e Seven Mail** — abra links da web no navegador e use o cliente de e-mail padrão para links `mailto:` e arquivos `.eml`.
- **Seven Guard** — verifique arquivos, consulte a quarentena e gerencie as conexões de rede. No navegador, **Ctrl + Shift + G** abre os controles de privacidade.
- **Programas Windows e Android** — abra arquivos EXE, MSI ou APK pelo gerenciador de arquivos. A compatibilidade depende das funções e dos serviços exigidos por cada aplicativo.

O Seven OS verifica a integridade da base do sistema, montada em modo somente leitura. Arquivos pessoais e aplicativos ficam em um volume protegido. As partições A e B permitem reverter uma atualização do sistema.

## O que foi testado na 0.4.5

| Área | Resultado no Cloud |
| --- | --- |
| Inicialização | O QEMU iniciou o desktop Live por BIOS e abriu o instalador UEFI até a escolha do disco. A instalação completa com Secure Boot e o uso em hardware físico ficaram fora desta rodada. |
| Dispositivos | Seis módulos USB seriais assinados foram carregados. Programas de 32 e 64 bits enviaram dados pela porta COM5 de um adaptador virtual. O teste com um serviço `.sys` de 64 bits não garante suporte a todos os drivers. |
| Seven Guard | Os testes locais cobriram 136 tentativas de comunicação em 11 cenários com IPv4, IPv6, TCP e UDP. |
| Aplicativos | O instalador do PrintWayy chegou à chave de cliente. A ativação e o monitoramento de impressoras ainda precisam de validação. |
| Jogos | A Epic abriu pela Seven Store. Easy Anti-Cheat e BattlEye dependem da integração de cada jogo. A proteção em partidas não foi testada. |

O Seven Guard isolou uma biblioteca usada pelo FiveM Legacy e pelo RedM. A abertura desses clientes continua sem confirmação. O [relatório de testes][testes] também descreve as falhas do Battle.net e do Ubisoft Connect.

## Comparativo com Ubuntu e Mint

Na rodada Live emulada no Cloud, o **Seven OS Aura mostrou o painel primeiro**. A primeira captura com os controles visíveis ocorreu aos 135 s no Seven, 595 s no Mint e 1.095 s no Ubuntu. A coleta usou duas CPUs virtuais e 4 GiB por vez, com uma inicialização medida por imagem. O assistente do Ubuntu apresentou erro após a exibição do painel. Esses tempos não estimam a inicialização em um PC físico.

[Resultados, capturas e dados brutos](benchmarks/aura-0.4.5/) · [Como repetir](benchmarks/aura-0.4.5/METODO.md) · [Configuração e origem do kernel](benchmarks/aura-0.4.5/kernel/)

## Código-fonte

O kernel fica na raiz do repositório. A pasta [`seven/`](seven/) reúne a configuração do sistema, a interface, os aplicativos e as ferramentas de compilação. As [instruções de compilação](seven/README.md#compilação) descrevem a árvore de desenvolvimento. Para instalar a ISO publicada, siga o [guia da 0.4.5][guia].

A tag da **prévia 0.4.5** aponta para a revisão base. Salve [`Seven-Aura-0.4.5.patch`][patch] na raiz do seu clone e execute os comandos abaixo em um terminal Bash. Eles criam uma pasta separada com as alterações da prévia.

```sh
git fetch origin tag aura-cloud-preview-0.4.5-fe04e2f
git worktree add --detach ../Seven-OS-0.4.5 aura-cloud-preview-0.4.5-fe04e2f
git -C ../Seven-OS-0.4.5 apply --check < Seven-Aura-0.4.5.patch
git -C ../Seven-OS-0.4.5 apply < Seven-Aura-0.4.5.patch
```

O kernel segue a licença GPL-2.0-only e as exceções previstas em [COPYING](COPYING). Consulte [LICENSES](LICENSES/) e os identificadores SPDX de cada componente.

[zip]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/seven-os-aura-0.4.5-x86_64.iso.zip
[guia]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/INSTALACAO.md
[release]: https://github.com/gabriell211/Seven-OS/releases/tag/aura-cloud-preview-0.4.5-fe04e2f
[testes]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/RESULTADOS.md
[hashzip]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/seven-os-aura-0.4.5-x86_64.iso.zip.sha256
[hashiso]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/seven-os-aura-0.4.5-x86_64.iso.sha256
[menu]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/Menu-UEFI.webp
[instalador]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/Instalador.webp
[patch]: https://github.com/gabriell211/Seven-OS/releases/download/aura-cloud-preview-0.4.5-fe04e2f/Seven-Aura-0.4.5.patch
