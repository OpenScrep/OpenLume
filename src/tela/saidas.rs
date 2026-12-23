//! Janelas de saída, mapeamento do Advanced Output e a configuração em uso.

use std::sync::Arc;

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, Entity, RenderImage, TitlebarOptions,
    WindowBounds, WindowHandle, WindowOptions, point, px, size,
};

use super::Principal;
use super::avancado::Editor;
use super::saida::{Quadro, Saida};
use crate::config;
use crate::motor::avancada::{Avancada, Monitor};
use crate::motor::mapa::{Mapeador, Pedido};
use crate::motor::reproducao::Contador;
use crate::motor::telas::{self, Tela};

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
            pedido: (0, 0, 0),
            respondido: (0, 0),
            pedidos: 0,
            tempo: (0., 0),
            editor: None,
            aviso: None,
            previa: None,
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
        self.pedidos > 0 && self.respondido != (self.pedido.0, self.pedido.1)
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

    pub fn contar_em(&self, contador: Contador, cx: &mut Context<Principal>) {
        if let Some(janela) = self.janelas.first() {
            janela
                .handle
                .update(cx, |saida, _, _| saida.contador = contador)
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
    fn quadro_da_screen(&self, screen: usize, original: &Quadro, apagao: bool) -> Quadro {
        if !self.precisa_mapear(screen) {
            return original.clone();
        }
        let pronto = self.prontos.iter().find(|(s, _, _)| *s == screen);
        Quadro {
            imagem: pronto.map(|p| p.1.clone()),
            numero: pronto.map_or(0, |p| p.2),
            // O padrão de teste aparece mesmo sem clipe no ar.
            opacidade: match self.teste {
                true if apagao => 0.,
                true => 1.,
                false => original.opacidade,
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

pub(super) fn monitor_de(tela: &Tela) -> Monitor {
    Monitor {
        x: tela.x.round() as i32,
        y: tela.y.round() as i32,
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
        // Monitor desconectado: a screen vira Virtual, sem travar.
        if !self.telas.is_empty() {
            let presentes: Vec<Monitor> = self.telas.iter().map(monitor_de).collect();
            let mut nova = (*self.mapa.config).clone();
            let perdidas = nova.conferir_monitores(&presentes);
            if !perdidas.is_empty() {
                self.mapa.aviso = Some(format!(
                    "{} {}",
                    self.t(
                        "Monitor ausente. Screen agora é Virtual:",
                        "Missing display. Screen is now Virtual:"
                    ),
                    perdidas.join(", ")
                ));
                self.definir_avancada(Arc::new(nova), cx);
                self.guardar_avancada();
            }
        }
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
        let meu = self.telas.iter().find(|t| t.da_janela).map(monitor_de);
        self.sincronizar_saidas(meu, cx);
    }

    /// Abre e fecha janelas para que cada screen ligada a um monitor o ocupe.
    fn sincronizar_saidas(&mut self, pular: Option<Monitor>, cx: &mut Context<Self>) {
        let querem: Vec<Monitor> = if self.mapa.desligadas || !self.mapa.posicionavel {
            Vec::new()
        } else {
            self.mapa
                .config
                .screens
                .iter()
                .filter_map(|s| s.monitor)
                .filter(|&m| Some(m) != pular)
                .collect()
        };
        let mut fechar = Vec::new();
        self.mapa.janelas.retain(|j| {
            let fica = j.manual || j.alvo.is_some_and(|m| querem.contains(&m));
            if !fica {
                fechar.push(j.handle);
            }
            fica
        });
        for handle in fechar {
            handle.update(cx, |_, w, _| w.remove_window()).ok();
        }
        for monitor in querem {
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
            self.sincronizar_saidas(None, cx);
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
        self.sincronizar_saidas(None, cx);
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
        let quadro = self
            .mapa
            .quadro_da_screen(screen, &self.quadro, self.apagao);
        let contador = self
            .no_ar
            .as_ref()
            .map(|a| a.reproducao.contador.clone())
            .unwrap_or_default();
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
                contador,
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
        self.pedir_mapa();
        let mut com_saida = false;
        for i in 0..self.mapa.janelas.len() {
            let screen = self.mapa.screen_de(self.mapa.janelas[i].alvo);
            let quadro = self
                .mapa
                .quadro_da_screen(screen, &self.quadro, self.apagao);
            let janela = &mut self.mapa.janelas[i];
            let copia = quadro.clone();
            let entregue = janela
                .handle
                .update(cx, |saida, _, cx| {
                    let igual = saida.quadro.numero == copia.numero
                        && saida.quadro.opacidade == copia.opacidade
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
            screens.len() + screens.iter().sum::<usize>() * 64,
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
        let mudou_monitor = monitores(&nova) != monitores(&self.mapa.config);
        let total = nova.screens.len();
        self.mapa.config = nova;
        self.mapa.geracao += 1;
        self.mapa.prontos.retain(|p| p.0 < total);
        if mudou_monitor {
            self.mapa.desligadas = false;
            self.sincronizar_saidas(None, cx);
        }
        self.publicar(cx);
    }

    /// Grava a configuração em uso para a próxima execução.
    pub(super) fn guardar_avancada(&self) {
        if let Some(pasta) = config::pasta_do_programa() {
            let _ = std::fs::create_dir_all(&pasta);
            let _ = std::fs::write(pasta.join("advanced.xml"), self.mapa.config.xml());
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

    /// Imagem da screen como sai, para o palco do editor.
    pub(super) fn previa_da(&self, screen: usize) -> Option<Arc<RenderImage>> {
        self.mapa
            .quadro_da_screen(screen, &self.quadro, self.apagao)
            .imagem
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
        let tela = cx
            .primary_display()
            .map(|d| d.bounds().size)
            .unwrap_or(size(px(1280.), px(800.)));
        let area = Bounds::centered(
            None,
            size(tela.width.min(px(1440.)), tela.height.min(px(860.))),
            cx,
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
