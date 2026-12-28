# Seven Mail

O Seven Mail 0.2.0 lê a caixa de entrada por IMAP, envia mensagens por
SMTP e abre arquivos de e-mail locais. A interface usa GTK 3 e as
operações de rede rodam em segundo plano.

## Conectar uma conta

1. Abra **Seven Mail** no menu Iniciar ou em **Configurações → Aplicativos**.
2. Selecione **Conectar conta**. Informe o endereço de e-mail. Preencha
   **Usuário** apenas se o provedor exigir um identificador diferente.
3. Consulte a documentação do provedor para obter o nome dos servidores
   e a senha de aplicativo. Confira os dois nomes antes de informar a senha.
   O Seven Mail usa as mesmas credenciais para receber e enviar.
4. Para o IMAP, use TLS direto, normalmente na porta 993. Para o SMTP,
   escolha **TLS direto**, normalmente na porta 465, ou **STARTTLS
   obrigatório**, normalmente na porta 587. As portas podem ser ajustadas.
5. Selecione **Conectar**. A conexão inicial verifica o acesso IMAP. A
   autenticação SMTP acontece no primeiro envio confirmado.

O aplicativo exige TLS 1.2 ou superior e verifica o certificado e o nome
do servidor. Se a conexão falhar, confira os endereços, as portas, a data
do sistema e a política de rede. O perfil **Web** do Seven Guard bloqueia
as portas de e-mail mais comuns. O perfil **Offline** interrompe todo o
tráfego IP externo. Para usar e-mail numa rede de confiança, confira o
perfil dessa conexão em **Configurações → Seven Guard**.

Cada janela conecta uma conta por vez. A senha permanece na memória durante
a sessão e não é gravada pelo aplicativo. Use **Desconectar** para encerrar
a sessão. O Seven Mail aceita usuário e senha de aplicativo em caracteres
ASCII imprimíveis. Provedores que exigem OAuth, acesso por navegador ou
credenciais separadas para o SMTP precisam de outro cliente.

## Ler e responder

A barra lateral mostra os cabeçalhos das 40 mensagens mais recentes da
caixa de entrada. **Pesquisar mensagens** filtra essa lista por assunto
ou remetente. Selecione uma mensagem para baixar o conteúdo e use
**Atualizar** para consultar a caixa novamente.

O acesso IMAP é somente leitura. A consulta preserva o estado de leitura
no servidor. Não há sincronização de pastas, exclusão no servidor,
atualização automática ou cópia local permanente da caixa de entrada.

O leitor apresenta texto simples. Se só houver HTML, extrai o texto sem
executar scripts, carregar imagens remotas ou ativar links. O limite por
mensagem é 12 MiB. A prévia exibe até 300 mil caracteres e lista até
16 anexos. **Salvar anexo** permite escolher o destino. A cópia recebe
por padrão o sufixo adicional `.anexo`, sem permissão de execução. O leitor
não substitui um arquivo existente nem verifica se um anexo contém
malware. Confira a origem antes de usar qualquer arquivo recebido.

Use **Responder** e confira o destinatário. O campo de resposta indicado
pelo remetente pode apontar para outro endereço.

## Escrever, salvar e enviar

- Selecione **Escrever**, informe um único endereço de destino e redija
  o texto. O aplicativo aceita mensagens de até 300 mil caracteres.
- Selecione **Anexar** para incluir até dez arquivos, com limite total
  de 8 MiB antes da codificação. **Remover último** desfaz a seleção mais
  recente.
- **Salvar rascunho** conserva o destinatário, o assunto e o texto. Há um
  rascunho por usuário do sistema, compartilhado entre janelas e contas.
  Os anexos precisam ser selecionados novamente. O arquivo
  `~/.local/share/seven-mail/draft.json` é salvo em texto simples com
  permissão `0600`, em uma pasta privada `0700`. Abra **Rascunho local**
  e escolha **Excluir rascunho** para removê-lo.
- Selecione **Enviar**, confira remetente, destinatário, assunto, servidor
  e anexos. Apenas **Enviar agora** autoriza o envio. É possível cancelar
  antes da transmissão.
- A confirmação indica que o servidor SMTP aceitou a mensagem. A entrega
  final depende do provedor. O cliente não cria automaticamente uma cópia
  em Enviados. Se houver falha depois da transmissão, confira o resultado
  antes de reenviar para evitar duplicação.

Não há cópia aberta ou oculta, múltiplos destinatários, assinatura digital
ou criptografia de ponta a ponta. O TLS protege a conexão com o provedor.

## Arquivos, links e atalhos

O aplicativo funciona sem conta para ler arquivos `.eml` e preparar
mensagens. Dê um duplo clique em uma mensagem no aplicativo **Arquivos**
ou selecione **Abrir arquivo .eml**. Pela linha de comando, use um caminho
absoluto ou uma URI local. Links `mailto:` abrem o editor para revisão e
aceitam apenas destinatário, assunto e corpo. Campos adicionais, anexos
por link e cabeçalhos com quebras de linha são rejeitados.

```sh
seven-mail
seven-mail /home/seven/Downloads/mensagem.eml
seven-mail 'file:///home/seven/Downloads/mensagem.eml'
seven-mail 'mailto:contato@example.org?subject=Reuni%C3%A3o&body=Ol%C3%A1'
```

| Atalho | Ação |
| --- | --- |
| Ctrl + N | Escrever |
| Ctrl + O | Abrir mensagem local |
| Ctrl + R | Responder à mensagem aberta |
| Ctrl + S | Salvar rascunho no editor |
| F5 | Atualizar a caixa de entrada |

## Testes locais

Na raiz do repositório, execute `python3 seven/tests/test-seven-mail.py`
com Python 3 e o comando `openssl` disponíveis. A suíte gera um certificado
descartável e inicia servidores de teste em `127.0.0.1`. Verifica leitura
IMAP, envio SMTP sobre TLS direto e STARTTLS, recusa de certificado com
nome incorreto, falha segura sem STARTTLS, anexos, rascunhos e links.
Os testes usam dados fictícios, sem contas reais ou envio externo.
