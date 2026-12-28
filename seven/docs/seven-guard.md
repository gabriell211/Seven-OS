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
| Automático | Alternar entre redes | Usa Web em cada interface sem perfil. Ativa Padrão ou Offline somente nas interfaces da conexão selecionada. |
| Web | Restringir portas de saída | Permite TCP 53, 80, 443 e UDP 53, 123, 443, além da configuração de rede e tráfego de controle essencial. Suspende as permissões personalizadas de entrada e bloqueia encaminhamentos. Pode impedir o funcionamento da Steam e do Android. |
| Offline | Interromper todo o tráfego IP externo | Descarta inclusive pacotes de conexões já abertas e encaminhamentos. Mantém a comunicação IP na interface local de loopback. |

O modo Web filtra portas. Um aplicativo pode usar essas portas para outros
protocolos. O modo Offline mantém as interfaces ligadas e não desativa
Bluetooth, tráfego de camada 2 ou canais locais entre processos.

### Conexões salvas

O primeiro uso continua no **Padrão**. Em **Conexões**, ative **Automático**
e escolha um perfil para cada conexão ativa. Marque **Padrão** apenas em
redes confiáveis. Em duas redes simultâneas, cada interface recebe suas
próprias regras. Uma permissão de entrada sem interface só vale nas
interfaces em Padrão. A ponte Android só encaminha pela rede em Padrão.
Escolher Web remove a atribuição anterior. Também é possível remover o perfil
de uma rede desconectada. Um modo manual suspende todas as atribuições.

O Guard consulta no D-Bus o UUID do perfil ativo do NetworkManager e
confere a interface IP correspondente. Uma mudança de rede revoga as
permissões anteriores nos ganchos de pré-ativação e pré-desativação do
NetworkManager. O serviço `seven-guard-watch` confere as conexões a cada
ciclo, com pausa de um segundo. As regras podem levar alguns segundos para
mudar. Sem acesso ao NetworkManager, o Guard revoga a confiança e preserva
os bloqueios Offline já aplicados. Interfaces desconhecidas, sem
gerenciamento ou sem identificação segura usam Web. Perfis virtuais VPN do
NetworkManager não recebem exceções por esse mecanismo.

Um UUID identifica a configuração local. Se o mesmo perfil for reutilizado
em outro local, as permissões o acompanham. Evite confiar em redes abertas
e perfis genéricos de cabo. A associação não autentica a infraestrutura.
O modo Offline por conexão só atua após a identificação da rede e pode
impedir a renovação de DHCP. Para bloquear desde a inicialização, escolha
o modo Offline global.

## Regras avançadas

Na aba **Regras**, use **Bloquear endereço ou rede** para impedir tráfego de um IP ou bloco
CIDR nos dois sentidos e no encaminhamento. O limite é de 64 entradas. Em
**Regra por porta**, escolha a direção, TCP ou UDP e a porta de destino.
Uma regra de saída usa a porta remota. Uma regra de entrada usa a porta
local. Se a interface estiver em branco, a regra vale em todas as placas.
Para abrir uma porta, especifique a origem, confira a rede atual e habilite
**Permitir esta entrada**. Estas 64 regras adicionais valem para as conexões
do próprio Seven. Remova as exceções que deixarem de ser necessárias.

**Duração** oferece 15 minutos, uma hora, 24 horas ou uma regra permanente.
Ao autorizar uma entrada, o painel sugere 15 minutos. O prazo conta
inclusive durante a suspensão. O serviço usa o primeiro limite atingido entre
o relógio civil e o tempo desde a inicialização. A regra também vence
ao reiniciar. Uma troca de perfil não pausa o prazo. O monitor remove
regras vencidas no ciclo seguinte e a parada do serviço revoga permissões
temporárias de entrada. O prazo depende da execução do monitor e do sucesso
da atualização das duas tabelas. Não há expiração autônoma no kernel.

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

Um administrador pode bloquear a saída IP de uma conta exclusiva de
aplicativo ou serviço, identificada pelo UID numérico do proprietário do
socket. O painel mostra as contas bloqueadas. A regra alcança todos os
processos da mesma conta, mesmo se o UID for reutilizado. Não use o UID
1000 para isolar um único aplicativo da sessão Seven. A regra preserva
loopback e não abrange encaminhamento, serviços intermediários ou sockets
de outras contas. São aceitos até 64 UIDs, exceto root.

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
seven-guard temporary '900 allow in tcp 8080 192.0.2.0/24 eth0'
seven-guard temporary '3600 203.0.113.0/24'
seven-guard deny-user 2001
seven-guard unblock-user 2001
nmcli -f NAME,UUID,DEVICE connection show --active
seven-guard profile '246880ac-9f67-4c9f-8ab2-8429dc44e129 standard'
seven-guard mode auto
seven-guard profile '246880ac-9f67-4c9f-8ab2-8429dc44e129 web'
seven-guard mode web
seven-guard mode standard
seven-guard apply
journalctl -b -u seven-guard -u seven-guard-control -u seven-guard-watch
```

Substitua o UUID e o UID dos exemplos pelos valores do computador.
São aceitos até 64 perfis de conexão e prazos de 1 a 604800 segundos.
Repita a mesma regra temporária para renovar o prazo. Remova-a antes
de convertê-la em permanente.

Para manter uma cópia local, use `umask 077` e
`seven-guard export > politica.json`. Verifique o conteúdo com
`seven-guard check < politica.json`. Essa verificação valida o formato e os
valores sem instalar a política. Confira os UIDs e UUIDs no destino.
O comando `seven-guard import < politica.json` substitui as regras,
inclusive as temporárias, e conserva o bloqueio administrativo local.
Somente regras permanentes e perfis entram na exportação.

A aba **Atividade** mostra as últimas 64 operações registradas em
`/var/lib/seven-guard/events.json`, com data, UID, ação e parâmetro.
Inclui expirações, alterações das regras de interface, falhas de aplicação
e importações. O registro é local e pode ser alterado pelo administrador.
Os serviços também registram os eventos no diário do sistema. O Guard não
guarda histórico de sites nem o conteúdo dos pacotes. Ele testa as duas
famílias antes de aplicar cada tabela e tenta restaurar a política anterior
se a atualização falhar. As duas trocas são separadas. As configurações da
sessão Live são temporárias.

## Comparação com firewalls de sistema

| Referência | Recursos equivalentes nesta versão | Diferenças relevantes |
| --- | --- | --- |
| [Windows Firewall](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules) | Bloqueio de entrada por padrão, filtragem nos dois sentidos, perfis e precedência de bloqueios | O Guard filtra saídas por UID. Faltam regras por executável, política de domínio e gestão centralizada |
| [Firewall do macOS](https://support.apple.com/guide/mac-help/change-firewall-settings-on-mac-mh11783/mac) | Descarta tentativas de conexão não solicitadas e solicitações externas de eco por padrão | O Seven isola a rede de uma nova execução. O macOS pode autorizar automaticamente aplicativos assinados e definir exceções por aplicativo |
| [firewalld](https://firewalld.org/documentation/man-pages/firewalld.richlanguage.html) | Regras por origem, destino, protocolo, porta e [interface](https://firewalld.org/documentation/zone/connections-interfaces-and-sources.html), atribuições automáticas e prazos | O Guard utiliza perfis predefinidos, sem linguagem de regras avançadas, zonas arbitrárias ou registro de pacotes individuais |

Esses testes avaliam filtragem e integração. Não constituem certificação de
segurança, detecção de malware, prevenção de intrusões ou análise de todos
os protocolos de aplicação.

## Como validar

`python3 seven/tests/test-seven-guard.py` verifica a política sem alterar o host.
Em Debian 13 amd64, siga os pré-requisitos em
[../tests/test-guard-qemu.sh](../tests/test-guard-qemu.sh) e passe o arquivo
`seven-kernel` como argumento. O script monta uma VM descartável e testa
trocas TCP e UDP usando dois espaços de nomes. Verifica bloqueio por UID,
expiração real, parada do monitor e mudança simulada de UUID na mesma
interface. O teste de boot da imagem
também exige confirmação pelo D-Bus e uma sessão sem placa de rede externa.
