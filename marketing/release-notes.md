# OpenLume {{version}}

Data: {{date}}

> **Estado do projeto:** fase inicial de um software de vídeo ao vivo (VJ). Esta é uma versão de teste com reprodução de vídeo; o nome é provisório.

## Novidades
{{changes}}

## Passo a passo

### 1. O que baixar
Em **Assets**, no fim desta página, baixe um arquivo:

- **Windows 64 bits:** `openlume-{{version}}-windows-x86_64.zip`
- **Linux 64 bits:** `openlume-{{version}}-linux-x86_64.tar.gz`

O pacote **não inclui o ffmpeg**: instale-o (passo abaixo), senão o app abre mas não toca vídeos. Os demais anexos não são necessários para usar o app.

### 2. Como extrair e abrir no Windows
1. Clique com o botão direito no `.zip` e escolha **Extrair tudo**. Não abra o app de dentro do `.zip`.
2. Instale o ffmpeg: no Terminal (PowerShell), rode `winget install --id Gyan.FFmpeg -e`.
3. Depois de instalar, feche o OpenLume, se estiver aberto, e abra de novo com dois cliques em `openlume.exe`. Se ele ainda não achar o ffmpeg, saia da sua conta do Windows e entre de novo.
4. Como o programa não tem assinatura digital, o Windows pode mostrar "O Windows protegeu o computador" (SmartScreen). Se você confia na origem, clique em **Mais informações** e em **Executar assim mesmo**.
5. Mantenha o driver de vídeo atualizado.

### 3. Como extrair e abrir no Linux
1. Instale o ffmpeg e as bibliotecas necessárias (Debian/Ubuntu):
   `sudo apt install ffmpeg libvulkan1 mesa-vulkan-drivers libx11-6 libxkbcommon-x11-0`
   O app precisa de um driver Vulkan. Em placa NVIDIA, use o driver do fabricante.
2. Extraia: `tar -xzf openlume-{{version}}-linux-x86_64.tar.gz`
3. Abra: `cd openlume-{{version}}-linux-x86_64 && ./openlume`

### 4. A tela que já toca (passo a passo)
1. Arraste um vídeo (MP4) para um quadrado da grade. Aparece a miniatura. A aba **Files**, à direita, também serve: arraste o arquivo de lá.
2. Clique na **miniatura** para colocar no ar. Clicar no **nome** só seleciona. **Column 1** a **Column 8** disparam a coluna.
3. Ligue o projetor ou segundo monitor e clique em **Saída na segunda tela** (com uma tela só, **Saída em janela**).
4. **Espaço** liga e desliga o apagão. **Esc** encerra a saída. **F**, na janela de saída, alterna a tela cheia.
5. **X** tira o clipe do ar na camada, **B** esconde a camada e a barra **V** ajusta a opacidade (botão direito volta a 100%).
6. **Abrir vídeo**, arrastar para fora da grade ou `openlume video.mp4` carregam e já tocam.
7. Clique no **nome** de um clipe: ele roda no **Preview Monitor** sem ir ao ar.
8. **Ctrl+S** salva a composição (grade e ajustes das camadas). Feche e abra o programa: ela volta. **Ctrl+N** começa uma nova e **Ctrl+O** abre outra.

**Toca um vídeo por vez:** disparar um clipe em outra camada substitui o que está no ar. O que aparece em cinza ainda não está disponível.

### 5. Advanced Output (mapeamento)
Abra **Output > Advanced** para mapear a imagem: screens, slices, máscaras, warp pelos 4 cantos, test card e presets. Projetor desconectado suspende a saída e ela volta ao reconectar; depois de **Ctrl+Shift+D**, só religa quando você pedir.

**Ficou de fora:** Edge Blending e Black Level, warp em grade e Bezier, Polygon Slices, máscaras por slice no Input Selection, Delay, screen virtual como entrada de outra, NDI, Syphon/Spout, placas de captura, DMX, Input/Output Guides, opções de vista e importação de arquivos de outros programas.

No Linux, muitos ambientes usam Alt+arrastar para mover a janela; para duplicar, use **Ctrl+D**.

### 6. Como testar o Advanced Output
1. Abra um vídeo e entre em **Output > Advanced**. Deve aparecer uma screen com uma slice.
2. Ligue o **Test Card**. Em **Output Transformation**, arraste a slice e, em **Edit Points**, os 4 cantos.
3. Adicione uma máscara e experimente **Invert**.
4. Com um projetor ou segundo monitor, escolha-o em **Device**. Desconecte e reconecte para ver a saída suspender e voltar.
5. **Ctrl+Shift+D** desliga as saídas. Salve em **Preset > Save As**, feche e abra o programa: a configuração deve voltar.

Se algo falhar, diga o sistema, o tamanho das telas e o que você fez antes.

### Formatos e limites
- Testes de vídeo com material sintético, em máquinas virtuais sem placa de vídeo.
- A fluidez pode ficar abaixo da do arquivo, principalmente sem placa de vídeo. Nos testes sem placa, esta interface ficou mais pesada que a versão anterior.
- **Disparo do clipe:** pode levar mais que os 0,2 s planejados (cerca de 0,3 s nos testes sem placa de vídeo). Esta versão ainda não atende essa meta.
- Em tela 1366×768 com escala de 150%, é preciso rolar a grade para ver a camada 1.
- Não há áudio.
- Windows: testes automáticos, abertura do programa e da janela Advanced Output conferidos em máquina virtual (1024x768). **Não testado:** uso completo no Windows (inclusive mapeamento com vídeo), segunda tela, projetor real, GPU (placa de vídeo) e Wayland.
- No Linux, o botão **Abrir vídeo** usa o `xdg-desktop-portal`, presente nos ambientes de trabalho comuns. Sem ele, arraste o arquivo ou use a linha de comando.
