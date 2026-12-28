# Seven Guard

O Seven Guard combina o filtro IPv4 e IPv6 do kernel com um painel de
privacidade no Seven Browser. A política de rede entra em vigor antes do
NetworkManager. Se o serviço falhar na inicialização, o gerenciador de rede
do Seven não inicia. O navegador aplica regras adicionais aos pedidos HTTP
e HTTPS que passam pelos filtros do WebKit.

Abra **Configurações → Seven Guard** ou procure por **firewall** no menu.
O painel confere a posição dos saltos e o conteúdo das cadeias instaladas
nas duas famílias de endereços. Se outra ferramenta alterar essas cadeias,
o indicador muda para **Proteção incompleta**. Selecione **Restaurar**.
Os contadores de pacotes recomeçam após cada aplicação das regras.

## Escolha do perfil

| Perfil | Quando usar | Política |
| --- | --- | --- |
| Padrão | Uso diário e Steam | Bloqueia entradas novas por padrão. Aceita respostas, tráfego essencial de rede e exceções explícitas. Permite saídas. Encaminha novas conexões apenas a partir da sub-rede IPv4 da ponte Android. |
| Web | Restringir portas de saída | Permite TCP 53, 80, 443 e UDP 53, 123, 443, além da configuração de rede e tráfego de controle essencial. Suspende as permissões personalizadas de entrada e bloqueia encaminhamentos. Pode impedir o funcionamento da Steam e do Android. |
| Offline | Interromper todo o tráfego IP externo | Descarta inclusive pacotes de conexões já abertas e encaminhamentos. Mantém a comunicação IP na interface local de loopback. |

O modo Web filtra portas. Um aplicativo pode usar essas portas para outros
protocolos. O modo Offline mantém as interfaces ligadas e não desativa
Bluetooth, tráfego de camada 2 ou canais locais entre processos.

## Regras avançadas

Use **Bloquear endereço ou rede** para impedir tráfego de um IP ou bloco
CIDR nos dois sentidos e no encaminhamento. O limite é de 64 entradas. Em
**Regra por porta**, escolha a direção, TCP ou UDP e a porta de destino.
Uma regra de saída usa a porta remota. Uma regra de entrada usa a porta
local. Se a interface estiver em branco, a regra vale em todas as placas.
Para abrir uma porta, especifique a origem, confira a rede atual e habilite
**Permitir esta entrada**. Estas 64 regras adicionais valem para as conexões
do próprio Seven. Remova as exceções que deixarem de ser necessárias.

O bloqueio por IP tem prioridade sobre as regras de porta. Uma proibição
de porta prevalece sobre uma permissão conflitante, mesmo em conexões já
abertas. Remover uma permissão de entrada impede novas conexões. Use o bloqueio
explícito para interromper uma conexão existente. Uma permissão do Guard
devolve a decisão às demais regras do sistema. O Guard administra apenas
as cadeias `SG_IN`, `SG_OUT`, `SG_FWD` e seus saltos na tabela filter.

Em **Abrir sem rede**, inicie um terminal ou uma janela privada em um novo
espaço de nomes de rede e em uma nova sessão D-Bus. Também é possível usar
`seven-guard-run programa [argumentos]` como usuário comum. Os processos
filhos herdam o isolamento de rede. Essa opção não restringe o acesso a
arquivos, ao barramento do sistema ou a programas externos que atuem como
intermediários. Ela não oferece isolamento completo para programas hostis.

No Seven Browser, use o escudo ou **Ctrl + Shift + G**. Consulte a
[lista de rastreadores, o modo Somente HTTPS e as regras de domínio](../package/seven-browser/README.md#seven-guard-no-navegador).
O navegador não instala autoridades certificadoras nem decripta o tráfego
de outros programas.

## Administração

A política em `/var/lib/seven-guard` é gravada como root. A conta local
`seven` pode alterá-la pelo D-Bus, inclusive por processos executados nessa
conta. Para impedir alterações por esses processos, configure a política
como administrador e execute `seven-guard lock`. A interface passa a ser
somente leitura até um administrador usar `seven-guard unlock`. O bloqueio
administrativo controla o firewall do sistema. As preferências do navegador
pertencem ao usuário.

Exemplos para o administrador, a executar individualmente.

```sh
seven-guard status
seven-guard block 203.0.113.0/24
seven-guard unblock 203.0.113.0/24
seven-guard rule 'deny out udp 123 *'
seven-guard remove 'deny out udp 123 *'
seven-guard rule 'allow in tcp 8080 192.0.2.0/24 eth0'
seven-guard remove 'allow in tcp 8080 192.0.2.0/24 eth0'
seven-guard mode web
seven-guard mode standard
seven-guard apply
journalctl -b -u seven-guard -u seven-guard-control
```

O serviço registra mudanças de política com UID, operação e valor. Não
guarda histórico de sites nem o conteúdo dos pacotes. Ele testa as duas
famílias antes de aplicar cada tabela e tenta restaurar a política anterior
se a atualização falhar. As duas trocas são separadas. As configurações da
sessão Live são temporárias.

## Comparação com firewalls de sistema

| Referência | Recursos equivalentes nesta versão | Diferenças relevantes |
| --- | --- | --- |
| [Windows Firewall](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules) | Bloqueio de entrada por padrão, filtragem nos dois sentidos, precedência de bloqueios e exceções de porta | Sem regras persistentes por identidade de aplicativo, política de domínio ou gestão centralizada do Windows |
| [Firewall do macOS](https://support.apple.com/guide/mac-help/change-firewall-settings-on-mac-mh11783/mac) | Descarta tentativas de conexão não solicitadas e solicitações externas de eco por padrão | O Seven isola a rede de uma nova execução. O macOS pode autorizar automaticamente aplicativos assinados e definir exceções por aplicativo |
| [firewalld](https://firewalld.org/documentation/man-pages/firewalld.richlanguage.html) | Regras por origem, destino, protocolo, porta e [interface](https://firewalld.org/documentation/zone/connections-interfaces-and-sources.html) | O perfil é manual e global. Não há troca automática de zonas por conexão, registro de pacotes individuais ou regras temporárias com expiração |

Esses testes avaliam filtragem e integração. Não constituem certificação de
segurança, detecção de malware, prevenção de intrusões ou análise de todos
os protocolos de aplicação.

## Como validar

`python3 seven/tests/test-seven-guard.py` verifica a política sem alterar o host.
Em Debian 13 amd64, siga os pré-requisitos em
[../tests/test-guard-qemu.sh](../tests/test-guard-qemu.sh) e passe o arquivo
`seven-kernel` como argumento. O script monta uma VM descartável e testa
trocas TCP e UDP usando dois espaços de nomes. O teste de boot da imagem
também exige confirmação pelo D-Bus e uma sessão sem placa de rede externa.
