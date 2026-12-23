# Roteiro do vídeo de release (cerca de 20 s, sem áudio)

Grava o executável da própria versão, um vídeo por sistema testado. Janela do app centralizada sobre fundo liso escuro. Cartelas e legendas são texto simples.

| # | Tempo | Ação da automação | Na tela | Legenda | Conferir |
|---|---|---|---|---|---|
| 1 | 0–3 s | cartela | `OpenLume {{version}}` e `{{date}}` | Projeto em fase inicial | marcadores preenchidos |
| 2 | 3–7 s | abrir o app | janela "OpenLume" com "Cliques: 0" | App base | janela abriu |
| 3 | 7–13 s | 3 cliques em "Clique aqui", 1 por segundo | contador 1, 2, 3 | Por enquanto: um botão contador | mostra "Cliques: 3" |
| 4 | 13–16 s | fechar a janela | janela some | (sem legenda) | processo saiu com código 0 |
| 5 | 16–20 s | cartela final | `OpenLume {{version}}` | Ainda sem funções de VJ | marcadores preenchidos |

- Se uma conferência falhar, descartar o vídeo.
- No Linux, o QA confirmou que Tab e Enter também acionam o botão; serve de alternativa ao clique.
