# OpenLume: contribuição de Experiência (CXO)

Data: 23/12/2026. Fase: requisitos e plano de funcionalidades, sem código.

**Como ler:** **[FATO]** = visto em fonte pública, com link. **[SUPOSIÇÃO]** = hipótese ou proposta nossa, ainda não validada. Não houve entrevistas nem temos dados de usuários. Todos os perfis, números e metas abaixo são propostas.

## 0. Referência pesquisada
- [FATO] O Resolume organiza o show em composição, decks, camadas, grupos (só Arena) e clipes; só um clipe por camada toca por vez, e trocar de deck não interrompe a reprodução. [Vocabulário](https://resolume.com/support/en/vocabulary), [Decks](https://resolume.com/support/en/decks)
- [FATO] Aceita controle por teclado, MIDI e OSC; DMX de entrada só no Arena. Atalhos são atribuídos num modo de mapeamento. [Atalhos](https://resolume.com/support/en/keyboard-shortcuts), [MIDI](https://resolume.com/support/en/midi-shortcuts)
- [FATO] A "Advanced Output" envia partes da composição a várias saídas, com ajuste para mapeamento; há padrão de teste e fusão de bordas (edge blending, só Arena). [Advanced Output](https://resolume.com/support/en/advanced-output), [Edge Blending](https://resolume.com/support/en/edge-blending)
- [FATO] As telas precisam ser configuradas antes no sistema operacional. [Configurar saída](https://resolume.com/support/en/output-setup)
- [FATO] Arquivos movidos aparecem marcados em vermelho e podem ser reconectados. [Media Manager](https://resolume.com/support/en/media-manager)
- [FATO] Disparo de clipe e mudanças vindas de MIDI/OSC não podem ser desfeitos. [Undo](https://resolume.com/support/en/undo)
- [FATO] Há páginas oficiais de problemas de saída com [dock DisplayLink](https://resolume.com/support/en/no-output-with-docking-station) (saída preta) e com [utilitários de áudio](https://resolume.com/support/en/freeze-when-enabling-output) (travamento ao ligar a saída).

## 1. Perfis de usuário e cenários [SUPOSIÇÃO]
| Perfil | Contexto | Precisa de | Dor provável |
|---|---|---|---|
| P1 VJ iniciante | festa pequena, notebook + 1 projetor | tocar no primeiro dia | configurar saída, jargão |
| P2 VJ experiente | clube ou festival, controladora MIDI | velocidade, previsibilidade | migrar hábitos, latência |
| P3 Técnico de vídeo ou mapeamento | palco, fachada, várias saídas | alinhar com precisão e salvar | ajuste perdido ao trocar cabo |
| P4 Operador ocasional | igreja, evento, escola, teatro | roteiro simples, sem susto | erro na frente do público |

Proposta de foco no MVP: **P1 e P2** (P4 se beneficia). P3 com várias saídas e fusão de bordas fica para depois.

Cenários: C1 montar um set em casa. C2 chegar ao local e ligar num projetor desconhecido em poucos minutos. C3 improvisar por 2 h em ambiente escuro. C4 alinhar 2 ou 3 superfícies. C5 cabo HDMI solto, arquivo ausente ou app fechado no meio do show.

## 2. Fluxos principais [SUPOSIÇÃO]
### F1. Preparar o show
1. Novo projeto com resolução sugerida pela saída detectada. 2. Arrastar mídias. 3. App avisa formato pesado ou não suportado. 4. Organizar em camadas e bancos. 5. Mapear controles. 6. "Checagem do show": arquivos, saídas, controladora, desempenho. 7. Salvar ou empacotar projeto com as mídias.

### F2. Tocar ao vivo
1. Abrir em **modo Show** (edição destrutiva bloqueada). 2. Pré-visualizar o próximo clipe. 3. Disparar clipe ou coluna. 4. Ajustar intensidade, mistura, efeitos, velocidade e BPM. 5. Usar **blackout** ou **congelar** quando quiser. 6. Ver sempre: o que está no ar, saída ligada, fps e alertas.

### F3. Mapear a saída
1. Escolher a tela pelo nome, com botão "identificar". 2. Ligar padrão de teste. 3. Ajustar 4 cantos com mouse e setas. 4. Recortar e posicionar superfícies. 5. Travar e salvar como predefinição, independente do projeto.

### F4. Recuperar de falha
```mermaid
flowchart TD
  A[Falha] --> B{Tipo}
  B -->|Arquivo ausente ou clipe com erro| C[Mantém o que está no ar e marca o clipe]
  B -->|Projetor desconectado| D[Aviso ao operador; volta sozinho à mesma saída]
  B -->|Controladora desconectada| E[Mantém estado; reconecta sem remapear]
  B -->|App encerrado| F[Reabre e restaura projeto, mapeamento e o que tocava]
  C --> G[Show continua]
  D --> G
  E --> G
  F --> G
```

## 3. Requisitos de usabilidade para operar ao vivo
Metas numéricas são propostas, a calibrar com protótipo e hardware de referência (a definir com CTO/QA).

| ID | Requisito | Critério verificável (aceite) | Fase |
|---|---|---|---|
| U01 | Tema escuro por padrão | nenhuma janela, diálogo ou seletor de arquivo próprio do app abre com fundo claro em modo Show | MVP |
| U02 | Legibilidade no escuro | texto ≥ 4,5:1; bordas, ícones e estados ≥ 3:1 ([texto](https://w3.org/WAI/WCAG22/Understanding/contrast-minimum.html), [não texto](https://w3.org/WAI/WCAG22/Understanding/non-text-contrast)) | MVP |
| U03 | Cor nunca é o único sinal | no ar, na fila e com erro distinguíveis em captura em tons de cinza | MVP |
| U04 | Alvos grandes | alvos de ao vivo ≥ 44×44 px a 100% (acima do mínimo de 24 px da [WCAG 2.2](https://w3.org/WAI/standards-guidelines/wcag/new-in-22/)) | MVP |
| U05 | Escala da interface | 100% a 200% sem cortar controles de ao vivo em 1366×768 (rolagem permitida) | MVP |
| U06 | Teclado completo | F2 inteiro executável sem mouse; foco sempre visível; atalhos remapeáveis e com lista na tela | MVP |
| U07 | Pânico | blackout, congelar e "limpar efeitos" com 1 tecla ou botão, visíveis em qualquer tela do app | MVP |
| U08 | Controladora MIDI | "aprender": mapear um controle em até 3 ações; aviso de conflito; monitor de entrada; reconexão sem remapear | MVP |
| U09 | Sem salto de valor | fader físico divergente não faz o parâmetro pular (modo "pegar") | MVP |
| U10 | Resposta ao disparo | do comando à mudança na saída ≤ 50 ms no hardware de referência, com mídia recomendada | MVP |
| U11 | Nunca preto por erro | injetar arquivo ausente, corrompido, codec ou efeito inválido: a saída mantém o último quadro válido ou as demais camadas. Preto só por comando | MVP |
| U12 | Erros só para o operador | 0 diálogos, avisos ou cursor na saída do público; nenhum alerta bloqueia os controles em modo Show | MVP |
| U13 | Saída desconectada | janela de saída não salta para a tela do operador; ao reconectar, volta com o mesmo mapeamento em ≤ 5 s | MVP |
| U14 | Retomada após queda | encerrar o processo à força: reabre e restaura saída e estado em ≤ 15 s; perde no máximo 30 s de edições. Durante a queda a tela pode apagar: não prometer o contrário sem prova técnica | MVP |
| U15 | Proteção contra acidente | em modo Show, apagar, substituir e fechar exigem confirmação ou estão bloqueados | MVP |
| U16 | Primeiro uso | pessoa nova põe um clipe de exemplo no projetor em ≤ 5 min sem ajuda (teste com 5 pessoas, quando houver; meta 4 de 5) | MVP |
| U17 | Flashes | interface nunca pisca mais de 3 vezes por segundo ([WCAG 2.3.1](https://w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)) | MVP |
| U18 | Idiomas | pt-BR e inglês; textos fora do código | MVP |
| U19 | Leitor de tela | preparação (F1) navegável com nomes acessíveis | Depois |
| U20 | Limitador de flashes na saída | opcional, desligado por padrão, com aviso de fotossensibilidade | Depois |

## 4. MVP x depois [SUPOSIÇÃO, decisão final do CPO]
| Fluxo | Precisa no MVP | Pode esperar |
|---|---|---|
| F1 | arrastar mídia, imagem e vídeo, grade camadas × colunas, bancos, salvar, reconectar ausentes, checagem do show, projeto de exemplo | gerador de formatos otimizados, biblioteca com busca avançada |
| F2 | modo Show, pré-visualização, disparo, intensidade e mistura, poucos efeitos, tap tempo, pânico, indicadores | piloto automático, sincronia externa, timeline, editor de efeitos |
| Controle | teclado e MIDI com aprender | OSC, DMX, controle remoto, perfis prontos por controladora, retorno de LEDs |
| F3 | 1 saída externa em tela cheia, padrão de teste, 4 cantos, alguns recortes, predefinição | várias saídas, fusão de bordas, máscaras livres, malha curva, LED/DMX |
| F4 | U11 a U15 | máquina reserva sincronizada |

Se o CPO puser mapeamento avançado no MVP, o risco de prazo e de complexidade sobe bastante.

## 5. Identidade própria
Nome, marca, ícones, paleta, textos e layout devem ser criados do zero. Usar conceitos comuns do domínio (camadas, clipes, mistura) não exige imitar a disposição dos painéis. Não usar capturas do Resolume como base de wireframe. Parecer jurídico sobre o nome "OpenLume" (marcas existentes) **não foi feito**.

## 6. Riscos de experiência
| Risco | Efeito | Mitigação |
|---|---|---|
| Tela preta ou travamento ao vivo | perda de confiança imediata | U11 a U14 como portão de lançamento; testes de falha e de longa duração |
| Diferenças entre Windows, macOS e Linux em telas | saída vai para a tela errada | menos plataformas no início; matriz de teste |
| Vídeo pesado engasga | parece app ruim | aviso na importação, formato recomendado, medidor de fps |
| Escopo "igual ao Resolume" | MVP não sai | foco em P1/P2 |
| Controladoras variadas | suporte sem fim | MIDI genérico primeiro |
| Quem migra estranha | baixa adoção | guia de conceitos e atalhos configuráveis |
| Sem pesquisa real | decisões em hipótese | testar protótipo com 5 VJs antes de fechar o layout |

## 7. Decisões em aberto para o fundador
1. **Público do MVP:** iniciante e VJ de clube (recomendado) ou mapeamento profissional?
2. **Plataforma inicial:** recomendo escolher uma ou duas; qual depende do público e do parecer do CTO.
3. **Mapeamento no MVP:** 1 saída com 4 cantos (recomendado) ou várias saídas?
4. **Áudio dos vídeos:** tocar no MVP ou só imagem (recomendado)?
5. **Testes com VJs:** autoriza convidar pessoas para testar protótipo? Se houver pagamento, precisa de aprovação.
6. **Licença e nome:** definir licença open source e verificar a marca antes de anúncio público.

## Não verificado
Manuais lidos em parte (trechos iniciais); o comportamento do Resolume em queda ou desconexão não foi testado; alternativas open source existentes não foram avaliadas a fundo.
