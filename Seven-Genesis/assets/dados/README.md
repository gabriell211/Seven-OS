# Modelo de Seven Dados

O arquivo compactado contém um pool de 128 MiB sem dados de usuários. O gerador roda OpenZFS em uma VM descartável sem rede. O Genesis usa o próprio leitor e não carrega os módulos da VM produtora.

Para reproduzir, siga os pré-requisitos do [produtor ZFS](../../tests/zfs/README.md). Execute os comandos na raiz do Genesis como usuário comum, em uma pasta de trabalho nova. Não execute os fragmentos de inicialização da VM no host.

```sh
python3 -B tests/zfs/producer/create.py /tmp/genesis-produtor
bash tests/zfs/producer/make_homes /tmp/genesis-produtor
```

A pasta de saída é `/tmp/genesis-produtor/dados`. A criação de um pool novo produz identificadores e horários diferentes. Sempre mantenha juntos o modelo compactado, o SHA-256 da imagem descompactada e o ponteiro de raiz que o núcleo confere. Trocar o modelo requer recompilação e avaliação de migração para qualquer disco preexistente.

Para verificar o modelo distribuído sem montar volumes, use `zstd -dc assets/dados/pessoas.raw.zst | sha256sum` e compare com `raw.sha256`. A montagem da ISO verifica essa soma. O teste Rust `arquivos_identificados_pelo_openzfs` confere os endereços resolvidos e o conteúdo inicial dos dois arquivos.
