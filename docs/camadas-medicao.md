# Camadas somadas: medições

Comparação da versão com camadas com a 0.5.0 (commit `8477328`).

## Como foi medido

- Máquina compartilhada, 4 núcleos, cerca de 7 GB, **sem placa de vídeo** (desenho por software). Carga entre 5 e 12 durante as medições.
- Tela virtual X11: operador 1366x768 e projetor 1920x1080.
- Vídeos sintéticos H.264 a 30 fps, em 720p e 1080p.
- Warp: uma screen com os 4 cantos deslocados no Advanced Output.
- CPU: soma do programa e dos `ffmpeg` (200% = 2 núcleos). Memória: residente, mesma soma.
- Os números servem para comparar versões nesta máquina. Não dizem a taxa em um computador com placa de vídeo, e Windows não foi medido.

## Composição de um quadro (teste isolado)

`cargo test --release tempo_da_mistura -- --ignored --nocapture`, mediana em ms, até 4 threads.

| Caso | 2 camadas | 3 camadas |
| --- | --- | --- |
| 720p | 2,9 a 5,4 | 4,1 a 7,0 |
| 1080p, Add | 7,7 | 7,3 |
| 1080p, Screen | 11,6 | 15,0 |
| 1080p, Multiply | 11,9 | 9,0 |

Com uma camada de outro tamanho (precisa ser ampliada), 1080p chega a 20 ms em média. O p95 foi de 22 a 72 ms por causa da carga da máquina.

## Com o programa rodando, camadas no ar

`fps` e `compor` vêm da linha `ritmo` (`OPENLUME_LOG=1`), média de 30 s. `disparo` é a mediana, em ms, de 12 disparos na Layer 1 com as outras tocando. Uma corrida por linha, com saída em tela cheia.

| Resolução | Warp | Camadas | fps no ar | compor ms | disparo ms | CPU | Memória MB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 720p | não | 1 | 6,2 | direto | 681 (ver abaixo) | 191% | 455 |
| 720p | não | 2 | 6,6 | 9,2 | 860 | 222% | 667 |
| 720p | não | 3 | 6,7 | 13,3 | 672 | 243% | 875 |
| 720p | sim | 1 | 7,3 | direto | 484 | 219% | 520 |
| 720p | sim | 2 | 6,6 | 11,9 | 644 | 230% | 719 |
| 720p | sim | 3 | 5,3 | 17,4 | 693 | 237% | 923 |
| 1080p | não | 1 | 8,4 | direto | 846 | 243% | 664 |
| 1080p | não | 2 | 5,9 | 14,8 | 973 | 257% | 1070 |
| 1080p | não | 3 | 5,7 | 16,3 | 1296 | 283% | 1457 |
| 1080p | sim | 1 | 9,4 | direto | 805 | 253% | 706 |
| 1080p | sim | 2 | 6,1 | 12,8 | 964 | 262% | 1103 |
| 1080p | sim | 3 | 5,2 | 17,7 | 1118 | 284% | 1484 |

## Uma camada, contra a 0.5.0

Uma camada usa o caminho direto, sem composição.

`--medir 45` com a saída em janela, média de 3 corridas alternadas (uma delas descartada em 1080p sem warp, por ter aberto em tela cheia).

| Resolução | Warp | fps 0.5.0 | fps camadas | CPU 0.5.0 / camadas | Memória MB 0.5.0 / camadas |
| --- | --- | --- | --- | --- | --- |
| 720p | não | 14,9 | 13,8 | 203% / 199% | 431 / 433 |
| 720p | sim | 12,7 | 14,9 | 203% / 212% | 491 / 489 |
| 1080p | não | 12,2 | 13,0 | 230% / 234% | 474 / 474 |
| 1080p | sim | 12,2 | 11,1 | 239% / 240% | 537 / 539 |

As diferenças vão nos dois sentidos, dentro da variação entre corridas.

Atraso do disparo, mediana em ms, saída em tela cheia, corridas alternadas:

| Resolução | Disparos por versão | 0.5.0 | camadas |
| --- | --- | --- | --- |
| 720p | 120 | 418 | 407 |
| 1080p | 80 | 833 | 830 |

Rodadas menores anteriores mostraram 45 ms a mais em 720p; a repetição com 120 disparos não confirmou. A primeira tabela traz 681 ms para uma camada em 720p, de uma corrida só.

## De onde vem o atraso com 3 camadas

1080p, mediana de 48 disparos na Layer 1:

| Caso | disparo ms |
| --- | --- |
| 1 camada | 714 |
| 3 vídeos decodificando, 2 escondidos (sem composição) | 994 |
| 3 camadas somadas | 1095 |

A maior parte vem de decodificar três vídeos ao mesmo tempo no mesmo processador. A composição soma cerca de 100 ms, menos que a diferença entre corridas do mesmo caso (1029 a 1215).

## Leitura

- Uma camada: sem piora medida contra a 0.5.0.
- Compor 3 camadas em 1080p: no limite dos 16 ms (16 a 18 ms com o programa rodando).
- Com 3 camadas em 1080p o disparo passa de cerca de 0,7 s para 1,1 s e a saída cai para 5 a 6 fps nesta máquina. Em máquina sem placa de vídeo, prefira 720p.
