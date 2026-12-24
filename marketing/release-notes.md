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
2. Clique na **miniatura** para colocar no ar. Clicar no **nome** só seleciona. **Column 1** a **Column 8** disparam todos os clipes da coluna, cada um na sua camada; camada com o quadrado vazio nessa coluna sai do ar quando os clipes novos entram. Para uma camada continuar tocando, ligue **Ignore Column Trigger** no botão Add ▾ dela.
3. Ligue o projetor ou segundo monitor e clique em **Saída na segunda tela** (com uma tela só, **Saída em janela**).
4. **Espaço** liga e desliga o apagão. **Esc** encerra a saída. **F**, na janela de saída, alterna a tela cheia.
5. **X** tira o clipe do ar na camada, **B** esconde a camada, **S** mostra só ela, a barra **V** ajusta a opacidade (botão direito volta a 100%) e **Add ▾** escolhe a mescla (Add, Alpha, Screen ou Multiply).
6. **Abrir vídeo**, arrastar para fora da grade ou `openlume video.mp4` carregam e já tocam.
7. Clique no **nome** de um clipe: ele roda no **Preview Monitor** sem ir ao ar. **Arraste o nome** para mover o clipe (sobre outro, trocam de lugar); com **Ctrl** ao soltar num quadrado vazio, copia.
8. **Ctrl+S** salva a composição (decks, grade e ajustes das camadas). Feche e abra o programa: ela volta. **Ctrl+N** começa uma nova e **Ctrl+O** abre outra.

**Camadas somadas:** os vídeos das três camadas tocam juntos, de baixo (Layer 1) para cima; disparar um clipe só troca o da camada dele. Somar vídeos pesa no processador: em máquina fraca, use 720p. O que aparece em cinza ainda não está disponível.

### 5. Advanced Output (mapeamento)
Abra **Output > Advanced** para mapear a imagem: screens, slices, máscaras, warp (4 cantos em perspectiva, grade Linear ou Bezier), test card e presets. Projetor desconectado suspende a saída e ela volta ao reconectar; depois de **Ctrl+Shift+D**, só religa quando você pedir.

**Ficou de fora:** Edge Blending e Black Level, Polygon Slices, máscaras por slice no Input Selection, Delay, screen virtual como entrada de outra, NDI, Syphon/Spout, placas de captura, DMX, Input/Output Guides, opções de vista e importação de arquivos de outros programas.

No Linux, muitos ambientes usam Alt+arrastar para mover a janela; para duplicar, use **Ctrl+D**.

### 6. Como testar o Advanced Output
1. Abra um vídeo e entre em **Output > Advanced**. Deve aparecer uma screen com uma slice.
2. Ligue o **Test Card**. Em **Output Transformation**, arraste a slice e, em **Edit Points**, os 4 cantos.
3. Adicione uma máscara e experimente **Invert**.
4. Com um projetor ou segundo monitor, escolha-o em **Device**. Desconecte e reconecte para ver a saída suspender e voltar.
5. **Ctrl+Shift+D** desliga as saídas. Salve em **Preset > Save As**, feche e abra o programa: a configuração deve voltar.

Se algo falhar, diga o sistema, o tamanho das telas e o que você fez antes.

### 7. Como testar a composição e o Preview Monitor
1. Coloque dois vídeos na grade, mude a opacidade de uma camada e pressione **Ctrl+S**. Escolha o nome do arquivo `.olcomp`.
2. Feche e abra o programa: grade e ajustes devem voltar.
3. Mude algo: o título da janela ganha `*`. Ao fechar, o programa deve perguntar se você quer salvar.
4. **Ctrl+N** começa uma composição nova e **Ctrl+O** reabre a salva. Os dois também estão no menu **Composition**, com **Save As** (Ctrl+Shift+S), que pede confirmação antes de substituir um arquivo que já existe.
5. Feche, renomeie um dos vídeos no disco e abra de novo: o clipe aparece como **indisponível**. Devolva o nome e clique na miniatura para tentar outra vez.
6. Clique no **nome** de um clipe: a imagem deve se mover no **Preview Monitor** sem ir ao ar.

**Ficou de fora:** a composição guarda o caminho dos vídeos, não os arquivos (leve os vídeos junto); o preset do Advanced Output é salvo à parte; o Preview Monitor é reduzido (até 320x180, 15 quadros por segundo); a aba **Compositions** ainda não funciona; nos decks ainda não há reordenar, inserir antes ou depois, fechar, limpar todos os clipes nem levar um clipe de um deck para outro; não há como religar um vídeo movido para outra pasta; a prévia não para com a janela minimizada.

**Limitações conhecidas:** **Esc** e **Enter** podem não responder às perguntas de confirmação (use o mouse); **Ctrl+S**, **Ctrl+N** e **Ctrl+O** não funcionam com o foco na janela de saída.

**Atenção:** **Ctrl+N** ou abrir outra composição tira do ar o vídeo que está tocando. O programa pede confirmação antes.

### 8. Como testar as camadas
1. Coloque um vídeo em cada uma das três camadas, na mesma coluna, e clique no título da coluna: os três tocam juntos.
2. Em **Add ▾**, experimente **Add**, **Alpha**, **Screen** e **Multiply**. **S** mostra só aquela camada.
3. Clique numa coluna com um quadrado vazio: a camada desse quadrado sai do ar quando os clipes novos entram.
4. Ligue **Ignore Column Trigger** numa camada (marcada com ⊘) e troque de coluna: ela não muda.

Composições salvas pela 0.5.0 e pela 0.6.0 abrem com os clipes no Deck 1. As salvas por esta versão com decks alterados (outro nome, outra quantidade ou clipes fora do primeiro) não abrem nas anteriores.

### 9. Como testar os decks
1. Coloque um vídeo no Deck 1 e dispare. Clique em **Deck 2**, abaixo da grade: o vídeo continua no ar.
2. No menu **Deck**, experimente **Novo**, **Duplicar** e **Renomear**.
3. **Remover** um deck com clipes pede confirmação; o que estiver no ar dele sai da saída.
4. Arraste o **nome** de um clipe para outro quadrado; repita com **Ctrl** ao soltar para copiar.
5. Salve, feche e abra: os decks e os clipes voltam.

### Formatos e limites
- Até 32 decks por composição.
- **Desempenho:** com 3 vídeos 1080p num computador sem placa de vídeo, a saída cai para 4 a 8 quadros por segundo (medido em Linux, máquina virtual). Nesse caso, prefira 720p.
- Testes de vídeo com material sintético, em máquinas virtuais sem placa de vídeo.
- A fluidez pode ficar abaixo da do arquivo, principalmente sem placa de vídeo. Nos testes sem placa, esta interface ficou mais pesada que a versão anterior.
- **Disparo do clipe:** pode levar mais que os 0,2 s planejados (cerca de 0,3 s nos testes sem placa de vídeo). Esta versão ainda não atende essa meta.
- Em tela 1366×768 com escala de 150%, é preciso rolar a grade para ver a camada 1.
- Não há áudio.
- Windows: testes automáticos, três camadas 720p tocando juntas, mesclas, Solo, coluna com quadrado vazio, Ignore Column Trigger, troca de deck com vídeo no ar, menu **Deck**, mover, trocar e copiar clipe pelo nome, aviso de vídeo indisponível, salvar, fechar e reabrir a composição e abrir a janela Advanced Output, conferidos em máquina virtual (1024x768). **Não testado no Windows:** 1080p, uso completo (inclusive mapeamento com vídeo), a janela de abrir arquivo (**Ctrl+O**) e arrastar um `.olcomp`. **Não testado:** segunda tela, projetor real, GPU (placa de vídeo) e Wayland.
- No Linux, o botão **Abrir vídeo** usa o `xdg-desktop-portal`, presente nos ambientes de trabalho comuns. Sem ele, arraste o arquivo ou use a linha de comando.
