# OpenLume: viabilidade técnica (contribuição do CTO)

Data: 23/12/2026. Fase: levantamento de requisitos. Nenhum código foi escrito.
Legenda: **[F]** fato de fonte pública (link). **[S]** suposição ou proposta do CTO, a validar em protótipo.

**Conclusão [S]:** é viável como software de VJ próprio, começando por um MVP enxuto. Paridade com o Resolume não deve ser meta do MVP. O maior risco é o desempenho com várias camadas de vídeo, e precisa de protótipo antes de fechar a stack.

## 0. Referência de mercado
- [F] Resolume: áudio-reatividade por FFT, MIDI e OSC mapeáveis, saída DMX, NDI/Syphon/Spout, efeitos VST ([página do produto](https://resolume.com/software/avenue-arena)).
- [F] Mínimo do Resolume: Windows 10 ou macOS 13.4, 8 GB de RAM, GPU Nvidia/AMD (ou Iris Pro/Apple Silicon). Recomendado no Windows: i7 6 núcleos, RTX 4070, 16 GB, SSD M.2 ([especificações](https://resolume.com/support/en/tech-specs)).
- [F] Já existe projeto aberto próximo: [vimix](https://github.com/brunoherbelin/vimix), GPL-3.0, Linux e macOS, Windows experimental. [S] Vale avaliar o que ele não cobre antes de construir.

## 1. Arquitetura de alto nível [S]
```mermaid
flowchart LR
  Midia[Arquivos, câmera, NDI/Spout/Syphon] --> Dec[Decodificação em threads próprias]
  Dec --> Fila[Fila de quadros / texturas GPU]
  Ctrl[UI, MIDI, OSC] --> Estado[Estado do show + relógio/BPM]
  Audio[Entrada de áudio + FFT] --> Estado
  Estado --> Render[Compositor GPU: camadas, mesclas, shaders]
  Fila --> Render
  Render --> Saida[Mapeamento de saída]
  Saida --> Telas[Projetores/telas]
  Saida --> Rede[NDI/Spout/Syphon]
  Render --> DMX[Amostragem de pixels para Art-Net/sACN]
```
- **Motor de render:** só GPU, com relógio próprio; a interface nunca bloqueia a saída.
- **Decodificação:** separada do render, com pré-carga dos clipes. Dois caminhos: codec de GPU (HAP) para performance e H.264/H.265 por hardware para conveniência.
- **Efeitos:** shaders com manifesto de parâmetros, compatíveis com [ISF](https://docs.isf.video/) quando possível.
- **Áudio:** captura, FFT e BPM; parâmetros assinam faixas de frequência. Tocar o áudio dos clipes fica para depois.
- **Controle:** MIDI e OSC entram num único barramento de parâmetros; DMX entra depois.
- **Saídas:** tela cheia primeiro; correção de 4 cantos; malha, máscaras e soft edge depois.
- **Extensões:** API de plugin definida só após o MVP.

## 2. Plataformas e stack
**Plataformas [S]:** Windows 10/11 e macOS (Apple Silicon) no MVP; Linux compilando em CI desde o início, com suporte oficial depois. Android/iOS e web: fora.

| Opção | Base | A favor | Contra |
|---|---|---|---|
| **A (recomendada [S])** | Rust + wgpu + FFmpeg (build LGPL) + UI egui | segurança de memória; uma API para Vulkan/Metal/D3D12 | integração com Spout/Syphon/FFGL e vídeo por hardware exige código nativo |
| B | C++ + Qt 6 + Vulkan/Metal ou OpenGL | ecossistema maduro de vídeo e SDKs | mais risco de travamentos; licença do Qt a analisar |
| C | C++ + openFrameworks/OpenGL | protótipo rápido | OpenGL é legado no macOS |

- [F] [wgpu](https://github.com/gfx-rs/wgpu) é MIT/Apache-2.0, roda em Vulkan, Metal, D3D12 e OpenGL.
- [F] [FFmpeg](https://www.ffmpeg.org/legal.html) é LGPL 2.1+, mas vira GPL com partes opcionais; para LGPL, sem `--enable-gpl` e `--enable-nonfree`.
- [F] [HAP](https://github.com/Vidvox/hap): codec decodificado na GPU, licença estilo FreeBSD.
- [F] [RtMidi](https://github.com/thestk/rtmidi/blob/master/LICENSE): licença permissiva estilo MIT. [Spout2](https://github.com/leadedge/Spout2): BSD-2. [Syphon](https://github.com/Syphon/Syphon-Framework): estilo BSD. [OLA](https://github.com/OpenLightingProject/ola) (DMX): LGPL-2.1 indicada no repositório.
- [F] [FFGL](https://github.com/resolume/ffgl): SDK de plugins BSD-3. [S] Usar o SDK é diferente de copiar o Resolume, mas é baseado em OpenGL e complica a opção A.
- [S] Não verificados: licenças do egui e do Qt; suporte a ASIO (a página do SDK não mostrou os termos).

## 3. Requisitos não funcionais (metas propostas [S], nada medido)
**Hardware de referência [S]:**
- **R1 (Windows):** CPU 6 núcleos, GPU classe RTX 4060, 16 GB, SSD NVMe.
- **R2 (Mac):** Apple Silicon classe M2 Pro, 16 GB, SSD.

| Requisito | Meta MVP em R1/R2 |
|---|---|
| Saída | 1920x1080 a 60 FPS |
| Camadas | 4 de vídeo HAP 1080p60 + 2 efeitos por camada |
| Regularidade | menos de 0,1% de quadros perdidos em 30 min |
| Disparo de clipe pré-carregado até a saída | p95 até 50 ms |
| MIDI/OSC até mudança visível | p95 até 35 ms |
| Áudio até reação visual | p95 até 50 ms |
| Estabilidade | 8 h contínuas sem travar; memória cresce no máximo 5% após aquecimento |
| Recuperação | reabrir o último projeto em até 15 s |
| Falha de arquivo ou dispositivo | saída continua; aviso só na interface |
| Fase seguinte | 4K60 com 3 camadas; 2 saídas independentes |

## 4. Escopo por fases [S]
- **MVP:** grade de clipes, 4 camadas, modos de mescla, opacidade/transição, HAP e H.264, efeitos básicos por shader, MIDI learn, OSC de entrada, FFT/BPM simples, 1 saída em tela cheia com 4 cantos, salvar/abrir projeto.
- **Fase 2:** Spout/Syphon, múltiplas saídas, máscaras e malha, câmera e captura, importação ISF mais ampla, Linux oficial.
- **Fase 3:** NDI, Art-Net/sACN, soft edge, timecode, API de plugins, 4K com várias saídas.
- **Fora por ora:** compatibilidade com projetos ou codec DXV do Resolume, VST, editor nodal.

## 5. Riscos e mitigação
| Risco [S, salvo indicação] | Mitigação |
|---|---|
| Vídeo não sustenta 60 FPS | protótipo de decodificação + composição em R1/R2 antes de fechar a stack |
| Diferenças de GPU e driver | matriz de teste Nvidia, AMD, Intel, Apple |
| Spout/Syphon difíceis de integrar ao wgpu | provar cedo com um teste de textura compartilhada |
| ISF usa GLSL ([fonte](https://docs.isf.video/)); conversão no wgpu pode falhar | testar uma amostra de shaders; prometer só o subconjunto aprovado |
| NDI é SDK proprietário com termos próprios ([licenciamento](https://docs.ndi.video/all/developing-with-ndi/sdk/licensing), lido só via resumo de busca) e há [entendimento de incompatibilidade com GPL](https://ffmpeg.org/pipermail/ffmpeg-devel/2018-February/225356.html) | módulo opcional e revisão jurídica |
| Patentes de H.264/H.265/AAC | usar decodificadores do sistema; revisão jurídica antes de distribuir |
| Copiar código, marca ou interface de terceiros | interface própria; não reaproveitar código GPL se a licença for permissiva |
| Teste de hardware exige equipamento (projetor, controlador, nó DMX) | levantar o que existe; compra só com aprovação do fundador |
| Equipe sem experiência comprovada em tempo real/GPU | protótipos curtos revisados pelo Tech Lead antes do compromisso |

## 6. Decisões em aberto para o fundador
1. Licença: GPL-3.0 (protege o código aberto) ou MIT/Apache-2.0 (adoção e uso comercial mais fáceis)? Recomendação [S]: decidir antes do primeiro código; sem preferência por abertura obrigatória, MPL-2.0 ou Apache-2.0.
2. Plataformas do MVP: Windows + macOS, ou só Windows para reduzir esforço?
3. NDI e DMX precisam estar no MVP? Recomendação: não.
4. Público principal: VJ de clubes/eventos ou instalações e projeção mapeada?
5. Há hardware de referência disponível? Algum gasto só com aprovação.
6. O repositório continua privado até quando?
