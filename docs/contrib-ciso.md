# OpenLume: licenças, propriedade intelectual e segurança (contribuição do CISO)

**Data:** 23/12/2026 · **Fase:** requisitos e plano. Nenhum código escrito.
**Aviso:** não é parecer jurídico. **[FATO]** = lido em fonte pública (link). **[SUPOSIÇÃO]** = minha avaliação ou conhecimento não conferido hoje. **[ADVOGADO]** = precisa de advogado antes de decidir ou lançar.

**Links de referência não abertos hoje** (citados de conhecimento prévio, conferir antes de usar): textos das licenças, lista da GNU, Lei 9.610, Diretiva 2009/24, LGPD, busca do INPI, libftdi e termos da FTDI.

## 0. Achado que muda a discussão: o projeto já existe
- **[FATO]** O repositório [felipespencer/openlume](https://github.com/felipespencer/openlume) foi **renomeado para [OpenLuz](https://github.com/felipespencer/openluz)**. Autor: Felipe Spencer. GPL-3.0, criado em 15/10/2026, atualizado hoje. Há 57 releases; a mais recente é `v0.3.0-beta.24` (instalador Windows de 276 MB). O ramo ativo é `efeitos-resolume`; o `main` ainda mostra o nome antigo.
- **Não sei** qual é a relação da CarlosTech ou do fundador com esse autor. **É a primeira pergunta a responder.**
  - Se for parceiro ou o próprio fundador: precisamos de acordo escrito sobre titularidade, marca e contribuições **[ADVOGADO]**.
  - Se for terceiro: podemos usar o código só sob GPL-3.0 (derivado continua GPL-3.0), e não devemos usar o nome OpenLume/OpenLuz.

## 1. Licença open source

| Licença | O que permite | Patentes | Efeito para o OpenLume |
|---|---|---|---|
| MIT | Quase tudo, inclusive fechar o código | Sem concessão expressa | Máxima adoção; não combina com FFmpeg GPL nem com o código do OpenLuz |
| Apache-2.0 | Igual à MIT, com avisos | Concessão expressa | Melhor opção permissiva; mesma limitação acima |
| MPL-2.0 | Copyleft por arquivo | Concessão expressa | Meio-termo; núcleo aberto e módulos fechados possíveis |
| GPL-3.0 | Derivados distribuídos ficam GPL | Concessão expressa | Combina com FFmpeg GPL/x264 e OpenLuz; atrito com SDKs proprietários (NDI, FTDI) |

Textos: [MIT](https://opensource.org/license/mit), [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0), [MPL-2.0](https://www.mozilla.org/MPL/2.0/), [GPL-3.0](https://www.gnu.org/licenses/gpl-3.0.html), [lista de compatibilidade da GNU](https://www.gnu.org/licenses/license-list.html).

- **A dependência manda na licença.** Com FFmpeg compilado com `--enable-gpl`, o conjunto vira GPL ([FFmpeg Legal](https://ffmpeg.org/legal.html)). Binário com `--enable-nonfree` **não pode ser distribuído**.
- O modelo de recorte de fundo RVM, embutido no OpenLuz, é GPL-3.0 (arquivo de licença no repositório). Os demais modelos conferidos são Apache-2.0 ou MIT. **Não** conferi a origem dos dados de treino.
- **Recomendação:** se partirmos do OpenLuz, **GPL-3.0**. Se for código 100% novo e quisermos produtos fechados depois, **Apache-2.0** ou **MPL-2.0**, com FFmpeg só LGPL. Definir também como aceitar contribuições: DCO (declaração de autoria em cada envio) é mais simples; CLA (contrato de cessão/licença) permite relicenciar **[ADVOGADO]**.

## 2. Codecs, bibliotecas e hardware: o que dá para distribuir

| Item | Situação | Pode ir no instalador? |
|---|---|---|
| FFmpeg | **[FATO]** LGPL 2.1+, partes GPL ([legal](https://ffmpeg.org/legal.html)) | Sim. LGPL: ligação dinâmica, publicar o fonte exato, avisos. GPL (x264): app GPL |
| GStreamer | **[FATO]** núcleo LGPL; plugins "ugly"/parte dos "bad" têm risco de licença ou patente ([guia](https://gstreamer.freedesktop.org/documentation/frequently-asked-questions/licensing.html)) | Sim, escolhendo plugin por plugin |
| H.264 (AVC) | **[FATO]** licença de patente da [Via LA](https://www.via-la.com/licensing-programs/avc-h-264/); há faixa inicial sem cobrança (a página mostra US$ 0 até 100 mil unidades) | Preferir decodificador do sistema/placa. **[ADVOGADO]**: open source não elimina patente |
| H.265 (HEVC) | **[FATO]** pool da [Access Advance](https://accessadvance.com/licensing-programs/vcl-advance/); há mais de um detentor no mercado | **Não embutir** codificador/decodificador por software; só o do sistema/placa **[SUPOSIÇÃO de menor risco]** |
| HAP | **[FATO]** BSD-2 ([Vidvox/hap](https://github.com/Vidvox/hap)) | Sim. **Codec recomendado** para performance |
| ProRes | **[FATO]** Apple só reconhece [produtos autorizados](https://support.apple.com/en-us/118584) e cita o FFmpeg como implementação não autorizada | Só importar (ler); não anunciar suporte "Apple ProRes"; exportar exige avaliação **[ADVOGADO]** |
| DXV (codec da Resolume) | **[SUPOSIÇÃO]** formato proprietário; o FFmpeg tem leitura e gravação parcial | Opcional, só importação **[ADVOGADO]** |
| NDI | **[FATO]** [SDK proprietário](https://downloads.ndi.tv/SDK/NDI_SDK/NDI%20SDK%20License%20Agreement.pdf): só distribuir arquivos que a documentação liberar, usar a versão mais recente, regras de marca, término com 30 dias, lei sueca | **Não embutir** no núcleo GPL. Plugin separado, com o usuário instalando o runtime (modelo do [DistroAV](https://github.com/DistroAV/DistroAV)). Compatibilidade com GPL **[ADVOGADO]** |
| Spout (Windows) | **[FATO]** BSD-2 ([Spout2](https://github.com/leadedge/Spout2)) | Sim, com aviso |
| Syphon (macOS) | **[FATO]** licença própria de redistribuição livre, estilo BSD ([repositório](https://github.com/Syphon/Syphon-Framework)) | Sim, com aviso |
| Art-Net | **[FATO]** uso sem royalties, mas exige **OEM Code** e o crédito "Art-Net™ Designed by and Copyright Artistic Licence Engineering Ltd" ([site](https://art-net.org.uk/)) | Sim. Pedir o OEM Code (há opção gratuita; não pedi) |
| sACN (E1.31) | **[FATO]** biblioteca [ETCLabs/sACN](https://github.com/ETCLabs/sACN) Apache-2.0 | Sim |
| USB-DMX (FTDI D2XX) | **[FATO]** [driver proprietário](https://ftdichip.com/?p=3536), atrelado a chip FTDI original | Não embutir; usar driver do sistema ou [libftdi](https://www.intra2net.com/en/developer/libftdi/) **[SUPOSIÇÃO: conferir licença]** |
| OLA | **[FATO]** partes LGPL 2.1 e outras licenças por componente ([repositório](https://github.com/OpenLightingProject/ola)) | Opcional, como serviço separado |
| FFGL | **[FATO]** BSD-3 ([resolume/ffgl](https://github.com/resolume/ffgl)) | Sim |
| ISF | **[FATO]** especificação e [arquivos oficiais](https://github.com/Vidvox/ISF-Files) MIT ([spec](https://github.com/mrRay/ISF_Spec)) | Sim. Shaders de terceiros têm licença própria |

## 3. Propriedade intelectual em relação à Resolume

**Permitido em princípio [SUPOSIÇÃO, confirmar com ADVOGADO]:** ideias e funções (camadas, grade de clipes, mapeamento, BPM), protocolos abertos, FFGL e ISF. No Brasil, direito autoral não protege ideias nem procedimentos ([Lei 9.610, art. 8º](https://www.planalto.gov.br/ccivil_03/leis/l9610.htm); software segue a [Lei 9.609](https://planalto.gov.br/ccivil_03/leis/L9609.htm)). Na UE (a Resolume é holandesa), observar e testar o programa é permitido e descompilar só para interoperabilidade, sem usar para criar programa substancialmente similar ([Diretiva 2009/24, arts. 5 e 6](https://eur-lex.europa.eu/eli/dir/2009/24/oj)).

**Proibir no projeto:**
- Copiar código, shaders, ícones, textos de ajuda, presets, mídia ou capturas de tela da Resolume.
- Descompilar ou extrair conteúdo do `Arena.exe`.
- Imitar a interface a ponto de confundir (mesma disposição, cores, nomes e ícones em conjunto).
- Usar "Resolume", "Arena", "Avenue", "Wire" ou "DXV" no nome, logo, domínio ou publicidade. Citar "alternativa ao Resolume" só de forma descritiva, com aviso de não afiliação **[ADVOGADO]** (publicidade comparativa).

**Formatos de arquivo:** importar composições/presets da Resolume feitos pelo próprio usuário é defensável como interoperabilidade, usando arquivos de exemplo do usuário, não material distribuído pela Resolume **[ADVOGADO]**. Não encontrei a licença de uso (EULA) do software Resolume; precisa ser lida antes (está no instalador).

**Risco alto no OpenLuz [FATO, lido nas notas do repositório]:**
- `ROADMAP.md` e `referencia-resolume/CATALOGO.md` registram leitura de shaders em texto dentro do `Arena.exe`, "dois trechos decompilados com o Ghidra", cópia do catálogo de menus e efeitos "para copiar" e mapa MIDI lido dos arquivos da Resolume.
- `referencia-laseros/` registra análise descompilada das DLLs do LaserOS (outro fabricante).
- As notas dizem que nenhum código descompilado entra no projeto. **Não verifiquei** se isso é verdade.
- **Requisito:** não aproveitar esse código antes de revisão jurídica e de origem. Alternativa segura: **sala limpa** (quem escreve o código não vê material descompilado; parte de documentação pública e observação).

**Nome "OpenLume" (checagem preliminar):**
- **[FATO]** [openlume.com](https://openlume.com) é um serviço comercial ativo de aulas em vídeo com IA ("© 2026 OpenLume").
- **[FATO]** O projeto open source do mesmo ramo trocou OpenLume por OpenLuz. O motivo não sei.
- **Não verificado:** INPI, USPTO, EUIPO/WIPO, domínios e lojas. Uma busca na web não achou registro, o que **não** prova que esteja livre.
- **Avaliação:** risco **médio a alto**; não adotar "OpenLume" sem busca formal nas classes Nice 9 (software) e 42 (serviços de software) no [INPI](https://busca.inpi.gov.br/pePI/) **[ADVOGADO]**. "OpenLuz": busca rápida não achou conflito, mas é o nome de projeto de outra pessoa.

## 4. Segurança

| # | Risco | Gravidade | Requisito para o plano |
|---|---|---|---|
| S1 | Arquivo de mídia malicioso executa código (ex.: [PixelSmash, CVE-2026-8461](https://jfrog.com/blog/pixelsmash-critical-ffmpeg-vulnerability-turns-media-files-into-weapons/), corrigido no FFmpeg 8.1.2) | Alta | Decodificar em processo isolado sem privilégios; só codecs necessários; restringir protocolos do FFmpeg (só arquivo local); atualizar em até 7 dias falha crítica; inventário de dependências (SBOM) e varredura na CI; testes com arquivos corrompidos |
| S2 | Plugin FFGL é código nativo com acesso total ao computador | Alta | Nada carregado automaticamente de pastas de projeto; lista de plugins confiáveis com aviso; processo separado quando possível; queda de plugin não derruba o show |
| S3 | Shader ISF trava a placa de vídeo | Média | Limite de tempo/complexidade, recuperação automática, saída preta de segurança |
| S4 | Controle pela rede (OSC, Art-Net, sACN, HTTP, celular) não autentica ou é mal protegido | Alta | Desligado por padrão; escutar só em 127.0.0.1 até o usuário escolher a rede; OSC/DMX só em rede isolada de show, com lista de IPs; HTTP com token forte, validação de origem e limite de tentativas; sem exposição à internet por padrão |
| S5 | Arquivo de projeto de terceiro lê/sobrescreve arquivos ou abre URLs | Alta | Tratar como não confiável: esquema validado, caminhos restritos, sem URL remota sem confirmação |
| S6 | **Laser** pode causar lesão ocular permanente | **Crítica (física)** | Saída sempre desligada ao abrir; armar manualmente; parada de emergência; apagar se o programa travar ou perder rede; zona segura obrigatória; aviso de que não substitui interlock de hardware nem operador habilitado. Avaliar não incluir laser na versão 1 |
| S7 | Estrobo e flashes (epilepsia fotossensível) | Média | Aviso e limitador opcional de frequência |
| S8 | Atualização ou instalador adulterado | Alta | Instaladores assinados, hashes publicados, atualização verificada, 2FA e proteção de ramo no repositório, releases só pela CI |
| S9 | Recursos de IA e captura (câmera, tela, chaves de API) e LGPD | Média | Tudo local por padrão; sem telemetria sem consentimento; envio a IA externa opcional e informado; chaves cifradas pelo sistema; logs sem dados pessoais; aviso de privacidade; consentimento de quem aparece na câmera. Base: [LGPD](https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm) |

**Observado no OpenLuz (leitura rápida e parcial do ramo `efeitos-resolume`, sem executar; não é auditoria):**
- Bons pontos: janelas principais com isolamento (`sandbox`, `contextIsolation`, sem Node); servidor do celular com chave temporária; conector para IAs desligado por padrão.
- Pontos a tratar:
  - Electron 33, **sem suporte desde 28/04/2025** ([calendário](https://releases.electronjs.org/schedule)).
  - O conector para IAs permite "acesso pela internet" por túnel e baixa o `cloudflared` na versão "latest"; não vi verificação de integridade no trecho lido.
  - O processo principal expõe leitura de qualquer caminho de arquivo à interface (`media:read`): uma falha na interface viraria leitura de arquivos do usuário.
  - A chave do servidor do celular tem 8 caracteres hexadecimais; não vi limite de tentativas no trecho lido.
  - Não vi configuração de assinatura de código no `package.json`, e há atualização automática (`electron-updater`).
  - O instalador inclui `ffmpeg.exe` e o código usa `libx264` (GPL): precisa publicar o fonte correspondente e os avisos. Não verifiquei a compilação nem os avisos dentro do instalador.

**Critérios mínimos antes da primeira versão pública:** modelo de ameaças escrito; SBOM com licenças; arquivo de avisos de terceiros; `SECURITY.md` com canal de reporte; revisão do CISO nos itens S1, S2, S4, S6 e S8.

## 5. Decisões em aberto para o fundador (via CEO)
1. Qual a relação com Felipe Spencer e o OpenLuz: parceria, contribuição, fork ou projeto independente?
2. Licença: **GPL-3.0** (se aproveitar o OpenLuz) ou **Apache-2.0/MPL-2.0** (se for do zero)?
3. Nome: trocar "OpenLume" ou pagar busca formal antes de decidir?
4. Verba para advogado (PI, patentes de codec, NDI, marca) antes do primeiro release público? Gasto **não** autorizado nem feito.
5. NDI como plugin opcional separado: sim ou não?
6. Laser entra na versão 1? Recomendo **não**.
7. Plataformas iniciais (define Spout/Syphon e certificados de assinatura, que têm custo).
8. Quem será o titular do projeto e da marca (CarlosTech, comunidade, fundação)?

## Não verificado
Bases de marca; EULA da Resolume; valores e condições atuais de patentes; licença do libftdi; patentes sobre técnicas de mapeamento; origem dos dados de treino dos modelos; conteúdo dos instaladores publicados. Nada foi executado, registrado, comprado nem enviado a terceiros.
