# Advanced Output

Mapeamento da saída: cada **screen** (um monitor ou uma tela virtual) tem **slices**, recortes do vídeo que você posiciona e deforma na projeção, e **máscaras**. Abra em **Output > Advanced**. Os nomes dos controles ficam em inglês, como no Resolume.

A implementação é própria e foi feita a partir das páginas públicas de ajuda do Resolume. Não há código, arquivo, ícone, imagem nem texto do Resolume aqui.

## Uso rápido

1. **Output > Advanced**. Sem configuração anterior há uma screen com uma slice de área inteira. Em tela que não é 16:9, a slice nova ocupa a área 16:9 centralizada (a imagem não deforma; **Whole Area** estica até as bordas).
2. Em **Device** (ou botão direito na screen), escolha o monitor. Cada monitor aceita uma screen; a anterior volta para **Virtual**.
3. Na aba **Input Selection**, escolha que pedaço do vídeo cada slice mostra.
4. Na aba **Output Transformation**, use **Transform** (mover, redimensionar, girar) ou **Edit Points** (os 4 cantos, em perspectiva, e a grade de warp).
5. **Test Card** (também em Output > Show Test Card) mostra grade, diagonais, nome e tamanho da screen, passando pelo mapeamento.
6. **Preset > Save As** guarda a configuração. A última usada volta ao abrir o programa.

## O que tem

- **Screens e slices:** botão **+** (Screen, Virtual Screen, Slice), liga/desliga, dobra, renomear com dois cliques, arrastar slice entre screens e reordenar.
- **Screen:** Device, Width e Height (virtual), Opacity, Brightness, Contrast, Red, Green, Blue.
- **Slice:** X, Y, Width, Height, Rotation; na saída, também Brightness, Contrast, Red, Green, Blue, Flip Horizontal, Flip Vertical, **Is Key** (onde há imagem sai branco) e **Black BG** (a área sem imagem cobre o que está embaixo).
- **Máscaras** (por screen, na saída): Rectangle, Triangle, Circle, Freeform e **Invert**. Sem Invert, aparece só o que está dentro da máscara; com Invert, a máscara fura a imagem. Em Edit Points, dois cliques criam ou removem um ponto. No Freeform, clique para marcar os pontos e aperte Enter.
- **Botão direito na slice:** Center X, Center Y, Mirror X, Mirror Y, Left Half, Right Half, Bottom Half, Top Half, Whole Area, Bring Forwards, Bring Backwards, Duplicate, Match Output Shape.
- **Campos numéricos** aceitam conta, como `1920/3`.

## Warp (Edit Points, na saída)

Com uma slice selecionada há três tipos de ponto:

- **Cantos grandes:** perspectiva. A grade acompanha.
- **Pontos menores:** grade de warp, sem ajuste de perspectiva. Começa em 2×2, logo por dentro dos cantos (o recuo é só do desenho). Em **Points X** e **Points Y** escolha de 2 a 9 pontos por direção; o formato atual é mantido o mais perto possível.
- **Alças** (só em **Bezier**): duas por ponto, uma por direção; o outro lado é o espelho.

Arraste com o mouse ou use as setas; Shift+clique ou laço seleciona vários pontos (o laço não pega alças). **Reset Warp** volta à grade reta sem mexer nos cantos. O warp fica salvo no preset. Presets da 0.7.0 continuam abrindo; um preset com warp não abre na 0.7.0.

A ordem da lista é a ordem de desenho: a última slice fica na frente.

## Atalhos (na janela Advanced Output)

| Tecla | Ação |
| --- | --- |
| Ctrl+Z / Ctrl+Y | desfazer / refazer |
| Ctrl+D | duplicar |
| Backspace ou Delete | apagar |
| Setas / Shift+setas | mover 1 px / 10 px |
| Shift ao arrastar | um eixo só, mantém a proporção, gira de 45° em 45° |
| Alt ao arrastar | duplica; ao redimensionar, a partir do centro |
| Ctrl ao arrastar | sem encaixe (snapping) |
| Shift+clique ou laço | selecionar várias |
| Roda ou Ctrl+ / Ctrl- | zoom (Ctrl+0 volta) |
| Espaço+arrastar | mover a vista |
| Esc | cancelar ou desfazer a seleção |
| Ctrl+Shift+D | desligar todas as saídas (vale em qualquer janela) |

No Linux, muitos ambientes usam **Alt+arrastar** para mover a janela; nesse caso o gesto não chega ao OpenLume. Use Ctrl+D, ou troque a tecla nas configurações do sistema.

## Arquivos

- Presets: `Documentos/OpenLume/presets/screensetup/<nome>.xml` (formato próprio; não lê arquivos do Resolume).
- Última configuração: `advanced.xml`, na pasta de configuração do OpenLume (`%APPDATA%\openlume` no Windows, `~/.config/openlume` no Linux).
- Arquivo inválido: aparece um aviso e entra a configuração padrão; uma cópia fica em `advanced.xml.invalid`.
- Monitor ausente: aparece um aviso e a saída dessa screen fica suspensa. A escolha continua salva e a saída volta quando o monitor reaparece na mesma posição e resolução.
- Depois de **Ctrl+Shift+D** (ou Esc, ou o botão), nada religa sozinho: use **Turn Outputs On**, o botão de saída, o menu Output ou escolha um **Device**.

## O que ficou de fora

- Edge Blending e Black Level.
- Polygon Slices.
- Máscaras por slice no Input Selection.
- Delay.
- Screen virtual como entrada de outra.
- NDI, Syphon/Spout, placas de captura e DMX.
- Input Guides e Output Guides.
- Opções de vista.
- Importação de arquivos do Resolume.
- Repetir a transformação com Ctrl+D depois de um Alt+arrastar.

## Desempenho

O mapeamento roda na CPU, fora da thread da interface, com uma tabela que só é refeita quando a configuração muda. A composição é de 1920×1080 e a amostragem é pelo pixel mais próximo (bordas inclinadas ficam serrilhadas). Com a configuração neutra (uma slice no enquadramento padrão, sem cor nem máscara), o quadro original vai direto para a saída, sem cópia.

Medido numa máquina de 4 núcleos, sem placa de vídeo e com outros processos rodando (carga de 7 a 9), em tela virtual, com vídeo sintético. Os números variam muito entre rodadas: a diferença de cerca de 8% entre as médias é bem menor que a variação, então não dá para afirmar igualdade exata nem perda. Vale repetir numa máquina ociosa.

| Cenário | 0.3.1 (antes) | Com Advanced Output |
| --- | --- | --- |
| Só a janela principal, 720p, 9 rodadas, fps médio | 9,5 (6,5 a 12,4) | 8,7 (5,9 a 10,4) |
| Saída 1080p neutra, 9 rodadas, fps médio | 6,7 (4,8 a 9,3) | 6,2 (4,7 a 8,0) |
| Saída 1080p com warp | não existia | 5,9 a 6,8 fps; 34 a 47 ms para mapear cada quadro |

Teste isolado do mapa em 1080p (`cargo test --release tempo_do_mapa -- --ignored --nocapture`): tabela em 50 ms (só ao mudar a configuração), quadro em 14 ms com warp e 26 ms com warp e cor.

## Não testado

Windows em execução, projetor físico, máquina com placa de vídeo e Wayland. No Wayland o programa não escolhe o monitor das saídas.
