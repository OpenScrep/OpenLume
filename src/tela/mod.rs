//! Janela principal: estado da tela e as ações do operador.

mod areas;
pub mod avancado;
mod camadas;
mod decks;
mod menu;
mod previa;
mod projeto;
pub mod saida;
mod saidas;
pub mod tema;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, InputState, SelectAll};
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, PathPromptOptions, RenderImage, ScrollHandle,
    Subscription, Window,
};

use crate::config::Config;
use crate::motor::coluna::TrocaDeColuna;
use crate::motor::composicao::{CAMADAS, COLUNAS, Celula, listar_pasta};
use crate::motor::deck::Decks;
use crate::motor::mistura::Mescla;
use crate::motor::projeto::{Projeto, e_composicao};
use crate::motor::telas;
use crate::motor::video::{self, Erro, Info};
use camadas::{Ativo, Mistura};
use previa::Previa;
use projeto::Depois;
use saida::Quadro;

/// Tempo máximo para o primeiro quadro aparecer no modo de medição.
const ESPERA_PRIMEIRO_QUADRO: Duration = Duration::from_secs(20);
/// Maior lado da miniatura, que também serve de prévia do clipe.
const MINIATURA: (u32, u32) = (480, 270);

#[derive(Clone)]
pub struct Clipe {
    caminho: PathBuf,
    nome: String,
    /// `None` enquanto é examinado, ou se o arquivo não abriu.
    info: Option<Info>,
    miniatura: Option<Arc<RenderImage>>,
    repetir: bool,
    /// Arquivo ausente ou inválido. O clipe fica na grade.
    indisponivel: bool,
}

/// Arquivo escolhido no painel Files.
struct ArquivoNaPrevia {
    caminho: PathBuf,
    info: Option<Info>,
    miniatura: Option<Arc<RenderImage>>,
}

/// Opções vindas da linha de comando.
pub struct Partida {
    pub arquivo: Option<PathBuf>,
    pub saida: bool,
    pub medir: Option<f64>,
}

pub struct Principal {
    config: Config,
    decks: Decks<Clipe>,
    /// Pedido de carga mais recente de cada célula de cada deck.
    cargas: HashMap<(u64, Celula), u64>,
    /// Rolagem da barra de decks.
    rolagem_decks: ScrollHandle,
    ultima_carga: u64,
    /// O clipe no ar e o que está entrando, em cada camada.
    no_ar: [Option<Ativo>; CAMADAS],
    proximo: [Option<(Ativo, Instant)>; CAMADAS],
    mesclas: [Mescla; CAMADAS],
    /// Camada isolada (S).
    solo: Option<usize>,
    /// Ignore Column Trigger: o disparo de coluna não mexe na camada.
    ignora_coluna: [bool; CAMADAS],
    /// Camadas que a última coluna ainda vai limpar.
    troca: TrocaDeColuna,
    mistura: Mistura,
    selecionado: Option<Celula>,
    ocultas: [bool; CAMADAS],
    opacidades: [f32; CAMADAS],
    opacidade_composicao: f32,
    apagao: bool,
    /// Último quadro da saída e o que o monitor de saída mostra.
    quadro: Quadro,
    monitor: Quadro,
    /// Quando o monitor mudou pela última vez.
    monitor_em: Instant,
    mapa: saidas::Saidas,
    /// Imagens de vídeo que podem estar no atlas do GPUI.
    imagens: Vec<Arc<RenderImage>>,
    telas: Vec<telas::Tela>,
    aviso: Option<String>,
    numero: u64,
    /// Modo `--medir`: duração pedida e momento em que abriu.
    medicao: Option<(f64, Instant)>,
    abrir_saida_ao_tocar: bool,
    pasta: PathBuf,
    itens: Vec<(PathBuf, bool)>,
    /// Arquivo escolhido no painel Files, mostrado na prévia.
    previa_arquivo: Option<ArquivoNaPrevia>,
    previa: Previa,
    /// Arquivo da composição aberta, o texto do que está salvo e o título.
    arquivo: Option<PathBuf>,
    salvo: String,
    titulo: String,
    /// Há uma pergunta ou janela de arquivos da composição aberta.
    perguntando: bool,
    /// Há uma pergunta desenhada sobre a janela: o mouse não passa.
    bloqueada: bool,
    /// Conta os disparos de cada camada: um exame que termina depois de outro
    /// disparo nela (ou de tirá-la do ar) não entra na saída.
    disparos: [u64; CAMADAS],
    aba_camada: bool,
    ajuda_aberta: bool,
    /// Texto do painel de ajuda para o controle sob o ponteiro (pt, en).
    ajuda: Option<(&'static str, &'static str)>,
    menu_aberto: bool,
    renomeando: Option<(Celula, Entity<InputState>, Subscription)>,
    /// Deck cujo nome está no campo.
    renomeando_deck: Option<(u64, Entity<InputState>, Subscription)>,
    faders: [Entity<SliderState>; CAMADAS],
    fader_camada: Entity<SliderState>,
    fader_composicao: Entity<SliderState>,
    divisao_vertical: Entity<ResizableState>,
    divisao_paineis: Entity<ResizableState>,
    /// Muda para recriar os painéis com os tamanhos padrão.
    geracao_paineis: u32,
    _assinaturas: Vec<Subscription>,
}

fn fader(cx: &mut Context<Principal>) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(1.)
            .step(0.01)
            .default_value(1.)
    })
}

impl Principal {
    pub fn novo(partida: &Partida, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let faders = [fader(cx), fader(cx), fader(cx)];
        let fader_camada = fader(cx);
        let fader_composicao = fader(cx);
        let mut assinaturas = Vec::new();
        for (camada, estado) in faders.iter().enumerate() {
            assinaturas.push(cx.subscribe_in(
                estado,
                window,
                move |p, _, evento: &SliderEvent, window, cx| {
                    if let SliderEvent::Change(v) = evento {
                        p.opacidade_camada(camada, v.end(), window, cx);
                    }
                },
            ));
        }
        assinaturas.push(cx.subscribe_in(
            &fader_camada,
            window,
            |p, _, evento: &SliderEvent, window, cx| {
                if let SliderEvent::Change(v) = evento {
                    p.opacidade_camada(p.camada_atual(), v.end(), window, cx);
                }
            },
        ));
        assinaturas.push(
            cx.subscribe(&fader_composicao, |p, _, evento: &SliderEvent, cx| {
                if let SliderEvent::Change(v) = evento {
                    p.opacidade_composicao = v.end();
                    p.publicar(cx);
                }
            }),
        );

        let pasta = partida
            .arquivo
            .as_deref()
            .and_then(|a| std::path::absolute(a).ok())
            .and_then(|a| a.parent().map(PathBuf::from))
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        let itens = listar_pasta(&pasta);
        Self {
            config: Config::ler(),
            decks: Decks::default(),
            cargas: HashMap::new(),
            rolagem_decks: ScrollHandle::new(),
            ultima_carga: 0,
            no_ar: Default::default(),
            proximo: Default::default(),
            mesclas: Default::default(),
            solo: None,
            ignora_coluna: [false; CAMADAS],
            troca: Default::default(),
            mistura: Mistura::default(),
            selecionado: None,
            ocultas: [false; CAMADAS],
            opacidades: [1.; CAMADAS],
            opacidade_composicao: 1.,
            apagao: false,
            quadro: Quadro::default(),
            monitor: Quadro::default(),
            monitor_em: Instant::now(),
            mapa: saidas::Saidas::novo(),
            imagens: Vec::new(),
            telas: Vec::new(),
            aviso: None,
            numero: 0,
            medicao: partida.medir.map(|s| (s, Instant::now())),
            abrir_saida_ao_tocar: partida.saida,
            pasta,
            itens,
            previa_arquivo: None,
            previa: Previa::default(),
            arquivo: None,
            salvo: Projeto::default().xml(),
            titulo: "OpenLume".into(),
            perguntando: false,
            bloqueada: false,
            disparos: [0; CAMADAS],
            aba_camada: false,
            ajuda_aberta: false,
            ajuda: None,
            menu_aberto: false,
            renomeando: None,
            renomeando_deck: None,
            faders,
            fader_camada,
            fader_composicao,
            divisao_vertical: cx.new(|_| ResizableState::default()),
            divisao_paineis: cx.new(|_| ResizableState::default()),
            geracao_paineis: 0,
            _assinaturas: assinaturas,
        }
    }

    /// Texto no idioma escolhido.
    fn t<'a>(&self, pt: &'a str, en: &'a str) -> &'a str {
        if self.config.ingles { en } else { pt }
    }

    fn avisar(&mut self, erro: Erro, cx: &mut Context<Self>) {
        if self.medicao.is_some() {
            self.falhar(erro.texto(self.config.ingles), cx);
        }
        self.aviso = Some(erro.texto(self.config.ingles));
        cx.notify();
    }

    /// No modo de medição, qualquer erro encerra com código 1.
    fn falhar(&mut self, erro: String, cx: &mut Context<Self>) {
        eprintln!("Erro: {erro}");
        self.encerrar(1, cx);
    }

    /// Encerra os `ffmpeg` antes de sair com o código pedido.
    fn encerrar(&mut self, codigo: i32, _: &mut Context<Self>) {
        self.parar_tudo();
        std::process::exit(codigo);
    }

    pub fn parar_tudo(&mut self) {
        self.no_ar = Default::default();
        self.proximo = Default::default();
        self.previa = Previa::default();
    }

    /// Reabre a composição usada por último, ou abre a pedida.
    pub fn iniciar_composicao(
        &mut self,
        pedida: Option<&std::path::Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.medicao.is_some() {
            return;
        }
        if let Some(caminho) = pedida.map(PathBuf::from).or(self.config.composicao.clone()) {
            self.abrir_composicao(&caminho, window, cx);
        }
    }

    // --- Clipes ---------------------------------------------------------

    /// Célula que recebe um vídeo aberto sem destino: a selecionada, se vazia,
    /// ou a primeira vazia; com a grade cheia, substitui a selecionada.
    fn destino_livre(&self) -> Celula {
        self.selecionado
            .filter(|&c| self.decks.grade().ver(c).is_none())
            .or_else(|| self.decks.grade().vazia())
            .or(self.selecionado)
            .unwrap_or((0, 0))
    }

    /// Examina o arquivo em segundo plano e o coloca na célula. O que está no
    /// ar não muda, a não ser que `tocar` seja verdadeiro.
    pub fn carregar(
        &mut self,
        caminho: PathBuf,
        celula: Celula,
        tocar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let camada = celula.0;
        // O vídeo vai para o deck que está à vista agora.
        let deck = self.decks.atual().id;
        let carga = self.nova_carga(deck, celula);
        // A composição guarda o caminho completo.
        let caminho = std::path::absolute(&caminho).unwrap_or(caminho);
        // Na medição a miniatura não é gerada, para não pesar na conta.
        let com_miniatura = self.medicao.is_none();
        if tocar {
            self.disparos[camada] += 1;
            self.troca.largar(camada);
        }
        let pedido = self.disparos[camada];
        cx.spawn_in(window, async move |principal, cx| {
            let tarefa = cx.background_spawn(async move {
                let info = video::examinar(&caminho)?;
                let tamanho = video::caber(info.largura, info.altura, MINIATURA);
                let miniatura = com_miniatura
                    .then(|| video::miniatura(&caminho, tamanho))
                    .transpose()?
                    .and_then(|dados| imagem(tamanho, dados));
                let nome = caminho
                    .file_stem()
                    .unwrap_or(caminho.as_os_str())
                    .to_string_lossy()
                    .into_owned();
                Ok::<_, Erro>(Clipe {
                    caminho,
                    nome,
                    info: Some(info),
                    miniatura,
                    repetir: true,
                    indisponivel: false,
                })
            });
            let resultado = tarefa.await;
            principal
                .update_in(cx, |p, window, cx| {
                    // Outro arquivo foi pedido para a célula nesse meio tempo.
                    if p.cargas.get(&(deck, celula)) != Some(&carga) {
                        return;
                    }
                    match resultado {
                        Ok(clipe) => {
                            let Some(destino) = p.decks.ver_mut(deck) else {
                                return;
                            };
                            let antigo = destino.grade.trocar(celula, Some(clipe));
                            p.aviso = None;
                            p.soltar_miniatura(antigo, cx);
                            if tocar && p.disparos[camada] == pedido {
                                p.troca.largar(camada);
                                p.tocar_clipe(deck, celula, window, cx);
                            }
                        }
                        // A saída não é afetada: só avisa.
                        Err(erro) => p.avisar(erro, cx),
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn nova_carga(&mut self, deck: u64, celula: Celula) -> u64 {
        self.ultima_carga += 1;
        self.cargas.insert((deck, celula), self.ultima_carga);
        self.ultima_carga
    }

    /// Examina os clipes do deck à vista que ainda não foram examinados.
    fn completar_deck(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let deck = self.decks.atual().id;
        let faltam: Vec<Celula> = self
            .decks
            .grade()
            .ocupadas()
            .filter(|&(celula, c)| {
                c.info.is_none() && !c.indisponivel && !self.cargas.contains_key(&(deck, celula))
            })
            .map(|(celula, _)| celula)
            .collect();
        for celula in faltam {
            self.completar(deck, celula, false, window, cx);
        }
    }

    /// Examina o vídeo de uma célula vinda de uma composição.
    fn completar(
        &mut self,
        deck: u64,
        celula: Celula,
        tocar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let camada = celula.0;
        let Some(caminho) = self
            .decks
            .ver(deck)
            .and_then(|d| d.grade.ver(celula))
            .map(|c| c.caminho.clone())
        else {
            return;
        };
        let carga = self.nova_carga(deck, celula);
        let pedido = self.disparos[camada];
        cx.spawn_in(window, async move |principal, cx| {
            let resultado = cx
                .background_spawn(async move {
                    let info = video::examinar(&caminho)?;
                    let tamanho = video::caber(info.largura, info.altura, MINIATURA);
                    let dados = video::miniatura(&caminho, tamanho)?;
                    Ok::<_, Erro>((info, imagem(tamanho, dados)))
                })
                .await;
            principal
                .update_in(cx, |p, window, cx| {
                    if p.cargas.get(&(deck, celula)) != Some(&carga) {
                        return;
                    }
                    // O clipe de uma coluna não abriu: nada a esperar dele.
                    if resultado.is_err() && tocar && p.disparos[camada] == pedido {
                        p.troca.largar(camada);
                    }
                    let Some(clipe) = p.decks.ver_mut(deck).and_then(|d| d.grade.ver_mut(celula))
                    else {
                        return;
                    };
                    match resultado {
                        Ok((info, miniatura)) => {
                            let voltou = std::mem::take(&mut clipe.indisponivel);
                            clipe.info = Some(info);
                            let antiga = std::mem::replace(&mut clipe.miniatura, miniatura);
                            if let Some(antiga) = antiga {
                                cx.drop_image(antiga, None);
                            }
                            if voltou {
                                p.aviso = None;
                            }
                            if tocar && p.disparos[camada] == pedido {
                                p.tocar_clipe(deck, celula, window, cx);
                            }
                        }
                        Err(Erro::SemFfmpeg) => p.avisar(Erro::SemFfmpeg, cx),
                        Err(erro) => {
                            clipe.indisponivel = true;
                            if tocar {
                                p.avisar(erro, cx);
                            } else {
                                p.avisar_indisponiveis(cx);
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn texto_indisponiveis(&self) -> &'static str {
        self.t(
            "Vídeos ausentes ou inválidos (continuam na grade):",
            "Missing or invalid videos (kept in the grid):",
        )
    }

    fn avisando_indisponiveis(&self) -> bool {
        let texto = self.texto_indisponiveis();
        self.aviso.as_ref().is_some_and(|a| a.starts_with(texto))
    }

    /// Lista os vídeos ausentes de todos os decks; sem nenhum, tira o aviso.
    fn avisar_indisponiveis(&mut self, cx: &mut Context<Self>) {
        let nomes: Vec<&str> = self
            .decks
            .lista()
            .iter()
            .flat_map(|d| d.grade.ocupadas())
            .filter(|(_, c)| c.indisponivel)
            .map(|(_, c)| c.nome.as_str())
            .collect();
        let texto = self.texto_indisponiveis();
        self.aviso = (!nomes.is_empty()).then(|| format!("{texto} {}", nomes.join(", ")));
        cx.notify();
    }

    /// Arquivos soltos numa célula ocupam as colunas seguintes da camada.
    fn soltar_na_celula(
        &mut self,
        caminhos: &[PathBuf],
        (camada, coluna): Celula,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(composicao) = caminhos.iter().find(|c| e_composicao(c)) {
            self.pedir(Depois::Abrir(Some(composicao.clone())), window, cx);
            return;
        }
        for (caminho, coluna) in caminhos.iter().zip(coluna..COLUNAS) {
            self.carregar(caminho.clone(), (camada, coluna), false, window, cx);
        }
        self.selecionado = Some((camada, coluna));
    }

    /// Abrir, ou soltar fora da grade: carrega e toca, como na 0.2.0.
    pub fn abrir(&mut self, caminho: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if e_composicao(&caminho) {
            self.pedir(Depois::Abrir(Some(caminho)), window, cx);
            return;
        }
        let celula = self.destino_livre();
        self.selecionado = Some(celula);
        self.carregar(caminho, celula, true, window, cx);
    }

    fn selecionar(&mut self, celula: Celula, window: &mut Window, cx: &mut Context<Self>) {
        self.selecionado = Some(celula);
        self.fechar_previa_arquivo(cx);
        self.sincronizar_fader_camada(window, cx);
        cx.notify();
    }

    /// Esquece o arquivo escolhido no Files e libera a miniatura dele.
    fn fechar_previa_arquivo(&mut self, cx: &mut Context<Self>) {
        if let Some(imagem) = self.previa_arquivo.take().and_then(|a| a.miniatura) {
            cx.drop_image(imagem, None);
        }
    }

    fn limpar(&mut self, celula: Celula, cx: &mut Context<Self>) {
        if self.disparada(celula) {
            self.ejetar(celula.0, cx);
        }
        self.cargas.remove(&(self.decks.atual().id, celula));
        let antigo = self.decks.grade_mut().trocar(celula, None);
        self.soltar_miniatura(antigo, cx);
        cx.notify();
    }

    fn soltar_miniatura(&mut self, clipe: Option<Clipe>, cx: &mut Context<Self>) {
        if let Some(imagem) = clipe.and_then(|c| c.miniatura) {
            cx.drop_image(imagem, None);
        }
    }

    fn renomear(&mut self, celula: Celula, window: &mut Window, cx: &mut Context<Self>) {
        let Some(clipe) = self.decks.grade().ver(celula) else {
            return;
        };
        let nome = clipe.nome.clone();
        let campo = cx.new(|cx| InputState::new(window, cx).default_value(nome));
        let assinatura = cx.subscribe(&campo, |p, _, evento: &InputEvent, cx| {
            if matches!(evento, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                p.terminar_renome(true, cx);
            }
        });
        campo.focus_handle(cx).focus(window, cx);
        // Nome antigo selecionado: digitar substitui. Espera o campo ser
        // desenhado para a ação chegar nele.
        // São dois quadros: o primeiro retorno vem antes de o campo aparecer.
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |_, window, cx| {
                window.dispatch_action(Box::new(SelectAll), cx);
            });
        });
        self.selecionado = Some(celula);
        self.renomeando = Some((celula, campo, assinatura));
        cx.notify();
    }

    fn terminar_renome(&mut self, gravar: bool, cx: &mut Context<Self>) {
        let Some((celula, campo, _)) = self.renomeando.take() else {
            return;
        };
        let nome = campo.read(cx).value().trim().to_string();
        if let Some(clipe) = self.decks.grade_mut().ver_mut(celula)
            && gravar
            && !nome.is_empty()
        {
            clipe.nome = nome;
        }
        cx.notify();
    }

    // --- Transporte -----------------------------------------------------

    /// Clipe que o painel Clip controla: o selecionado, ou o que está no ar.
    fn celula_do_painel(&self) -> Option<Celula> {
        self.selecionado
            .filter(|&c| self.decks.grade().ver(c).is_some())
            .or_else(|| {
                self.principal()
                    .filter(|a| self.da_celula(a, a.celula))
                    .map(|a| a.celula)
            })
    }

    fn tocar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(celula) = self.celula_do_painel() else {
            return;
        };
        if self
            .ativo_em(celula)
            .is_some_and(|a| !a.reproducao.terminou())
            && let Some(a) = &mut self.no_ar[celula.0]
        {
            a.reproducao.pausar(false);
        } else {
            self.disparar(celula, window, cx);
        }
        cx.notify();
    }

    fn pausar(&mut self, cx: &mut Context<Self>) {
        if let Some(celula) = self.celula_do_painel()
            && self.ativo_em(celula).is_some()
            && let Some(a) = &mut self.no_ar[celula.0]
        {
            a.reproducao.pausar(true);
        }
        cx.notify();
    }

    fn alternar_repeticao(&mut self, cx: &mut Context<Self>) {
        let Some(celula) = self.celula_do_painel() else {
            return;
        };
        let Some(clipe) = self.decks.grade_mut().ver_mut(celula) else {
            return;
        };
        clipe.repetir = !clipe.repetir;
        let repetir = clipe.repetir;
        let deck = self.decks.atual().id;
        let proximo = self.proximo[celula.0].as_mut().map(|(a, _)| a);
        for ativo in self.no_ar[celula.0].as_mut().into_iter().chain(proximo) {
            if !ativo.solto && ativo.deck == deck && ativo.celula == celula {
                ativo.reproducao.repetir(repetir);
            }
        }
        cx.notify();
    }

    // --- Imagem ---------------------------------------------------------

    fn camada_atual(&self) -> usize {
        self.celula_do_painel()
            .or_else(|| self.principal().map(|a| a.celula))
            .map_or(0, |c| c.0)
    }

    fn sincronizar_fader_camada(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let valor = self.opacidades[self.camada_atual()];
        self.fader_camada
            .update(cx, |s, cx| s.set_value(valor, window, cx));
    }

    fn opacidade_camada(
        &mut self,
        camada: usize,
        valor: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opacidades[camada] = valor;
        self.faders[camada].update(cx, |s, cx| s.set_value(valor, window, cx));
        self.sincronizar_fader_camada(window, cx);
        self.publicar(cx);
    }

    fn opacidade_da_composicao(&mut self, valor: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.opacidade_composicao = valor;
        self.fader_composicao
            .update(cx, |s, cx| s.set_value(valor, window, cx));
        self.publicar(cx);
    }

    fn alternar_oculta(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.ocultas[camada] = !self.ocultas[camada];
        self.camadas_mudaram(cx);
    }

    /// S: só a camada aparece. De novo na mesma, todas voltam.
    fn alternar_solo(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.solo = (self.solo != Some(camada)).then_some(camada);
        self.camadas_mudaram(cx);
    }

    fn alternar_ignora_coluna(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.ignora_coluna[camada] = !self.ignora_coluna[camada];
        cx.notify();
    }

    fn mesclar(&mut self, camada: usize, mescla: Mescla, cx: &mut Context<Self>) {
        self.mesclas[camada] = mescla;
        self.camadas_mudaram(cx);
    }

    fn alternar_apagao(&mut self, cx: &mut Context<Self>) {
        self.apagao = !self.apagao;
        self.publicar(cx);
    }

    /// Avança o vídeo. Devolve quanto esperar até a próxima chamada.
    pub fn avancar(&mut self, cx: &mut Context<Self>) -> Duration {
        self.receber_mistura(cx);
        self.receber_mapa(cx);
        let mut espera = self.tocar_relogio(cx);
        self.alcancar_monitor(cx);
        if let Some(previa) = self.avancar_previa(cx) {
            espera = espera.min(previa);
        }
        // Com um quadro sendo mapeado, volta logo para buscá-lo.
        if self.mapa.pendente() || self.mistura_pendente() {
            espera.min(Duration::from_millis(2))
        } else {
            espera
        }
    }

    fn conferir_medicao(&mut self, agora: Instant, cx: &mut Context<Self>) {
        let Some((segundos, aberto_em)) = self.medicao else {
            return;
        };
        match self.principal().and_then(|a| a.reproducao.inicio) {
            Some(inicio) if (agora - inicio).as_secs_f64() >= segundos => {
                self.concluir_medicao(cx);
            }
            None if agora - aberto_em > ESPERA_PRIMEIRO_QUADRO => {
                self.falhar("Nenhum quadro foi exibido.".into(), cx);
            }
            _ => {}
        }
    }

    fn parou(&mut self, detalhe: String, cx: &mut Context<Self>) {
        let texto = format!(
            "{} {detalhe}",
            self.t("A decodificação do vídeo parou.", "Video decoding stopped.")
        );
        if self.medicao.is_some() {
            self.falhar(texto.clone(), cx);
        }
        self.aviso = Some(texto);
        cx.notify();
    }

    fn concluir_medicao(&mut self, cx: &mut Context<Self>) {
        let Some(Ativo { reproducao, .. }) = self.principal() else {
            return;
        };
        let agora = Instant::now();
        let segundos = reproducao
            .inicio
            .map_or(0.0, |inicio| (agora - inicio).as_secs_f64());
        let exibidos = reproducao.contador.total();
        let cheia = self.mapa.tela_cheia(cx);
        let mapa = self.mapa.media_ms();
        println!(
            "medida fps_origem={:.2} fps_exibido={:.2} quadros_exibidos={exibidos} \
             quadros_perdidos={} segundos={segundos:.2} resolucao={}x{} saida={}{}",
            reproducao.info.fps,
            exibidos as f64 / segundos.max(0.001),
            reproducao.perdidos(agora),
            reproducao.tamanho.0,
            reproducao.tamanho.1,
            match cheia {
                Some(true) => "tela_cheia",
                Some(false) => "janela",
                None => "nao",
            },
            mapa.map_or_else(String::new, |ms| format!(" mapa_ms={ms:.1}")),
        );
        if exibidos == 0 {
            eprintln!("Erro: nenhum quadro foi exibido.");
        }
        self.encerrar(i32::from(exibidos == 0), cx);
    }

    // --- Arquivos -------------------------------------------------------

    pub fn escolher_arquivo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let resposta = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.t("Abrir", "Open").to_string().into()),
        });
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |p, window, cx| match resposta {
                    Ok(Ok(Some(caminhos))) => {
                        if let Some(caminho) = caminhos.into_iter().next() {
                            p.abrir(caminho, window, cx);
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(erro)) => {
                        let texto = p.t(
                            "Não foi possível abrir a janela de arquivos. Arraste o vídeo para \
                             cá ou rode: openlume <arquivo>. Detalhe:",
                            "Could not open the file dialog. Drag the video here or run: \
                             openlume <file>. Detail:",
                        );
                        p.aviso = Some(format!("{texto} {erro}"));
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }

    fn ir_para(&mut self, pasta: PathBuf, cx: &mut Context<Self>) {
        self.itens = listar_pasta(&pasta);
        self.pasta = pasta;
        cx.notify();
    }

    /// Mostra um arquivo do painel Files na prévia, sem mexer na saída.
    fn ver_arquivo(&mut self, caminho: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if e_composicao(&caminho) {
            return;
        }
        let antigo = self.previa_arquivo.replace(ArquivoNaPrevia {
            caminho: caminho.clone(),
            info: None,
            miniatura: None,
        });
        if let Some(antiga) = antigo.and_then(|a| a.miniatura) {
            cx.drop_image(antiga, None);
        }
        cx.spawn_in(window, async move |principal, cx| {
            let pedido = caminho.clone();
            let resultado = cx
                .background_spawn(async move {
                    let info = video::examinar(&pedido)?;
                    let tamanho = video::caber(info.largura, info.altura, MINIATURA);
                    let dados = video::miniatura(&pedido, tamanho)?;
                    Ok::<_, Erro>((info, imagem(tamanho, dados)))
                })
                .await;
            principal
                .update(cx, |p, cx| {
                    let Some(arquivo) = p.previa_arquivo.as_mut() else {
                        return;
                    };
                    if arquivo.caminho != caminho {
                        return;
                    }
                    match resultado {
                        Ok((info, miniatura)) => {
                            arquivo.info = Some(info);
                            arquivo.miniatura = miniatura;
                        }
                        Err(erro) => {
                            p.fechar_previa_arquivo(cx);
                            p.avisar(erro, cx);
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    // --- Teclado --------------------------------------------------------

    /// Devolve `true` se a tecla foi usada e não deve seguir adiante.
    pub fn tecla(
        &mut self,
        tecla: &gpui_kit::Keystroke,
        na_saida: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let modificada = tecla.modifiers.control || tecla.modifiers.platform;
        let shift = tecla.modifiers.shift;
        // Durante uma pergunta, só o apagão e o desligar da saída respondem.
        if self.perguntando && !(tecla.key == "space" || (modificada && shift && tecla.key == "d"))
        {
            return false;
        }
        if modificada && !na_saida {
            match tecla.key.as_str() {
                "n" if !shift => self.pedir(Depois::Nova, window, cx),
                "o" if !shift => self.pedir(Depois::Abrir(None), window, cx),
                "s" if !shift => self.salvar(None, window, cx),
                "s" => self.salvar_como(None, window, cx),
                _ => {}
            }
            if matches!(tecla.key.as_str(), "n" | "o" | "s") {
                return true;
            }
        }
        if self.renomeando.is_some() || self.renomeando_deck.is_some() {
            if tecla.key == "escape" {
                self.terminar_renome(false, cx);
                self.terminar_renome_de_deck(false, cx);
                return true;
            }
            return false;
        }
        match tecla.key.as_str() {
            "escape" if self.ajuda_aberta => self.ajuda_aberta = false,
            // Com um menu aberto, o Esc só fecha o menu.
            "escape" if self.menu_aberto => return false,
            "escape" => {
                let principal = cx.entity().downgrade();
                cx.defer(move |cx| {
                    principal.update(cx, |p, cx| p.fechar_saida(cx)).ok();
                });
            }
            // Adiados: a tecla pode vir da própria janela de saída, que só pode
            // ser atualizada ou fechada depois de sair da pilha do GPUI.
            "space" => {
                let principal = cx.entity().downgrade();
                cx.defer(move |cx| {
                    principal.update(cx, |p, cx| p.alternar_apagao(cx)).ok();
                });
            }
            "f" if na_saida => window.toggle_fullscreen(),
            "d" if modificada && tecla.modifiers.shift => {
                let principal = cx.entity().downgrade();
                cx.defer(move |cx| {
                    principal.update(cx, |p, cx| p.fechar_saida(cx)).ok();
                });
            }
            "delete" if !na_saida => {
                if let Some(celula) = self.selecionado {
                    self.limpar(celula, cx);
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}

/// O ffmpeg entrega BGRA, a ordem que o GPUI espera.
fn imagem((largura, altura): (u32, u32), dados: Vec<u8>) -> Option<Arc<RenderImage>> {
    image::RgbaImage::from_raw(largura, altura, dados)
        .map(|pixels| Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}
