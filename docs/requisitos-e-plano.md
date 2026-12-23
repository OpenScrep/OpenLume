# OpenLume: análise de requisitos e plano de funcionalidades

**Data:** 23/12/2026 · **Responsável:** CPO · **Fase:** somente requisitos e plano. Nenhum código escrito.
**Legenda:** **[F]** fato de fonte pública · **[S]** suposição ou proposta, ainda não validada. Não houve entrevistas com usuários nem medição de desempenho. Não há prazos nem preços.

## 0. Ler primeiro
1. **Já existe um projeto chamado OpenLume.** [F] [felipespencer/openlume](https://github.com/felipespencer/openlume) hoje responde como [OpenLuz](https://github.com/felipespencer/openluz): autor Felipe Spencer, GPL-3.0, criado em 15/10/2026, versão `v0.3.0-beta.24` publicada em 23/12/2026. O README do ramo principal ainda usa o nome OpenLume. Não sabemos se o fundador tem relação com esse autor.
2. **Nome com risco.** [F] [openlume.com](https://openlume.com) é um serviço ativo de outro ramo (consulta do CISO). Bases de marca não foram verificadas. Tratar "OpenLume" como nome provisório.
3. **Cuidado com o código do OpenLuz.** Segundo o CISO, as notas do repositório registram análise descompilada de software da Resolume. Não reaproveitar nada antes de revisão jurídica.

## 1. Visão [S]
Um software livre para tocar vídeo e visuais ao vivo que uma pessoa iniciante consegue usar no primeiro dia e que **nunca fica preto por erro**. Identidade própria: nome, marca, artes, textos e interface criados do zero. Paridade com o Resolume não é meta.

## 2. Público [S]
| Perfil | Contexto | Precisa de | No MVP |
|---|---|---|---|
| P1 VJ iniciante | festa pequena, notebook e 1 projetor | tocar no primeiro dia | foco |
| P2 VJ de clube | controladora MIDI | velocidade e previsibilidade | foco |
| P4 Operador ocasional | igreja, escola, teatro, evento | roteiro simples, sem susto | se beneficia |
| P3 Técnico de mapeamento | palco, fachada, várias saídas | alinhamento preciso e salvo | depois |

## 3. Referência e alternativas
**Resolume.** [F] Avenue (EUR 299) e Arena (EUR 799), por computador ([produto](https://resolume.com/software/avenue-arena)). Projection mapping, edge blending, DMX e SMPTE são só da Arena ([diferenças](https://resolume.com/support/en/avenue-arena-difference)). NDI, Spout, Syphon, MIDI, OSC e efeitos VST estão nas duas ([produto](https://resolume.com/software/avenue-arena)). Mínimo: Windows 10 ou macOS 13.4 com 8 GB ([especificações](https://resolume.com/software/specs)).

**Projetos abertos** (dados dos próprios repositórios, nada foi testado):
| Projeto | Licença | O que declara | Limite declarado ou observado |
|---|---|---|---|
| [OpenLuz](https://github.com/felipespencer/openluz) | GPL-3.0 | grade de clipes, mistura, várias saídas, laser, APC40 | beta; ver seção 0 |
| [Phosphor](https://github.com/gworkshopapps/phosphor) | GPL-3.0+ | camadas, ISF, MIDI/OSC, mapeamento, NDI, Art-Net | Linux em prévia |
| [openVJ](https://github.com/openwave-studio/openvj) | GPL-3.0+ | clipes, camadas, DXV/HAP, importa `.avc` | versão 0.2.0; Windows não testado |
| [vimix](https://github.com/brunoherbelin/vimix) | GPL-3.0 | mixer de vídeo ao vivo | Windows experimental (segundo o CTO) |
| [MapMap](https://github.com/mapmapteam/mapmap) | GPL-3.0 | projection mapping | não é mixer de clipes |

[S] Construir do zero só se justifica com um diferencial claro. O proposto: confiabilidade ao vivo, facilidade para iniciantes e pt-BR. Precisa ser validado com VJs.

## 4. Requisitos funcionais
Prioridade: **M** = MVP obrigatório · **D** = desejável no MVP, o primeiro a sair se apertar · **F2/F3** = fases seguintes.

| ID | Requisito | Critério de aceite | Prior. |
|---|---|---|---|
| RF01 | Importar vídeo (HAP, H.264) e imagem (PNG, JPEG) arrastando | arquivos entram na grade; formato não suportado é recusado com o motivo | M |
| RF02 | Grade de clipes por camada e coluna, com bancos | 4 camadas; 1 clipe no ar por camada; trocar de banco não interrompe o que toca | M |
| RF03 | Disparar clipe e coluna, com pré-visualização | o próximo clipe é visto só pelo operador antes de ir ao ar | M |
| RF04 | Mistura por camada | opacidade, transição e ao menos 4 modos de mescla | M |
| RF05 | Efeitos básicos por shader | até 2 efeitos por camada, ligáveis com o clipe no ar; lista inicial definida antes do desenvolvimento | M |
| RF06 | Controle de reprodução | velocidade, loop e reinício por clipe | M |
| RF07 | Tap tempo e BPM | tocar o tempo ajusta o BPM usado nos parâmetros sincronizados | M |
| RF08 | Reação ao áudio de entrada (FFT) | um parâmetro segue graves, médios ou agudos | D |
| RF09 | Teclado completo | todo o fluxo ao vivo sem mouse; atalhos remapeáveis e listados na tela | M |
| RF10 | MIDI com "aprender" | mapear em até 3 ações; avisa conflito; reconecta sem remapear; fader não dá salto de valor | M |
| RF11 | Uma saída em tela cheia | tela escolhida pelo nome, com botão "identificar" e padrão de teste | M |
| RF12 | Ajuste de 4 cantos | mouse e setas; travar e salvar predefinição separada do projeto | M |
| RF13 | Pânico | apagão (blackout), congelar e limpar efeitos com 1 tecla, sempre visíveis | M |
| RF14 | Modo Show | apagar, substituir e fechar ficam bloqueados ou pedem confirmação | M |
| RF15 | Salvar e reabrir projeto | restaura grade, mapeamentos e controles; arquivo ausente fica marcado e pode ser religado | M |
| RF16 | Checagem do show | relatório de arquivos, saída, controladora e desempenho | D |
| RF17 | Retomada após queda | reabre e restaura estado e saída em até 15 s; perde no máximo 30 s de edições | M |
| RF18 | Projeto de exemplo | pessoa nova leva um clipe ao projetor em até 5 min sem ajuda (4 de 5 no teste) | M |

## 5. Requisitos não funcionais [S]
**Hardware de referência proposto:** Windows com CPU de 6 núcleos, GPU classe RTX 4060, 16 GB e SSD NVMe; Mac Apple Silicon classe M2 Pro, 16 GB.

| ID | Tema | Meta de aceite |
|---|---|---|
| RNF01 | Desempenho | 1080p a 60 FPS com 4 camadas HAP e 2 efeitos cada; menos de 0,1% de quadros perdidos em 30 min |
| RNF02 | Latência | clipe pré-carregado, MIDI e áudio: 95% das respostas em até 50 ms (MIDI em até 35 ms) |
| RNF03 | Estabilidade | 8 h sem travar; memória cresce no máximo 5% após aquecer |
| RNF04 | Nunca preto por erro | arquivo ausente ou corrompido, ou efeito inválido, mantém o último quadro ou as outras camadas |
| RNF05 | Saída limpa | nenhum diálogo, aviso ou cursor na tela do público |
| RNF06 | Projetor desconectado | a saída não pula para a tela do operador; volta em até 5 s ao reconectar |
| RNF07 | Plataformas | Windows 10/11 e macOS Apple Silicon; Linux compilado nos testes automáticos, sem suporte oficial |
| RNF08 | Uso no escuro | tema escuro; texto com contraste ≥ 4,5:1 e ícones ≥ 3:1; alvos ≥ 44×44 px; cor nunca é o único sinal |
| RNF09 | Acessibilidade | interface de 100% a 200% sem cortar controles em 1366×768; sem piscar mais de 3 vezes por segundo |
| RNF10 | Idiomas | pt-BR e inglês |
| RNF11 | Mídia segura | decodificação isolada, sem privilégios, só arquivos locais; falha crítica de dependência corrigida em até 7 dias |
| RNF12 | Projetos de terceiros | arquivo validado; sem acesso a caminhos ou endereços externos sem confirmação |
| RNF13 | Privacidade | funciona sem internet; sem telemetria sem consentimento |
| RNF14 | Distribuição | instaladores assinados, hashes publicados, lista de dependências e licenças |

A queda do programa pode apagar a tela durante a retomada. Não prometer o contrário sem prova técnica.

## 6. Funcionalidades por fase [S]
| Fase | Entra | Condição para avançar |
|---|---|---|
| 0. Validação | decisões da seção 8; protótipo de desempenho (descartável, só com autorização futura); teste do fluxo com VJs | stack sustenta RNF01 |
| 1. MVP | RF01 a RF18; RNF01 a RNF14 | RNF04 a RNF06 e RF17 aprovados em testes de falha |
| 2 | OSC, Spout/Syphon, várias saídas, máscaras e malha, câmera e captura, importação ISF, Linux oficial | uso real do MVP sem falha grave |
| 3 | NDI como módulo separado, Art-Net/sACN, fusão de bordas, timecode, plugins, 4K | revisão jurídica e de segurança |

**Fora do plano atual:** laser (risco de lesão ocular), compatibilidade com DXV e projetos do Resolume, VST, editor nodal, áudio dos clipes, web e celular.

**Ajustes do CPO entre as contribuições:** OSC foi para a fase 2 (o CTO o punha no MVP; o CXO, depois). RF08 e RF16 ficaram como desejáveis.

## 7. Arquitetura, licenças e riscos
**Arquitetura proposta [S]:** motor de vídeo na placa gráfica, separado da interface; decodificação em processo próprio; controles num único canal. Stack recomendada pelo CTO: Rust + wgpu + FFmpeg (versão LGPL), a validar. Alternativa: C++ com Qt 6. Detalhes em `contrib-cto.md`.

**Licenças [F/S]:** HAP, Spout e Syphon podem ser distribuídos com os avisos devidos; o NDI é proprietário e deve ficar fora do núcleo; H.264 e H.265 envolvem patentes, então usar o decodificador do sistema. Isto não é parecer jurídico. Fontes em `contrib-ciso.md`.

| Risco | Nível | Mitigação |
|---|---|---|
| Conflito de nome e de autoria com o OpenLuz | Alto | decidir a relação antes de qualquer código |
| Contaminação por código ou material da Resolume | Alto | sala limpa: não usar material descompilado nem capturas como base |
| Falha ou tela preta ao vivo | Alto | RNF04 a RNF06 como condição de lançamento |
| Vídeo não sustenta 60 FPS | Alto | protótipo antes de fechar a stack |
| Mídia ou plugin malicioso | Alto | RNF11 e RNF12; plugins só na fase 3 |
| Escopo "igual ao Resolume" | Alto | foco em P1 e P2 |
| Patentes e SDKs proprietários | Médio | advogado antes de distribuir |
| Sem pesquisa com usuários | Médio | testar com 5 VJs |
| Falta de equipamento e de experiência em vídeo em tempo real | Médio | protótipos curtos; compras só com aprovação |

## 8. Decisões em aberto para o fundador
| # | Decisão | Recomendação |
|---|---|---|
| 1 | Qual a relação com Felipe Spencer e o OpenLuz? | responder primeiro. Se não houver relação, avaliar contribuir com o autor antes de criar um concorrente; nenhum contato sem sua aprovação |
| 2 | Nome | escolher outro, ou pedir busca formal de marca antes de anunciar |
| 3 | Licença | GPL-3.0 se partir de código GPL; Apache-2.0 ou MPL-2.0 se for do zero. Para projeto próprio do zero, o CPO sugere MPL-2.0 |
| 4 | Público e mapeamento do MVP | iniciante e VJ de clube; 1 saída com 4 cantos |
| 5 | Plataformas | Windows e macOS; só Windows se for preciso reduzir esforço |
| 6 | NDI, DMX e laser no MVP | não |
| 7 | Verba para advogado, certificados de assinatura e equipamento | nada gasto; cada item exige aprovação |
| 8 | Titular do projeto e da marca; até quando o repositório fica privado | definir antes da primeira publicação |
| 9 | Convidar VJs para testar | autorizar, sem pagamento por ora |

## 9. Quem participou
| Quem | Contribuição | Arquivo |
|---|---|---|
| CPO | consolidação, visão, prioridades, pesquisa de alternativas | este e `pesquisa-cpo.md` |
| CTO | viabilidade, arquitetura, plataformas, metas técnicas | `contrib-cto.md` |
| CXO | perfis, fluxos, usabilidade ao vivo | `contrib-cxo.md` |
| CISO | licenças, propriedade intelectual, nome, segurança | `contrib-ciso.md` |

Todos responderam. A reunião foi feita por mensagens, sem encontro simultâneo.

**Não verificado:** bases de marca, licença de uso do software Resolume, custos de patentes, funcionamento real dos projetos abertos. O repositório privado OpenScrep/OpenLume foi informado pelo CTO; o CPO não conferiu nem publicou nada nele.
