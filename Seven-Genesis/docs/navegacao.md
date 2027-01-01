# Navegação pela rede no Genesis

O [Seven Orbit](orbit.md) mantém a pilha de rede abaixo. As capturas da rodada 09 mostram o navegador anterior. As instruções de reprodução seguem válidas com a nova interface.

## Rodada rede-09

O Seven Browser usa o [driver RTL8139 e a pilha IPv4](rede-placa.md), um pedido HTTP por conexão, leitura incremental e TLS 1.2 ou 1.3 por rustls com ring. A CPU virtual precisa de RDRAND aceito pelo getrandom. Se a inicialização da fonte de aleatoriedade falhar, o cliente fica indisponível. A data de validação vem do relógio da VM em UTC. Não há opção de ignorar certificados.

Para uso em laboratório, substitua `-cpu qemu64 -nic none` pelos argumentos abaixo. A primeira configuração limita o tráfego ao segmento virtual. A segunda permite tráfego de saída e requer uma rede de confiança.

```sh
-cpu qemu64,+rdrand,vendor=GenuineIntel -nic user,model=rtl8139,restrict=on
-cpu qemu64,+rdrand,vendor=GenuineIntel -nic user,model=rtl8139
```

Abra com F9 e digite o endereço. Domínios sem esquema recebem HTTPS. Um site não pode iniciar a leitura de arquivos locais. Ao seguir um link ou redirecionamento, o navegador rejeita a passagem de HTTPS para HTTP. O limite é de três redirecionamentos. O indicador HTTPS só aparece para uma resposta validada. A barra mostra a origem desde o início do endereço quando o usuário não está editando. Uma nova visita, o fechamento da janela ou a troca de espaço interrompem uma solicitação pendente.

## Como reproduzir

Em uma pasta de saída nova, siga o preparo do [README](../README.md). Com a imagem normal, `make matrix` inclui os dois testes abaixo. Para repeti-los isoladamente, mantenha a variável GENESIS_OUT apontada para a pasta de compilação.

```sh
python3 -B tools/network_checks.py
python3 -B tools/network_negative.py
```

- `rede-local` usa uma rede restrita em cada firmware. Um servidor na interface local do host observa o caminho, o método e os cabeçalhos de um GET. O teste confere título, parágrafo e link pelos glifos da captura, além do retorno à mesa ao fechar.
- `rede-defesa` começa com um redirecionamento relativo. O documento seguinte tem um caractere UTF-8 dividido entre blocos. Um servidor TLS local oferece um certificado efêmero com o endereço correto, assinado por um emissor desconhecido. A negociação precisa ser recusada sem entregar dados HTTP. O teste exige que a mesma janela consiga voltar à página anterior.
- `rede-publica` é um ensaio adicional e separado da matriz. O comando `bash tools/web_lab.sh` usa a raiz pública PEM indicada por CODEX_PROXY_CERT e um proxy HTTP sem credenciais em HTTPS_PROXY. Gera uma imagem transitória sem instalador, com raiz adicional. A VM tem acesso apenas ao encaminhamento do proxy. O host resolve o endereço desse proxy. O Genesis envia CONNECT para example.com na porta 443, valida a identidade TLS e busca o documento. A verificação compara os glifos do título e do primeiro parágrafo. A imagem de laboratório, o certificado e os binários intermediários são descartados. Na imagem comum, só as raízes públicas de webpki-roots estão presentes. Nunca distribua uma compilação de laboratório como imagem comum.

Na rodada 09, as duas VMs do último teste receberam 577 bytes de HTML de `https://example.com/` e exibiram quatro linhas. O título real fica na barra da janela. O corpo começa com um parágrafo. Esses resultados não comprovam acesso direto sem proxy nem o funcionamento do DNS do próprio Genesis em uma rede real.

## Limites

Na rodada 10, o [Orbit](orbit.md) tem até seis abas e quatro janelas de sites instalados em cada espaço. O leitor compartilha um transporte por vez e comporta 128 bytes por endereço, oito entradas de histórico por documento ativo, respostas de até 64 KiB, 24 linhas e oito links. Incorpora tabelas de referência de caracteres do Gecko e a biblioteca encoding_rs. Faltam CSS, imagens remotas, formulários, JavaScript e isolamento do processo do navegador. O processamento de rede ainda roda no kernel. Não use com credenciais ou dados pessoais.

O motor solicitado para o Seven Orbit é o Gecko do Firefox. A migração envolve o processamento de documentos, layout, composição, fontes, JavaScript, isolamento e os serviços de sistema necessários. As medições frente ao Chrome precisam das mesmas páginas, da mesma classe de hardware, das mesmas tarefas concluídas e da mesma política de cache. Registrar falhas de compatibilidade separadamente evita que uma página incompleta pareça mais rápida.
