# OpenLume

O projeto está em fase inicial.

Hoje o aplicativo tem a primeira entrega da interface: grade de clipes (3 camadas por 8 colunas), monitores, opacidade, play/pause/loop, navegador de arquivos, apagão e saída em tela cheia numa segunda tela. As três camadas tocam juntas, somadas de baixo para cima, com modo de mescla e solo por camada. Há mapeamento de saída em **Output > Advanced** (screens, slices, máscaras, warp por perspectiva, grade Linear ou Bezier e presets; veja [docs/advanced-output.md](docs/advanced-output.md)). Ainda não há áudio, transições nem efeitos; o que não funciona aparece em cinza. Os requisitos e o plano de funcionalidades estão em [docs/](docs/).

Feito em Rust com [GPUI](https://github.com/zed-industries/gpui) por meio do [GPUI Kit](https://github.com/longbridge/gpui-kit) (versão fixada em 1.1.0).

## Como usar

1. Instale o ffmpeg (veja abaixo). O pacote da release não o inclui.
2. Arraste um vídeo para um quadrado da grade e clique na miniatura para tocar. Clicar no nome só seleciona; arrastar o nome move o clipe. O botão **Abrir vídeo**, soltar o arquivo fora da grade ou `openlume video.mp4` carregam e já tocam.
3. Clique em **Saída na segunda tela**. A imagem vai para a tela onde a janela principal não está, em tela cheia, com a proporção mantida e fundo preto. Com uma tela só, o botão é **Saída em janela**.

| Tecla | Ação |
| --- | --- |
| Espaço | liga e desliga o apagão |
| Esc | fecha menu ou ajuda; senão, encerra a saída |
| F (na janela de saída) | liga e desliga a tela cheia |
| Ctrl+Shift+D | desliga a saída |
| Delete | limpa o clipe selecionado |

### Camadas

Cada camada toca o próprio clipe, e a saída é a soma delas, de baixo (Layer 1) para cima, sobre preto. Disparar um clipe só troca o da camada dele. O título da coluna dispara todos os clipes dela; a camada com espaço vazio naquela coluna sai do ar quando os clipes novos entram (na hora, se a coluna está toda vazia). Com **Ignore Column Trigger** (no botão Add ▾ da camada ou no menu Layer), a camada não muda no disparo de coluna e aparece marcada com ⊘.

- **X** tira o clipe da camada, **B** esconde a camada, **V** ajusta a opacidade e **S** mostra só aquela camada (um solo por vez). Com **S** e **B** na mesma camada, a saída fica preta.
- **Add ▾** escolhe a mescla: **Add** (padrão, soma a luz; o preto some), **Alpha** (cobre o que está abaixo, conforme a opacidade), **Screen** (clareia) e **Multiply** (escurece; sozinha sobre o fundo preto, fica preta).
- **X** e **B** da composição e o apagão valem para tudo.

A soma é feita na CPU. Com uma camada só aparecendo não há soma, e o quadro vai direto para a tela. Medições em [docs/camadas-medicao.md](docs/camadas-medicao.md).

Cada clipe toca em repetição até o **Loop** ser desligado. Não há áudio. Se um arquivo não puder ser aberto, o que está no ar continua e o erro aparece na janela. O idioma (português ou inglês), a largura dos painéis e a divisão da grade ficam salvos; a grade de clipes é salva na composição (veja abaixo).

### Decks e organização dos clipes

Um deck é uma página de clipes com a mesma grade de 3 camadas por 8 colunas. Os nomes ficam abaixo da grade: clicar troca de deck sem mexer no que está no ar, e **▶** marca o deck de onde vem um clipe tocando. Uma composição nova começa com três.

- O menu **Deck** tem **Novo** (vazio, no fim da lista), **Duplicar**, **Renomear** e **Remover**. Remover um deck com clipes pede confirmação e tira do ar o que era dele; os arquivos de vídeo não são apagados. Sempre fica pelo menos um deck.
- **Arraste o nome** de um clipe para outro quadrado para movê-lo; sobre um quadrado ocupado, os dois trocam de lugar. Com **Ctrl** ao soltar, o clipe é copiado, só para um quadrado vazio.
- Um clipe que está tocando e vai para outra camada continua na camada em que estava, sem quadrado marcado, até outro disparo ou o **X**.
- Ainda não há: reordenar decks, **Insert Before/After**, **Close** e **Clear Clips**, arrastar ou copiar um clipe de um deck para outro e inserir um clipe entre dois quadrados.

### Composição

O menu **Composition** tem **New** (Ctrl+N), **Open** (Ctrl+O), **Save** (Ctrl+S) e **Save As** (Ctrl+Shift+S), como no Resolume (no Mac, ⌘). A composição é um arquivo `.olcomp` com os decks, os vídeos de cada quadrado (caminho, nome e repetição) e a opacidade, o **B**, o **S** e a mescla de cada camada. Composições salvas pela 0.5.0 e pela 0.6.0 abrem com os clipes no Deck 1. As salvas por esta versão com decks alterados (outro nome, outra quantidade ou clipes fora do primeiro) não abrem nas anteriores. Os vídeos não são copiados para dentro dela. O preset do Advanced Output é salvo à parte.

- A última composição salva ou aberta volta ao abrir o programa.
- Vídeo ausente ou estragado continua na grade, marcado **⚠ indisponível**; clicar na miniatura tenta de novo.
- Sair, abrir outra ou começar uma nova com alterações não salvas pergunta antes. O título da janela mostra `*`. Com um clipe no ar, **New** e **Open** pedem confirmação mesmo sem alterações, porque a saída apaga. **Save As** confirma antes de substituir um arquivo que já existe.
- Também dá para abrir arrastando o `.olcomp` para a janela ou com `openlume minha.olcomp`.
- No Linux sem janela de arquivos do sistema (xdg-desktop-portal), **Save As** grava em `Documentos/OpenLume/compositions` e mostra o caminho.

### Preview Monitor

O clipe selecionado (ou o arquivo escolhido em **Files**) roda em movimento, em até 320x180 e 15 quadros por segundo, com prioridade abaixo da do vídeo no ar. Se ele já é o que está no ar, a prévia repete o monitor de saída.

O código separa o motor (`src/motor/`: vídeo, reprodução, grade e telas) da interface (`src/tela/`). Ícones, fontes e logo: [assets/LICENCAS.md](assets/LICENCAS.md).

A barra de status, no rodapé, mostra os quadros por segundo (fps) do arquivo, os exibidos no último segundo e os quadros perdidos. Com a saída aberta, os números se referem a ela, e o monitor da janela principal cai para cerca de 10 fps.

### ffmpeg

O OpenLume usa os programas `ffmpeg` e `ffprobe` como processos separados; nada é linkado. Ele procura primeiro na pasta do próprio executável e depois no PATH. A release não distribui o ffmpeg; se um dia for distribuído junto do aplicativo, use um build **LGPL** (por exemplo, os `lgpl` de [BtbN/FFmpeg-Builds](https://github.com/BtbN/FFmpeg-Builds/releases)); pacotes de distribuições Linux costumam ser GPL e servem para uso local.

- Ubuntu/Debian: `sudo apt install ffmpeg`
- Windows: `winget install --id Gyan.FFmpeg -e`

Depois de instalar, feche e abra o OpenLume de novo.

### Formatos testados

| Contêiner | Codec | Resolução e taxa |
| --- | --- | --- |
| MP4 | H.264 | 1920x1080 a 30 e 60 fps |
| WebM | VP9 | 1920x1080 a 30 e 60 fps |
| MP4 | H.264 | 1440x1080 (4:3) e 1080x1920 (vertical) a 30 fps |

Testado com vídeos sintéticos, no Linux com X11 e ffmpeg 8.1 LGPL. Outros formatos que o ffmpeg decodifica podem funcionar, mas não foram testados.

### Medir a fluidez

```bash
openlume video.mp4 --medir 15          # só a janela principal
openlume video.mp4 --saida --medir 15  # com a saída aberta
```

Toca pelo tempo pedido (contados do primeiro quadro), imprime uma linha e sai:

```text
medida fps_origem=30.00 fps_exibido=21.06 quadros_exibidos=316 quadros_perdidos=134 segundos=15.00 resolucao=1920x1080 saida=nao
```

`saida` é `tela_cheia`, `janela` ou `nao`. Códigos de saída: `0` exibiu quadros; `1` nenhum quadro exibido ou erro no vídeo; `2` uso incorreto. No Windows, redirecione a saída para um arquivo ou outro programa (`openlume video.mp4 --medir 10 > medida.txt`).

### Limites conhecidos

- No Linux com Wayland o programa não escolhe o monitor: arraste a janela de saída para a segunda tela e aperte **F**.
- O ponteiro do mouse aparece na saída se for levado para a segunda tela.
- Sem placa de vídeo (renderização por software), 1080p não chega à taxa do arquivo.
- O diálogo **Abrir vídeo** no Linux depende do `xdg-desktop-portal`, presente nos ambientes de trabalho comuns.

## Instalar as dependências

Em todos os sistemas, instale o Rust estável pelo [rustup](https://rustup.rs). O projeto usa a edição 2024 (as bibliotecas atuais exigem Rust 1.95 ou mais novo; prefira a última estável).

### Linux (Ubuntu/Debian)

```bash
sudo apt-get update
sudo apt-get install -y build-essential clang pkg-config \
  libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev \
  libvulkan1 mesa-vulkan-drivers
```

Para abrir a janela é preciso um driver Vulkan. Placas NVIDIA usam o driver do fabricante; `mesa-vulkan-drivers` cobre Intel, AMD e a renderização por software.

### Windows

- [Build Tools para Visual Studio](https://visualstudio.microsoft.com/pt-br/downloads/) com a carga de trabalho "Desenvolvimento para desktop com C++" (inclui o compilador MSVC e o Windows SDK).

### macOS

```bash
xcode-select --install
```

## Rodar

Na pasta do projeto, em qualquer um dos três sistemas:

```bash
cargo run --locked
```

Para tocar vídeos é preciso o ffmpeg (veja "ffmpeg").

A primeira compilação baixa e compila muitas bibliotecas e demora vários minutos. Para uma versão otimizada, use `cargo run --release --locked`.

## CI

No GitHub Actions, o Linux é verificado em cada push na `main` e em pull requests (mudanças só em arquivos `.md` não disparam). Windows e macOS são compilados apenas manualmente, em Actions > CI > Run workflow, para poupar minutos.

## Release

Depois do CI verde na `main`, o workflow `Release` publica uma prerelease se houver commit `feat`, `fix`, `perf` ou incompatível (`!`) desde a última tag. A versão começa em 0.1.0 e é calculada pelo [git-cliff](https://git-cliff.org) (`cliff.toml`). Ela é gravada no binário só durante a release; o `Cargo.toml` do repositório não muda.

Para só conferir a próxima versão: Actions > Release > Run workflow, com "apenas_calcular" marcado.

Para desfazer uma release de teste: `gh release delete vX.Y.Z --cleanup-tag`.

## Conferir antes de enviar mudanças

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
```

## Licença

Copyright (C) 2026 CarlosTech. Código sob [GPL-3.0-or-later](LICENSE). O nome e o logo do OpenLume são reservados e ficam fora da licença: veja [AVISOS.md](AVISOS.md). Para relatar falhas de segurança, veja [SECURITY.md](SECURITY.md).
