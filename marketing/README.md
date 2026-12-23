# Divulgação de releases: como a automação preenche

| Arquivo | Uso |
|---|---|
| `release-notes.md` | corpo da página da release |
| `anuncio.md` | textos de anúncio (curto e longo), guardados como rascunho |
| `roteiro-video.md` | roteiro guardado; a release não gera vídeo de divulgação |

## Marcadores
| Marcador | Conteúdo | Se faltar |
|---|---|---|
| `{{version}}` | ex.: `0.1.0`, sem `v`, igual à tag e ao `Cargo.toml` | falhar |
| `{{date}}` | `AAAA-MM-DD` | falhar |
| `{{changes}}` | lista `- item` em linguagem simples, só do que mudou e existe no app | usar `- Manutenção interna, sem mudanças visíveis.` somente se for verdade |

## Regras
1. Falhar se sobrar qualquer `{{...}}` sem preencher.
2. Nada é publicado fora do repositório. Anúncio ou vídeo externo exige aprovação do fundador (via CEO).
3. Não anunciar funcionalidade planejada, plataforma não testada, desempenho, usuários, métricas ou depoimentos.
4. Não usar marca, nome, artes ou capturas da Resolume nem de terceiros.
5. O que foi testado em cada sistema é escrito nas notas pela própria release.
6. Nome "OpenLume" é provisório. A licença ainda não foi escolhida: decidir antes de publicar. Enquanto o repositório for privado e sem licença, não descrever o projeto como de código aberto ou software livre.
7. Revisar o "Estado do projeto" e as cenas quando o app ganhar funções reais.
8. A release não distribui o ffmpeg: o usuário o instala. Não escrever que ele vem no pacote.
