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

## Antivírus na edição Aura Cloud

A cada dez minutos, o serviço consulta o registro de versões do fornecedor pelo resolvedor do sistema e compara as bases principal, diária e de bytecode. O registro DNS serve apenas para indicar disponibilidade. O instalador automático continua independente e verifica as assinaturas dos arquivos.

Abra **Seven Guard** no menu de aplicativos. **Verificação rápida** examina as pastas de risco. Use **Pasta pessoal** para revisar tudo em sua conta ou escolha um arquivo ou uma pasta. O painel acompanha o estado da proteção automaticamente. A tecla **F5** antecipa a próxima consulta. **Atualizar base** só aparece quando há uma versão nova disponível, com o serviço ocioso e o intervalo entre solicitações respeitado. Sem confirmação, o botão fica oculto. A página **Atividade** explica o resultado das tarefas. O painel **Firewall e rede** abre as regras do Seven Guard em Configurações.

O ClamAV 1.4.7 LTS funciona em processo separado, sem acesso à rede ou à pasta pessoal. Recebe um descritor do arquivo pelo socket privado. A base assinada inclui indicadores de malware, programas espiões, trojans e ransomware conhecidos. A detecção de programas potencialmente indesejados produz avisos para revisão. Um documento criptografado, uma análise interrompida ou um arquivo acima de 128 MiB fica com resultado inconclusivo. O motor também limita o tempo, a profundidade, o número de entradas e o volume descompactado.

A mídia inclui as bases oficiais main e daily. O cabeçalho das bases informa quantas assinaturas elas contêm. A quantidade que o mecanismo carrega pode variar conforme a versão, as categorias e as duplicatas. O serviço FreshClam busca as atualizações e o complemento bytecode com validação de assinatura. A primeira tentativa ocorre entre quatro e nove minutos após iniciar, seguida de tentativas a cada duas horas com um pequeno atraso variável. A base aparece como desatualizada após sete dias. O conteúdo da sessão Live se perde ao reiniciar. Instale o Seven para preservar a quarentena, as atualizações e as versões de documentos.

### O que acontece em tempo real

| Camada | Ação e limites |
|---|---|
| Downloads, Documentos, Área de Trabalho, Imagens e equivalentes em inglês | O inotify detecta o fechamento após gravação e a entrada de arquivos por movimentação, inclusive em subpastas. Também são observados os locais de inicialização automática, atalhos do usuário e dados do Seven Mail. Há uma janela de registro quando novas pastas são criadas. |
| Execução direta | O kernel usa fanotify com permissão de execução em Downloads, Documentos e Área de Trabalho. Nega o início de um executável nessas pastas quando não recebe um veredito limpo do verificador ativo. O escudo indica cobertura parcial quando o serviço de execução está indisponível. Um interpretador lendo um script como dado e um programa iniciado por outro caminho podem ficar fora desse controle. |
| Seven Browser, Wine e Android | Os aplicativos consultam o verificador antes de publicar o download, abrir EXE ou MSI e instalar APK. Um resultado positivo impede a operação. Análises inconclusivas podem exigir a decisão do usuário. Um APK aprovado não garante que o programa seja seguro em execução. |
| Seven Mail oficial | A imagem Aura usa o aplicativo de desktop publicado em [Seven-Mail](https://github.com/gabriell211/Seven-Mail/releases/tag/v1.1.4). A proteção observa gravações em ~/.local/share/seven-mail e nas pastas monitoradas, inclusive Downloads. Não inspeciona a conexão com o provedor e não garante a inspeção de anexos criptografados ou salvos em outro local. |
| Atalhos e programas | Há verificações de executáveis disfarçados e atalhos de execução remota. O monitor procura combinações suspeitas de transferência e interpretação entre os processos do usuário. É uma observação periódica que pode perder processos breves. Os argumentos completos não são gravados no histórico. |
| Seven Terminal | A colagem pelos atalhos e botão do meio no terminal VTE exibe uma prévia para comandos sensíveis e várias linhas. A confirmação começa em Cancelar. Caracteres ocultos de controle e textos com mais de 8.192 caracteres são bloqueados. A proteção vale para essas formas de colagem. |
| Alerta | O desktop recebe somente um identificador e a categoria do aviso. A Central guarda o histórico local com o resultado e o nome do arquivo. |

### Quarentena e documentos

Um arquivo detectado na pasta pessoal é movido para um diretório privativo do sistema. A remoção da localização de origem exige o proprietário esperado, correspondência de identidade e ausência de outros links físicos. A movimentação atômica requer que a pasta pessoal e o cofre usem o mesmo sistema de arquivos, como na instalação padrão. O Guard mantém até 95 itens na quarentena. Se o isolamento falhar, a detecção permanece bloqueante nas integrações e o histórico indica a falha. O arquivo original pode continuar no local de origem.

**Reverificar e restaurar** exige análise limpa e devolve uma cópia sem permissão de execução em **Recuperados**, com o sufixo .recuperado. Um arquivo ainda detectado continua isolado. **Excluir** pede confirmação e remove o item definitivamente. A recuperação de documentos também usa **Recuperados**. A Central evita sobrescrever arquivos já existentes.

A proteção contra ransomware combina assinaturas e recuperação. O serviço guarda, após análise limpa, até três versões de documentos e imagens de até 8 MiB em Documentos e na Área de Trabalho. São elegíveis arquivos de texto, Markdown, PDF, RTF, CSV, documentos do Office e OpenDocument, JPEG, PNG e WebP. Há limite de 500 versões e 256 MiB no total. Arquivos ocultos, vazios ou com múltiplos links ficam de fora. Doze documentos protegidos distintos alterados, removidos ou renomeados em dez segundos suspendem a rotação por 30 minutos após a última sequência. Alterações legítimas em lote também podem acionar o alerta.

Em caso de alerta inesperado, desconecte a rede e os dispositivos de backup, investigue a atividade e restaure apenas depois de conter o incidente. O monitor preserva versões anteriores e avisa o usuário. Não encerra processos pelo nome nem assegura que toda criptografia seja impedida. Mantenha backups independentes e offline. Danos ao disco, acesso de administrador e falta de espaço podem inutilizar cópias locais.

### Referências de defesa

* O [alerta da CISA sobre SafePay](https://www.cisa.gov/news-events/cybersecurity-advisories/aa26-293a) orientou a retenção de versões e a recomendação de cópias offline.
* A pesquisa da Microsoft sobre [falsos utilitários e roubo de dados](https://www.microsoft.com/en-us/security/blog/2026/05/06/clickfix-campaign-uses-fake-macos-utilities-lures-deliver-infostealers/) e [fraude com comandos colados](https://www.microsoft.com/en-us/security/blog/2026/08/28/terminalfix-campaign-deploys-reverse-tunnel-through-multistage-intrusion/) motivou os avisos de atalhos, nomes enganosos e colagens. Os relatos descrevem outras plataformas e inspiram medidas preventivas. Os testes usam arquivos inertes e o padrão EICAR.
* O [boletim de segurança da versão LTS](https://blog.clamav.net/2026/11/clamav-155-147-security-patch-release.html) e o [manual de atualização de assinaturas](https://docs.clamav.net/manual/Usage/SignatureManagement.html) orientam a manutenção. O FreshClam atualiza assinaturas. A manutenção do mecanismo exige também novas versões dos pacotes.
* As telas públicas de [Bitdefender](https://www.bitdefender.com/consumer/support/answer/137953/) e [Avast One](https://support.avast.com/avast/en/ww/home/current/solutions/run-avast-one-scan) serviram de referência para a navegação e o destaque da ação principal. A arte da Central é própria do Seven.

### Empacotamento e validação

A Cloud Preview usa a base de desktop Debian amd64 com GTK 3, PyGObject, VTE, SQLite, systemd e a conta seven com UID 1000. O perfil mínimo do Buildroot precisa desses componentes para executar a Central. Para preparar o sistema de arquivos offline, use o script seven/scripts/stage-clamav.py com a opção --sysroot apontada para a árvore de destino. As versões e somas SHA-256 são fixadas. O arquivo de fontes da edição contém os índices assinados e o material de verificação. Use os arquivos oficiais main.cvd e daily.cvd obtidos com FreshClam e verificados com sigtool. Instale as bases com modo 0644 em /var/lib/clamav e os avisos de licença em /usr/share/doc/seven-av. Nenhum identificador do FreshClam da máquina de compilação deve acompanhar a mídia. Execute seven/package/seven-system-tools/install-antivirus.sh com o diretório de destino, inclua o desktop e os aplicativos recompilados e use o kernel, o módulo APFS e os módulos de dispositivo da mesma compilação.

A interface local aceita **seven-scan --json status** e **seven-scan --check arquivo**. O retorno 0 significa ausência de detecção na análise, 1 indica detecção e 2 indica análise inconclusiva. O serviço privilegiado aceita somente a conta seven e o administrador. O painel não permite desativação silenciosa ou exclusões globais.

Use python3 seven/tests/test-guard-av.py para a validação isolada. O teste de instalação seven/tests/test-live-install.sh injeta guard-av-guest.py somente em uma VM descartável. Ele exige verificação de arquivos limpos e EICAR, ZIP, permissões de execução do kernel, quarentena, recuperação sem sobrescrita, retenção e proteção em lote. Os testes verificam o caminho de decisão e os componentes. Eles não medem a taxa de detecção frente a novas ameaças.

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
