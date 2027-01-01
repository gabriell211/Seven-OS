# Impressoras e scanners

Abra **Configurações → Dispositivos → Impressoras e scanners**. Pelo teclado, pressione F6, 3 e P em sequência. A lista reúne uma porta paralela detectada no início da sessão e até quatro endereços IP adicionados manualmente. Cada linha mostra o tipo e a conexão. A etiqueta **Padrão** identifica o destino usado pelo Notas.

## Configurar um equipamento

1. Selecione **+ Adicionar** ou pressione A. Digite um IPv4 privado e pressione Enter. Endereços duplicados, públicos ou terminados em 0 ou 255 são recusados.
2. Clique na linha do equipamento ou pressione sua posição na lista, de 1 a 5. Um IP novo começa como multifuncional. O cadastro não consulta um aparelho nem comprova que ele esteja online.
3. Na primeira linha da ficha, use **Alterar tipo** ou M para alternar entre multifuncional, impressora IP e scanner IP. A porta LPT1 usa apenas impressão.
4. **Definir como padrão** (P) escolhe para onde o Notas envia os próximos documentos. **Papel** (T) alterna entre A4 e Carta apenas no equipamento aberto. **Última tarefa** indica o resultado da operação mais recente daquele dispositivo.
5. **Abrir scanner** (S) está disponível em scanners e multifuncionais. Selecione **Digitalizar** (D) para solicitar a prévia ou **Limpar** (X) para descartá-la.
6. **Remover da lista** (R) pede confirmação com Enter. Esc cancela. Ao excluir a impressora padrão ou convertê-la em scanner, a primeira impressora restante assume o padrão. A porta local não pode ser removida pelo painel.

Os endereços, preferências e a prévia ficam na memória da sessão. Sair da conta apaga essa configuração. O protótipo não oferece descoberta automática de rede, leitura de suprimentos ou uma fila de múltiplos trabalhos.

## Imprimir uma nota

Abra Notas com F4, escreva o texto e clique em **Imprimir** ou pressione Ctrl+P. Confira o destino padrão antes de confirmar. Enter ou **Confirmar** envia o documento. Esc cancela antes do envio. A operação não altera a nota original.

Use uma rede local confiável e documentos de teste. A conexão com impressoras e scanners de rede é sem criptografia. Não envie documentos confidenciais. O cliente compartilha uma conexão por vez com o navegador. Interromper a conexão não cancela um trabalho já aceito pela impressora.

| Caminho | Perfil implementado | Limites |
| --- | --- | --- |
| LPT1 | Programa a porta paralela 0x378 e transmite PCL com conjunto de caracteres Latin-1 | O estado da porta não confirma a presença de papel impresso |
| IPP | Print-Job com PostScript, porta 631 e caminho `/ipp/print` | A impressora precisa aceitar PostScript e IPP sem autenticação. O aceite não comprova a impressão física |
| eSCL | Criação do trabalho na porta 80 em `/eSCL/ScanJobs`, seguida de NextDocument no mesmo endereço | Prévia de mesa em 75 ppp, PNG de 8 bits em cinza, sem entrelaçamento. A prévia não é salva em Arquivos |

A resposta HTTP precisa indicar o tamanho com Content-Length. O limite é de 384 KiB por resposta, incluindo os cabeçalhos. A prévia decodificada aceita até 800 × 1100 pixels. Faltam suporte a USB de impressão e digitalização, TLS, autenticação, scanner colorido, alimentador e exportação.

## Verificar em uma VM

Em uma máquina com os requisitos do Genesis, Pillow e Ghostscript, rode na raiz do projeto.

```sh
export GENESIS_OUT="$PWD/out/impressoras"
make unit
make laboratorio
GENESIS_OUT="$GENESIS_OUT/laboratorio" python3 -B tools/office_checks.py
```

O teste usa BIOS e UEFI, uma porta paralela redirecionada para um arquivo temporário, uma placa Intel 82574L emulada e serviços IPP e eSCL de teste no próprio host. A rede de usuário do QEMU permite apenas os encaminhamentos do teste. O segundo IP serve para conferir o isolamento das preferências. Não há conexão com impressoras de terceiros.

O teste inclui cancelamento, adição por endereço, seleção pelo mouse, mudança de tipo, papel por equipamento e remoção confirmada. Confere os glifos de A4 e Carta nas capturas, os bytes do texto “ação” na porta paralela, o documento PostScript renderizado pelo Ghostscript e os níveis de cinza da prévia recebida. Os resultados ficam em `laboratorio/multifuncional`.

A organização da lista e das fichas segue os guias da Apple de [Impressoras e Scanners](https://support.apple.com/pt-br/guide/mac-help/prtct004/mac) e [digitalização](https://support.apple.com/pt-br/guide/mac-help/mh28032/mac). Os perfis disponíveis no Genesis são os descritos acima.
