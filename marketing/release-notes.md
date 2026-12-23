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

### 4. Escolher o vídeo e usar a segunda tela
1. Clique em **Abrir vídeo** e escolha o arquivo. Também dá para arrastar o arquivo para a janela ou usar a linha de comando (`openlume video.mp4`).
2. O vídeo toca em repetição, sem áudio e sem pausa.
3. Ligue o projetor ou segundo monitor e clique em **Saída na segunda tela**. A imagem vai em tela cheia para a tela onde a janela principal não está.
4. Para encerrar, aperte **Esc** ou clique em **Encerrar saída (Esc)**. Se a segunda tela for desconectada, a saída passa para a tela principal: aperte **Esc**.

Com uma tela só, o botão é **Saída em janela**. Na janela de saída, **F** liga e desliga a tela cheia. No Linux com Wayland, arraste a janela de saída para a segunda tela e aperte **F**.

### Formatos e limites
- Testados pelo desenvolvimento, só no Linux (X11 virtual) e com vídeos sintéticos: MP4 H.264 e WebM VP9 em 1080p (30 e 60 fps), MP4 H.264 4:3 e vertical.
- A fluidez pode ficar abaixo da do arquivo, principalmente sem placa de vídeo.
- Segunda tela em monitor ou projetor físico: **não testada**.
- No Linux, o botão **Abrir vídeo** usa o `xdg-desktop-portal`, presente nos ambientes de trabalho comuns. Sem ele, arraste o arquivo ou use a linha de comando.
