//! Janelas de saída, mapeamento do Advanced Output e a configuração em uso.

use std::collections::VecDeque;
use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, Pixels, RenderImage,
    TitlebarOptions, WindowBounds, WindowHandle, WindowOptions, point, px, size,
};

use super::Principal;
use super::avancado::Editor;
use super::saida::{Quadro, Saida};
use crate::config;
use crate::motor::avancada::{Avancada, Monitor};
use crate::motor::mapa::{Mapeador, Pedido};
use crate::motor::reproducao::Contador;
use crate::motor::telas::{self, Tela};

/// Quanto da opacidade vinha de cada imagem distribuída, por número de quadro.
/// O mapa chega depois: a imagem mapeada precisa sair com a opacidade dela, e
/// não com a da imagem que já está na vez (a soma das camadas já traz a de cada
/// uma; o quadro direto, não).
#[derive(Default)]
struct Bases(VecDeque<(u64, f32)>);

impl Bases {
    /// Mais que o bastante para o atraso do mapeamento.
    const GUARDADAS: usize = 128;

    fn anotar(&mut self, numero: u64, base: f32) {
        match self.0.back_mut() {
            Some(ultima) if ultima.0 == numero => ultima.1 = base,
            _ => {
                self.0.push_back((numero, base));
                if self.0.len() > Self::GUARDADAS {
                    self.0.pop_front();
                }
            }
        }
    }

    /// Opacidade da imagem mapeada a partir do quadro `numero`. `atual` é a do
    /// quadro da vez: zero (apagão, camadas escondidas) vale na hora.
    fn opacidade(&self, numero: u64, atual: f32, composicao: f32) -> f32 {
        if atual == 0. {
            return 0.;
        }
        self.0
            .iter()
            .rev()
            .find(|b| b.0 == numero)
            .map_or(atual, |b| b.1 * composicao)
    }
}

struct Janela {
    handle: WindowHandle<Saida>,
    /// Monitor em que abriu; `None` quando o sistema não deixa escolher.
    alvo: Option<Monitor>,
    /// Aberta pelo botão de saída, e não por uma screen ligada a um monitor.
    manual: bool,
    /// O que a janela recebeu por último.
    mostrando: Quadro,
}

pub(super) struct Saidas {
    pub config: Arc<Avancada>,
    geracao: u64,
    pub teste: bool,
    janelas: Vec<Janela>,
    /// Janelas pedidas e ainda não abertas.
    abrindo: Vec<(Option<Monitor>, bool)>,
    /// Desligadas com Ctrl+Shift+D, Esc ou pelo botão.
    desligadas: bool,
    posicionavel: bool,
    conferido: bool,
    mapeador: Option<Mapeador>,
    /// Quadros prontos por screen, com o número do quadro de origem.
    prontos: Vec<(usize, Arc<RenderImage>, u64)>,
    bases: Bases,
    /// (geração, número) do último pedido e da última resposta.
    pedido: (u64, u64, usize),
    respondido: (u64, u64),
    pedidos: u64,
    tempo: (f64, u64),
    pub editor: Option<(AnyWindowHandle, Entity<Editor>)>,
    /// Aviso da configuração (arquivo inválido, monitor ausente). Fica separado
    /// do aviso geral, que abrir um vídeo limpa.
    pub(super) aviso: Option<String>,
    /// Screen que o editor está mostrando no Output Transformation.
    previa: Option<usize>,
    /// Monitores ligados na última conferência.
    presentes: Vec<Monitor>,
    /// Screens cujo monitor está desconectado: a saída delas fica suspensa.
    ausentes: Vec<String>,
    /// Respostas de antes desta geração falam de uma lista de screens que mudou.
    geracao_das_screens: u64,
}

impl Saidas {
    pub fn novo() -> Saidas {
        let arquivo = config::pasta_do_programa().map(|p| p.join("advanced.xml"));
        let lida = arquivo
            .as_ref()
            .and_then(|a| std::fs::read_to_string(a).ok());
        let config = lida.as_deref().map(Avancada::de_xml);
        // Guarda uma cópia do arquivo inválido antes de qualquer mudança gravar por cima.
        if let (Some(arquivo), Some(None)) = (&arquivo, &config) {
            let _ = std::fs::copy(arquivo, arquivo.with_extension("xml.invalid"));
        }
        Saidas {
            conferido: matches!(config, Some(None)),
            config: Arc::new(config.flatten().unwrap_or_default()),
            geracao: 1,
            teste: false,
            janelas: Vec::new(),
            abrindo: Vec::new(),
            desligadas: false,
            posicionavel: false,
            mapeador: None,
            prontos: Vec::new(),
            bases: Bases::default(),
            pedido: (0, 0, 0),
            respondido: (0, 0),
            pedidos: 0,
            tempo: (0., 0),
            editor: None,
            aviso: None,
            previa: None,
            presentes: Vec::new(),
            ausentes: Vec::new(),
            geracao_das_screens: 0,
        }
    }

    /// A última configuração gravada não pôde ser lida.
    fn invalida(&self) -> bool {
        self.conferido && self.geracao == 1
    }

    pub fn ligada(&self) -> bool {
        !self.janelas.is_empty()
    }

    pub fn abrindo(&self) -> bool {
        !self.abrindo.is_empty()
    }

    pub fn pendente(&self) -> bool {
        // Pedido zerado (ligar ou desligar o Test Card): nada a esperar.
        self.pedido.2 != 0 && self.respondido != (self.pedido.0, self.pedido.1)
    }

    pub fn media_ms(&self) -> Option<f64> {
        (self.tempo.1 > 0).then(|| self.tempo.0 / self.tempo.1 as f64)
    }

    pub fn tela_cheia(&self, cx: &mut Context<Principal>) -> Option<bool> {
        self.janelas
            .first()?
            .handle
            .update(cx, |_, w, _| w.is_fullscreen())
            .ok()
    }

    pub fn contar_em(&self, contadores: Vec<Contador>, cx: &mut Context<Principal>) {
        if let Some(janela) = self.janelas.first() {
            janela
                .handle
                .update(cx, |saida, _, _| saida.contadores = contadores)
                .ok();
        }
    }

    /// Screen que a janela mostra: a do monitor dela ou, sem dona, a primeira.
    fn screen_de(&self, alvo: Option<Monitor>) -> usize {
        self.config
            .screens
            .iter()
            .position(|s| alvo.is_some() && s.monitor == alvo)
            .unwrap_or(0)
    }

    fn precisa_mapear(&self, screen: usize) -> bool {
        self.teste || self.config.screens.get(screen).is_some_and(|s| !s.neutra())
    }

    /// Screens que alguma janela ou o editor precisa ver mapeadas.
    fn a_mapear(&self) -> Vec<usize> {
        let mut screens: Vec<usize> = self
            .janelas
            .iter()
            .map(|j| self.screen_de(j.alvo))
            .chain(self.previa)
            .filter(|&s| self.precisa_mapear(s))
            .collect();
        screens.sort_unstable();
        screens.dedup();
        screens
    }

    /// Quadro que a screen mostra agora.
    fn quadro_da_screen(
        &self,
        screen: usize,
        original: &Quadro,
        apagao: bool,
        composicao: f32,
    ) -> Quadro {
        if !self.precisa_mapear(screen) {
            return Quadro {
                composicao: true,
                ..original.clone()
            };
        }
        let pronto = self.prontos.iter().find(|(s, _, _)| *s == screen);
        Quadro {
            composicao: false,
            imagem: pronto.map(|p| p.1.clone()),
            numero: pronto.map_or(0, |p| p.2),
            // O padrão de teste aparece mesmo sem clipe no ar.
            opacidade: match self.teste {
                true if apagao => 0.,
                true => 1.,
                false => pronto.map_or(original.opacidade, |p| {
                    self.bases.opacidade(p.2, original.opacidade, composicao)
                }),
            },
        }
    }

    pub fn imagens_em_uso(&self) -> impl Iterator<Item = &Arc<RenderImage>> {
        self.janelas
            .iter()
            .filter_map(|j| j.mostrando.imagem.as_ref())
            .chain(self.prontos.iter().map(|p| &p.1))
    }
}

/// O tamanho pedido é o do conteúdo: sobra lugar para a barra de título e as
/// bordas dentro da área útil (a tela sem a barra de tarefas).
fn area_do_editor(util: Bounds<Pixels>) -> Bounds<Pixels> {
    const BORDA: f32 = 8.;
    const TITULO: f32 = 32.;
    let largura = (util.size.width - px(2. * BORDA)).min(px(1440.));
    let altura = (util.size.height - px(TITULO + BORDA)).min(px(860.));
    Bounds::new(
        point(
            util.origin.x + (util.size.width - largura) / 2.,
            util.origin.y + px(TITULO) + (util.size.height - px(TITULO + BORDA) - altura) / 2.,
        ),
        size(largura, altura),
    )
}

pub(super) fn monitor_de(tela: &Tela) -> Monitor {
    Monitor {
        x: tela.origem.0,
        y: tela.origem.1,
        largura: tela.pixels.0,
        altura: tela.pixels.1,
    }
}

impl Principal {
    pub fn atualizar_telas(&mut self, window: &gpui_kit::Window, cx: &mut Context<Self>) {
        let novas = telas::listar(window, cx);
        if novas.len() != self.telas.len() {
            cx.notify();
        }
        self.telas = novas;
        self.mapa.posicionavel = telas::posicionamento_possivel(window);
        for janela in &self.mapa.janelas {
            janela
                .handle
                .update(cx, |_, window, _| telas::esconder_ponteiro(window))
                .ok();
        }
        if !self.telas.is_empty() {
            self.conferir_telas(cx);
        }
    }

    /// Monitor desconectado só suspende a saída: a escolha continua salva e a
    /// janela volta quando ele reaparece.
    fn conferir_telas(&mut self, cx: &mut Context<Self>) {
        let presentes: Vec<Monitor> = self.telas.iter().map(monitor_de).collect();
        let antes = std::mem::replace(&mut self.mapa.presentes, presentes.clone());
        let ausentes = self.mapa.config.ausentes(&presentes);
        if ausentes != self.mapa.ausentes {
            self.mapa.aviso = (!ausentes.is_empty()).then(|| {
                format!(
                    "{} {}",
                    self.t(
                        "Monitor ausente. Saída suspensa até ele voltar:",
                        "Missing display. Output suspended until it returns:"
                    ),
                    ausentes.join(", ")
                )
            });
            self.mapa.ausentes = ausentes;
            cx.notify();
        }
        if !antes.is_empty() && antes != presentes {
            let meu = self.meu_monitor();
            self.sincronizar_saidas(|m| !antes.contains(&m) && Some(m) != meu, cx);
        }
    }

    fn meu_monitor(&self) -> Option<Monitor> {
        self.telas.iter().find(|t| t.da_janela).map(monitor_de)
    }

    /// Ao abrir o programa: volta a última configuração.
    pub fn iniciar_saidas(&mut self, cx: &mut Context<Self>) {
        if self.mapa.invalida() {
            self.mapa.aviso = Some(
                self.t(
                    "A última configuração do Advanced Output é inválida; usando a padrão.",
                    "The last Advanced Output setup is invalid; using the default one.",
                )
                .to_string(),
            );
        }
        // Não cobre o monitor do operador sozinho ao abrir.
        let meu = self.meu_monitor();
        self.sincronizar_saidas(|m| Some(m) != meu, cx);
    }

    /// O usuário escolheu um Device: só isto (e o botão de saída) religa.
    pub(super) fn ligar_saida_em(&mut self, escolhido: Monitor, cx: &mut Context<Self>) {
        self.mapa.desligadas = false;
        let meu = self.meu_monitor();
        self.sincronizar_saidas(|m| m == escolhido || Some(m) != meu, cx);
        cx.notify();
    }

    /// Há screen ligada a um monitor presente, para "Turn Outputs On".
    pub(super) fn pode_religar(&self) -> bool {
        self.mapa.posicionavel
            && self
                .mapa
                .config
                .screens
                .iter()
                .any(|s| s.monitor.is_some_and(|m| self.mapa.presentes.contains(&m)))
    }

    /// Fecha as janelas que sobraram e abre as que faltam, entre os monitores
    /// que `abrir` aceita. Desligado, nada abre.
    fn sincronizar_saidas(&mut self, abrir: impl Fn(Monitor) -> bool, cx: &mut Context<Self>) {
        let presentes: Vec<Monitor> = self.telas.iter().map(monitor_de).collect();
        let querem: Vec<Monitor> = if self.mapa.desligadas || !self.mapa.posicionavel {
            Vec::new()
        } else {
            self.mapa
                .config
                .screens
                .iter()
                .filter_map(|s| s.monitor)
                .filter(|m| presentes.contains(m))
                .collect()
        };
        let fica = |alvo: Option<Monitor>, manual: bool| {
            alvo.is_none_or(|m| presentes.is_empty() || presentes.contains(&m))
                && (manual || alvo.is_some_and(|m| querem.contains(&m)))
        };
        self.mapa.abrindo.retain(|a| fica(a.0, a.1));
        let mut fechar = Vec::new();
        self.mapa.janelas.retain(|j| {
            let fica = fica(j.alvo, j.manual);
            if !fica {
                fechar.push(j.handle);
            }
            fica
        });
        for handle in fechar {
            handle.update(cx, |_, w, _| w.remove_window()).ok();
        }
        for monitor in querem.into_iter().filter(|&m| abrir(m)) {
            let ocupado = self.mapa.janelas.iter().any(|j| j.alvo == Some(monitor))
                || self.mapa.abrindo.iter().any(|a| a.0 == Some(monitor));
            let tela = self.telas.iter().find(|t| monitor_de(t) == monitor);
            if !ocupado && let Some(tela) = tela.copied() {
                self.abrir_janela(Some(tela), false, cx);
            }
        }
    }

    pub(super) fn segunda_tela(&self) -> Option<Tela> {
        if self.telas.iter().any(|t| t.da_janela) {
            self.telas.iter().find(|t| !t.da_janela).copied()
        } else {
            self.telas.get(1).copied()
        }
    }

    /// Com screens ligadas a monitores, abre todas. Sem isso, abre a primeira
    /// no monitor `indice` ou no que não é o da janela principal.
    pub fn abrir_saida(&mut self, indice: Option<usize>, cx: &mut Context<Self>) {
        self.mapa.desligadas = false;
        if indice.is_none() && self.mapa.config.screens.iter().any(|s| s.monitor.is_some()) {
            self.sincronizar_saidas(|_| true, cx);
            if self.mapa.abrindo() || self.mapa.ligada() {
                return;
            }
        }
        if self.mapa.ligada() || self.mapa.abrindo() {
            return;
        }
        let destino = self
            .mapa
            .posicionavel
            .then(|| match indice {
                Some(i) => self.telas.get(i).copied(),
                None => self.segunda_tela(),
            })
            .flatten();
        self.abrir_janela(destino, true, cx);
        self.sincronizar_saidas(|_| true, cx);
    }

    fn abrir_janela(&mut self, destino: Option<Tela>, manual: bool, cx: &mut Context<Self>) {
        let alvo = destino.as_ref().map(monitor_de);
        self.mapa.abrindo.push((alvo, manual));
        let area = match destino {
            Some(tela) => Bounds::new(
                point(px(tela.x + 40.), px(tela.y + 40.)),
                size(px(tela.largura / 2.), px(tela.altura / 2.)),
            ),
            None => Bounds::centered(None, size(px(640.), px(360.)), cx),
        };
        let titulo = self.t("OpenLume: saída", "OpenLume: output").to_string();
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(area)),
            // Em outro monitor, o teclado fica com o operador.
            focus: destino.is_none_or(|t| t.da_janela),
            display_id: destino.and_then(|t| t.id),
            titlebar: Some(TitlebarOptions {
                title: Some(titulo.clone().into()),
                ..Default::default()
            }),
            app_id: Some("openlume".into()),
            inactive_frame_interval: None,
            ..Default::default()
        };
        let screen = self.mapa.screen_de(alvo);
        let quadro = self.mapa.quadro_da_screen(
            screen,
            &self.quadro,
            self.apagao,
            self.opacidade_composicao,
        );
        let contadores = self.contadores();
        let inicial = quadro.clone();
        let aberta = cx.open_window(opcoes, move |window, cx| {
            window.set_window_title(&titulo);
            if let Some(tela) = destino {
                window.on_next_frame(move |window, _| {
                    telas::mover_para(window, &tela);
                    window.toggle_fullscreen();
                });
            }
            cx.new(|_| Saida {
                quadro: inicial,
                contadores,
            })
        });
        cx.spawn(async move |principal, cx| {
            let aberta = aberta.await;
            principal
                .update(cx, |p, cx| {
                    // Um pedido retirado foi cancelado: a janela não fica.
                    let posicao = p.mapa.abrindo.iter().position(|a| *a == (alvo, manual));
                    match (aberta, posicao) {
                        (Ok(handle), Some(i)) => {
                            p.mapa.abrindo.remove(i);
                            p.mapa.janelas.push(Janela {
                                handle,
                                alvo,
                                manual,
                                mostrando: quadro,
                            });
                            p.publicar(cx);
                        }
                        (Ok(handle), None) => {
                            handle.update(cx, |_, w, _| w.remove_window()).ok();
                        }
                        (Err(erro), posicao) => {
                            if let Some(i) = posicao {
                                p.mapa.abrindo.remove(i);
                            }
                            let texto = p.t(
                                "Não foi possível abrir a saída:",
                                "Could not open the output:",
                            );
                            p.aviso = Some(format!("{texto} {erro}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn fechar_saida(&mut self, cx: &mut Context<Self>) {
        self.mapa.desligadas = true;
        self.mapa.abrindo.clear();
        for janela in self.mapa.janelas.drain(..) {
            janela.handle.update(cx, |_, w, _| w.remove_window()).ok();
        }
        cx.notify();
    }

    /// A janela de saída foi fechada pelo sistema.
    pub fn saida_fechada(&mut self, id: gpui_kit::WindowId, cx: &mut Context<Self>) {
        self.mapa.janelas.retain(|j| j.handle.window_id() != id);
        if self
            .mapa
            .editor
            .as_ref()
            .is_some_and(|e| e.0.window_id() == id)
        {
            self.mapa.editor = None;
            self.mapa.previa = None;
            self.guardar_avancada();
        }
        cx.notify();
    }

    /// Manda o quadro da vez para cada janela e pede o que falta mapear.
    /// Devolve se há alguma saída aberta.
    pub(super) fn distribuir(&mut self, cx: &mut Context<Self>) -> bool {
        self.mapa
            .bases
            .anotar(self.quadro.numero, self.mistura.base);
        self.pedir_mapa();
        let mut com_saida = false;
        for i in 0..self.mapa.janelas.len() {
            let screen = self.mapa.screen_de(self.mapa.janelas[i].alvo);
            let quadro = self.mapa.quadro_da_screen(
                screen,
                &self.quadro,
                self.apagao,
                self.opacidade_composicao,
            );
            // Enquanto o mapa não chega, a janela segura o que já mostrava em
            // vez de piscar preto.
            if quadro.imagem.is_none()
                && quadro.opacidade > 0.
                && self.mapa.precisa_mapear(screen)
                && (self.quadro.imagem.is_some() || self.mapa.teste)
            {
                com_saida = true;
                continue;
            }
            let janela = &mut self.mapa.janelas[i];
            let copia = quadro.clone();
            let entregue = janela
                .handle
                .update(cx, |saida, _, cx| {
                    let igual = saida.quadro.numero == copia.numero
                        && saida.quadro.opacidade == copia.opacidade
                        && saida.quadro.composicao == copia.composicao
                        && saida.quadro.imagem.as_ref().map(|i| i.id)
                            == copia.imagem.as_ref().map(|i| i.id);
                    if !igual {
                        saida.quadro = copia;
                        cx.notify();
                    }
                })
                .is_ok();
            if entregue {
                janela.mostrando = quadro;
                com_saida = true;
            }
        }
        com_saida
    }

    fn pedir_mapa(&mut self) {
        let screens = self.mapa.a_mapear();
        if screens.is_empty() || (self.quadro.imagem.is_none() && !self.mapa.teste) {
            if self.quadro.imagem.is_none() && !self.mapa.teste {
                self.mapa.prontos.clear();
            }
            return;
        }
        let numero = if self.mapa.teste {
            0
        } else {
            self.quadro.numero
        };
        let pedido = (
            self.mapa.geracao,
            numero,
            screens.iter().fold(0, |mapa, s| mapa | 1usize << s),
        );
        if pedido == self.mapa.pedido {
            return;
        }
        self.mapa.pedido = pedido;
        self.mapa.pedidos += 1;
        self.mapa
            .mapeador
            .get_or_insert_with(Mapeador::novo)
            .pedir(Pedido {
                config: self.mapa.config.clone(),
                geracao: self.mapa.geracao,
                video: self.quadro.imagem.clone(),
                numero,
                screens,
                teste: self.mapa.teste,
            });
    }

    /// Recolhe os quadros que a thread de mapeamento terminou.
    pub(super) fn receber_mapa(&mut self, cx: &mut Context<Self>) {
        let Some(mapeador) = &self.mapa.mapeador else {
            return;
        };
        let Some(resultado) = mapeador.resultados.try_iter().last() else {
            return;
        };
        self.mapa.respondido = (resultado.geracao, resultado.numero);
        self.mapa.tempo.0 += resultado.ms;
        self.mapa.tempo.1 += 1;
        if resultado.geracao < self.mapa.geracao_das_screens {
            return;
        }
        // O apagão pode ter tirado o clipe enquanto o quadro era montado.
        if self.quadro.imagem.is_none() && !self.mapa.teste {
            return;
        }
        for (screen, imagem) in resultado.screens {
            self.imagens.push(imagem.clone());
            self.mapa.prontos.retain(|p| p.0 != screen);
            // No padrão de teste o quadro não muda: o número só força a troca.
            self.mapa.prontos.push((screen, imagem, resultado.numero));
        }
        self.distribuir(cx);
        cx.notify();
        self.soltar_imagens_antigas(cx);
    }

    // --- Advanced Output ------------------------------------------------

    pub(super) fn avancada(&self) -> Arc<Avancada> {
        self.mapa.config.clone()
    }

    /// Passa a usar a configuração, já valendo nas saídas.
    pub(super) fn definir_avancada(&mut self, nova: Arc<Avancada>, cx: &mut Context<Self>) {
        if *nova == *self.mapa.config {
            return;
        }
        let monitores = |c: &Avancada| c.screens.iter().map(|s| s.monitor).collect::<Vec<_>>();
        let antes = monitores(&self.mapa.config);
        let mudou_monitor = monitores(&nova) != antes;
        let mudou_total = nova.screens.len() != self.mapa.config.screens.len();
        self.mapa.config = nova;
        self.mapa.geracao += 1;
        // Os quadros prontos são por posição: não podem passar de uma screen
        // para outra, nem voltar depois que ela ficou neutra.
        if mudou_total {
            self.mapa.prontos.clear();
            self.mapa.geracao_das_screens = self.mapa.geracao;
        } else {
            let mut prontos = std::mem::take(&mut self.mapa.prontos);
            prontos.retain(|p| self.mapa.precisa_mapear(p.0));
            self.mapa.prontos = prontos;
        }
        if mudou_monitor {
            // Só os monitores recém-escolhidos abrem; desligado, nenhum.
            self.sincronizar_saidas(|m| !antes.contains(&Some(m)), cx);
            if !self.telas.is_empty() {
                self.conferir_telas(cx);
            }
        }
        self.publicar(cx);
    }

    /// Grava a configuração em uso para a próxima execução.
    pub(super) fn guardar_avancada(&self) {
        if let Some(pasta) = config::pasta_do_programa() {
            let _ = std::fs::create_dir_all(&pasta);
            let _ = config::gravar(&pasta.join("advanced.xml"), &self.mapa.config.xml());
        }
    }

    pub(super) fn alternar_teste(&mut self, cx: &mut Context<Self>) {
        self.mapa.teste = !self.mapa.teste;
        self.mapa.prontos.clear();
        self.mapa.pedido = (0, 0, 0);
        self.publicar(cx);
    }

    /// Screen que o editor quer ver montada.
    pub(super) fn prever(&mut self, screen: Option<usize>, cx: &mut Context<Self>) {
        if self.mapa.previa != screen {
            self.mapa.previa = screen;
            self.publicar(cx);
        }
    }

    /// Imagem da screen como sai, para o palco do editor, e se ela ainda é o
    /// quadro a enquadrar na composição.
    pub(super) fn previa_da(&self, screen: usize) -> (Option<Arc<RenderImage>>, bool) {
        let quadro = self.mapa.quadro_da_screen(
            screen,
            &self.quadro,
            self.apagao,
            self.opacidade_composicao,
        );
        (quadro.imagem, quadro.composicao)
    }

    /// Monitores ligados e se cada um é o da janela principal.
    pub(super) fn dispositivos(&self) -> Vec<(Monitor, bool)> {
        self.telas
            .iter()
            .map(|t| (monitor_de(t), t.da_janela))
            .collect()
    }

    pub fn editor_de(&self, janela: AnyWindowHandle) -> Option<Entity<Editor>> {
        let (handle, editor) = self.mapa.editor.as_ref()?;
        (*handle == janela).then(|| editor.clone())
    }

    pub(super) fn abrir_avancado(&mut self, cx: &mut Context<Self>) {
        if let Some((handle, _)) = &self.mapa.editor
            && handle.update(cx, |_, w, _| w.activate_window()).is_ok()
        {
            return;
        }
        let area = cx.primary_display().map_or_else(
            || Bounds::centered(None, size(px(1280.), px(720.)), cx),
            |d| area_do_editor(d.visible_bounds()),
        );
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(area)),
            titlebar: Some(TitlebarOptions {
                title: Some("Advanced Output".into()),
                ..Default::default()
            }),
            app_id: Some("openlume".into()),
            ..Default::default()
        };
        let principal = cx.entity();
        let aberta = gpui_kit::open_window(opcoes, cx, move |window, cx| {
            window.set_window_title("Advanced Output");
            cx.new(|cx| Editor::novo(principal, window, cx))
        });
        cx.spawn(async move |principal, cx| {
            let aberta = aberta.await;
            principal
                .update(cx, |p, cx| match aberta {
                    Ok(janela) => p.mapa.editor = Some(janela),
                    Err(erro) => {
                        p.aviso = Some(erro.to_string());
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod testes {
    use super::Bases;
    use super::*;

    #[test]
    fn editor_cabe_na_area_util() {
        for (l, a) in [(1024., 728.), (1366., 728.), (1920., 1040.)] {
            let area = area_do_editor(Bounds::new(point(px(0.), px(0.)), size(px(l), px(a))));
            assert!(
                area.origin.y >= px(32.) && area.bottom() <= px(a - 8.),
                "{a}"
            );
            assert!(area.origin.x >= px(8.) && area.right() <= px(l - 8.), "{l}");
        }
    }

    #[test]
    fn mapa_atrasado_sai_com_a_opacidade_da_propria_imagem() {
        let mut bases = Bases::default();
        // Uma camada com V em 10%, depois a soma (que já traz o V aplicado).
        bases.anotar(1, 0.1);
        bases.anotar(2, 1.);
        // A soma está na vez, mas o mapa ainda é do quadro direto.
        assert_eq!(bases.opacidade(1, 1., 1.), 0.1);
        assert_eq!(bases.opacidade(2, 1., 1.), 1.);
        // Caminho inverso: voltou ao direto, mapa ainda da soma.
        bases.anotar(3, 0.1);
        assert_eq!(bases.opacidade(2, 0.1, 1.), 1.);
    }

    #[test]
    fn fader_e_apagao_valem_sobre_o_mapa_atrasado() {
        let mut bases = Bases::default();
        bases.anotar(1, 1.);
        bases.anotar(2, 1.);
        assert_eq!(bases.opacidade(1, 0.5, 0.5), 0.5);
        assert_eq!(bases.opacidade(1, 0., 1.), 0.);
        // V mexido com o mesmo quadro na vez (vídeo pausado).
        bases.anotar(2, 0.3);
        assert_eq!(bases.opacidade(2, 0.3, 1.), 0.3);
    }

    #[test]
    fn lista_de_bases_nao_cresce_sem_limite() {
        let mut bases = Bases::default();
        for numero in 0..10_000 {
            bases.anotar(numero, 1.);
        }
        assert_eq!(bases.0.len(), Bases::GUARDADAS);
    }
}
