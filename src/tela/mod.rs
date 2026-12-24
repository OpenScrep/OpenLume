//! Janela principal: estado da tela e as ações do operador.

mod areas;
pub mod avancado;
mod menu;
mod previa;
mod projeto;
pub mod saida;
mod saidas;
pub mod tema;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, PathPromptOptions, RenderImage, Subscription,
    Window,
};

use crate::config::Config;
use crate::motor::composicao::{CAMADAS, COLUNAS, Celula, Grade, listar_pasta};
use crate::motor::projeto::{Projeto, e_composicao};
use crate::motor::reproducao::{Passo, Reproducao};
use crate::motor::telas;
use crate::motor::video::{self, Erro, Info};
use previa::Previa;
use projeto::Depois;
use saida::Quadro;

/// Tempo máximo para o primeiro quadro aparecer no modo de medição.
const ESPERA_PRIMEIRO_QUADRO: Duration = Duration::from_secs(20);
/// Maior lado da miniatura, que também serve de prévia do clipe.
const MINIATURA: (u32, u32) = (480, 270);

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

/// O clipe no ar, ou o que está sendo preparado para entrar.
struct Ativo {
    celula: Celula,
    reproducao: Reproducao,
}

/// Opções vindas da linha de comando.
pub struct Partida {
    pub arquivo: Option<PathBuf>,
    pub saida: bool,
    pub medir: Option<f64>,
}

pub struct Principal {
    config: Config,
    grade: Grade<Clipe>,
    /// Pedido de carga mais recente de cada célula.
    cargas: [[u64; COLUNAS]; CAMADAS],
    no_ar: Option<Ativo>,
    proximo: Option<(Ativo, Instant)>,
    selecionado: Option<Celula>,
    ocultas: [bool; CAMADAS],
    opacidades: [f32; CAMADAS],
    opacidade_composicao: f32,
    apagao: bool,
    /// Último quadro decodificado e o que o monitor de saída mostra.
    quadro: Quadro,
    monitor: Quadro,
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
    /// Conta os disparos: um exame que termina depois de outro disparo (ou de
    /// tirar a camada do ar) não entra na saída.
    disparos: u64,
    aba_camada: bool,
    ajuda_aberta: bool,
    /// Texto do painel de ajuda para o controle sob o ponteiro (pt, en).
    ajuda: Option<(&'static str, &'static str)>,
    menu_aberto: bool,
    renomeando: Option<(Celula, Entity<InputState>, Subscription)>,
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
            grade: Grade::default(),
            cargas: [[0; COLUNAS]; CAMADAS],
            no_ar: None,
            proximo: None,
            selecionado: None,
            ocultas: [false; CAMADAS],
            opacidades: [1.; CAMADAS],
            opacidade_composicao: 1.,
            apagao: false,
            quadro: Quadro::default(),
            monitor: Quadro::default(),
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
            disparos: 0,
            aba_camada: false,
            ajuda_aberta: false,
            ajuda: None,
            menu_aberto: false,
            renomeando: None,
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
        self.no_ar = None;
        self.proximo = None;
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
            .filter(|&c| self.grade.ver(c).is_none())
            .or_else(|| self.grade.vazia())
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
        let (camada, coluna) = celula;
        self.cargas[camada][coluna] += 1;
        let carga = self.cargas[camada][coluna];
        // A composição guarda o caminho completo.
        let caminho = std::path::absolute(&caminho).unwrap_or(caminho);
        // Na medição a miniatura não é gerada, para não pesar na conta.
        let com_miniatura = self.medicao.is_none();
        if tocar {
            self.disparos += 1;
        }
        let pedido = self.disparos;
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
                    if p.cargas[camada][coluna] != carga {
                        return;
                    }
                    match resultado {
                        Ok(clipe) => {
                            p.aviso = None;
                            let antigo = p.grade.trocar(celula, Some(clipe));
                            p.soltar_miniatura(antigo, cx);
                            if tocar && p.disparos == pedido {
                                p.disparar(celula, window, cx);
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

    /// Examina o vídeo de uma célula vinda de uma composição.
    fn completar(
        &mut self,
        celula: Celula,
        tocar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (camada, coluna) = celula;
        let Some(caminho) = self.grade.ver(celula).map(|c| c.caminho.clone()) else {
            return;
        };
        self.cargas[camada][coluna] += 1;
        let carga = self.cargas[camada][coluna];
        let pedido = self.disparos;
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
                    if p.cargas[camada][coluna] != carga {
                        return;
                    }
                    let Some(clipe) = p.grade.ver_mut(celula) else {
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
                            if tocar && p.disparos == pedido {
                                p.disparar(celula, window, cx);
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

    fn avisar_indisponiveis(&mut self, cx: &mut Context<Self>) {
        let nomes: Vec<&str> = (0..CAMADAS)
            .flat_map(|l| (0..COLUNAS).map(move |c| (l, c)))
            .filter_map(|c| self.grade.ver(c))
            .filter(|c| c.indisponivel)
            .map(|c| c.nome.as_str())
            .collect();
        let texto = self.t(
            "Vídeos ausentes ou inválidos (continuam na grade):",
            "Missing or invalid videos (kept in the grid):",
        );
        self.aviso = Some(format!("{texto} {}", nomes.join(", ")));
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

    /// Limite de decodificação: o maior monitor.
    fn limite(&self) -> (u32, u32) {
        self.telas
            .iter()
            .map(|t| t.pixels)
            .max_by_key(|(l, a)| u64::from(*l) * u64::from(*a))
            .unwrap_or((1920, 1080))
    }

    /// Põe o clipe no ar. O anterior continua até o primeiro quadro do novo.
    fn disparar(&mut self, celula: Celula, window: &mut Window, cx: &mut Context<Self>) {
        self.atualizar_telas(window, cx);
        let limite = self.limite();
        self.disparos += 1;
        let Some(clipe) = self.grade.ver(celula) else {
            return;
        };
        let Some(info) = clipe.info.clone() else {
            // Ausente ou ainda não examinado: tenta de novo e toca.
            self.selecionado = Some(celula);
            self.completar(celula, true, window, cx);
            return;
        };
        let tamanho = video::caber(info.largura, info.altura, limite);
        // A prévia sai da frente antes do disparo.
        self.previa.parar(cx);
        let Some(clipe) = self.grade.ver(celula) else {
            return;
        };
        let pedido = Instant::now();
        match Reproducao::iniciar(&clipe.caminho, info, tamanho, clipe.repetir) {
            Ok(reproducao) => {
                self.selecionado = Some(celula);
                self.fechar_previa_arquivo(cx);
                self.proximo = Some((Ativo { celula, reproducao }, pedido));
                self.sincronizar_fader_camada(window, cx);
            }
            Err(erro) => self.avisar(erro, cx),
        }
        cx.notify();
    }

    fn disparar_coluna(&mut self, coluna: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(celula) = self.grade.da_coluna(coluna) {
            self.disparar(celula, window, cx);
        }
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

    fn ejetar(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.disparos += 1;
        if self
            .proximo
            .as_ref()
            .is_some_and(|(a, _)| a.celula.0 == camada)
        {
            self.proximo = None;
        }
        if self.no_ar.as_ref().is_some_and(|a| a.celula.0 == camada) {
            self.tirar_do_ar(cx);
        }
        cx.notify();
    }

    fn tirar_do_ar(&mut self, cx: &mut Context<Self>) {
        self.no_ar = None;
        self.quadro = Quadro::default();
        self.publicar(cx);
    }

    fn limpar(&mut self, celula: Celula, cx: &mut Context<Self>) {
        if self.no_ar.as_ref().is_some_and(|a| a.celula == celula)
            || self
                .proximo
                .as_ref()
                .is_some_and(|(a, _)| a.celula == celula)
        {
            self.ejetar(celula.0, cx);
        }
        self.cargas[celula.0][celula.1] += 1;
        let antigo = self.grade.trocar(celula, None);
        self.soltar_miniatura(antigo, cx);
        cx.notify();
    }

    fn soltar_miniatura(&mut self, clipe: Option<Clipe>, cx: &mut Context<Self>) {
        if let Some(imagem) = clipe.and_then(|c| c.miniatura) {
            cx.drop_image(imagem, None);
        }
    }

    fn renomear(&mut self, celula: Celula, window: &mut Window, cx: &mut Context<Self>) {
        let Some(clipe) = self.grade.ver(celula) else {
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
        self.selecionado = Some(celula);
        self.renomeando = Some((celula, campo, assinatura));
        cx.notify();
    }

    fn terminar_renome(&mut self, gravar: bool, cx: &mut Context<Self>) {
        let Some((celula, campo, _)) = self.renomeando.take() else {
            return;
        };
        let nome = campo.read(cx).value().trim().to_string();
        if let Some(clipe) = self.grade.ver_mut(celula)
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
            .filter(|&c| self.grade.ver(c).is_some())
            .or_else(|| self.no_ar.as_ref().map(|a| a.celula))
    }

    fn tocar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(celula) = self.celula_do_painel() else {
            return;
        };
        match &mut self.no_ar {
            Some(a) if a.celula == celula && !a.reproducao.terminou() => {
                a.reproducao.pausar(false);
            }
            _ => self.disparar(celula, window, cx),
        }
        cx.notify();
    }

    fn pausar(&mut self, cx: &mut Context<Self>) {
        let celula = self.celula_do_painel();
        if let Some(a) = &mut self.no_ar
            && Some(a.celula) == celula
        {
            a.reproducao.pausar(true);
        }
        cx.notify();
    }

    fn alternar_repeticao(&mut self, cx: &mut Context<Self>) {
        let Some(celula) = self.celula_do_painel() else {
            return;
        };
        let Some(clipe) = self.grade.ver_mut(celula) else {
            return;
        };
        clipe.repetir = !clipe.repetir;
        let repetir = clipe.repetir;
        let proximo = self.proximo.as_mut().map(|(a, _)| a);
        for ativo in self.no_ar.as_mut().into_iter().chain(proximo) {
            if ativo.celula == celula {
                ativo.reproducao.repetir(repetir);
            }
        }
        cx.notify();
    }

    // --- Imagem ---------------------------------------------------------

    fn camada_atual(&self) -> usize {
        self.celula_do_painel().map_or(0, |c| c.0)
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
        self.publicar(cx);
    }

    fn alternar_apagao(&mut self, cx: &mut Context<Self>) {
        self.apagao = !self.apagao;
        self.publicar(cx);
    }

    /// Opacidade final do que está no ar.
    fn opacidade(&self) -> f32 {
        match &self.no_ar {
            Some(a) if !self.apagao && !self.ocultas[a.celula.0] => {
                self.opacidades[a.celula.0] * self.opacidade_composicao
            }
            _ => 0.,
        }
    }

    /// Manda o quadro atual para a saída e para o monitor.
    fn publicar(&mut self, cx: &mut Context<Self>) {
        self.quadro.opacidade = self.opacidade();
        self.distribuir(cx);
        self.monitor = self.quadro.clone();
        cx.notify();
        self.soltar_imagens_antigas(cx);
    }

    /// Sem isto o atlas do GPUI guardaria um quadro novo a cada atualização.
    fn soltar_imagens_antigas(&mut self, cx: &mut Context<Self>) {
        let no_monitor = self.monitor.imagem.clone();
        let atual = self.quadro.imagem.clone();
        let mapa = &self.mapa;
        let mut antigas = Vec::new();
        self.imagens.retain(|imagem| {
            let em_uso = [&no_monitor, &atual]
                .into_iter()
                .flatten()
                .chain(mapa.imagens_em_uso())
                .any(|a| a.id == imagem.id);
            if !em_uso {
                antigas.push(imagem.clone());
            }
            em_uso
        });
        for imagem in antigas {
            cx.drop_image(imagem, None);
        }
    }

    /// Recebe um quadro novo do clipe no ar.
    fn mostrar(&mut self, dados: Vec<u8>, cx: &mut Context<Self>) {
        let Some(ativo) = &self.no_ar else {
            return;
        };
        // Com a saída aberta, o monitor cai para cerca de 10 fps e deixa o
        // desenho para quem o público vê.
        let passo = ((ativo.reproducao.info.fps / 10.0).round() as u64).max(1);
        let Some(imagem) = imagem(ativo.reproducao.tamanho, dados) else {
            return;
        };
        self.numero += 1;
        self.imagens.push(imagem.clone());
        self.quadro = Quadro {
            imagem: Some(imagem),
            numero: self.numero,
            opacidade: self.opacidade(),
            composicao: true,
        };
        let com_saida = self.distribuir(cx);
        if !com_saida || self.numero >= self.monitor.numero + passo {
            self.monitor = self.quadro.clone();
            cx.notify();
        }
        self.soltar_imagens_antigas(cx);
    }

    /// Avança o vídeo. Devolve quanto esperar até a próxima chamada.
    pub fn avancar(&mut self, cx: &mut Context<Self>) -> Duration {
        self.receber_mapa(cx);
        let mut espera = self.tocar_relogio(cx);
        if let Some(previa) = self.avancar_previa(cx) {
            espera = espera.min(previa);
        }
        // Com um quadro sendo mapeado, volta logo para buscá-lo.
        if self.mapa.pendente() {
            espera.min(Duration::from_millis(2))
        } else {
            espera
        }
    }

    fn tocar_relogio(&mut self, cx: &mut Context<Self>) -> Duration {
        const POUCO: Duration = Duration::from_millis(2);
        let agora = Instant::now();
        if self.mapa.abrindo() {
            return POUCO;
        }
        if let Some((segundos, aberto_em)) = self.medicao {
            match self.no_ar.as_ref().and_then(|a| a.reproducao.inicio) {
                Some(inicio) if (agora - inicio).as_secs_f64() >= segundos => {
                    self.concluir_medicao(cx);
                }
                None if agora - aberto_em > ESPERA_PRIMEIRO_QUADRO => {
                    self.falhar("Nenhum quadro foi exibido.".into(), cx);
                }
                _ => {}
            }
        }

        // Clipe disparado: entra quando o primeiro quadro chega.
        if let Some((ativo, pedido)) = &mut self.proximo {
            let pedido = *pedido;
            match ativo.reproducao.avancar(agora) {
                Passo::Quadro(dados) => {
                    if std::env::var_os("OPENLUME_LOG").is_some() {
                        eprintln!("disparo_ms={}", pedido.elapsed().as_millis());
                    }
                    self.no_ar = self.proximo.take().map(|(a, _)| a);
                    // Na medição, a saída abre com o vídeo já pronto.
                    self.mostrar(dados, cx);
                    if std::mem::take(&mut self.abrir_saida_ao_tocar) {
                        self.abrir_saida(None, cx);
                    }
                    cx.notify();
                    return POUCO;
                }
                Passo::Falhou(erro) => {
                    self.proximo = None;
                    self.parou(erro, cx);
                }
                Passo::Nada => {}
            }
        }

        let esperando = self.proximo.is_some();
        let Some(ativo) = &mut self.no_ar else {
            return if esperando {
                POUCO
            } else {
                Duration::from_millis(30)
            };
        };
        match ativo.reproducao.avancar(agora) {
            Passo::Quadro(dados) => {
                let terminou = ativo.reproducao.terminou();
                let vence = ativo.reproducao.proximo().unwrap_or(agora);
                self.mostrar(dados, cx);
                if terminou {
                    cx.notify();
                }
                if esperando {
                    POUCO
                } else {
                    vence
                        .saturating_duration_since(Instant::now())
                        .max(POUCO / 2)
                }
            }
            Passo::Falhou(erro) => {
                // Só o que falhou sai do ar; um disparo já pedido continua.
                self.tirar_do_ar(cx);
                self.parou(erro, cx);
                POUCO
            }
            Passo::Nada if ativo.reproducao.pausado() && !esperando => Duration::from_millis(15),
            Passo::Nada => POUCO,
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
        let Some(Ativo { reproducao, .. }) = &self.no_ar else {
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
        if self.renomeando.is_some() {
            if tecla.key == "escape" {
                self.terminar_renome(false, cx);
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
