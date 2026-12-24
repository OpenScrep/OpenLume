//! Janela "Advanced Output": estado do editor e os gestos.

mod presets;
mod vista;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _, Keystroke, Modifiers,
    Pixels, Point, Subscription, Window,
};

use super::Principal;
use crate::motor::avancada::{
    Avancada, COMPOSICAO, FormaPronta, MAX_MASCARAS, MAX_PONTOS, MAX_SLICES, Mascara, Modificador,
    Monitor, Screen, Slice, modificar, proximo_nome,
};
use crate::motor::geometria::{
    Caixa, Forma, Ponto, ajustar_caixa, aresta_proxima, caixa_girada, calcular, dentro, encaixe,
    ponto,
};
use crate::motor::warp::{MAX_GRADE, mover_pontos, pontos_de_edicao};

/// Distância, em pixels da janela, para pegar uma alça ou um ponto.
const ALCANCE: f64 = 9.;
/// Distância, em pixels da janela, em que o encaixe puxa.
const IMA: f64 = 8.;
/// Recuo, em pixels da janela, dos pontos da grade que caem sob um canto.
const RECUO: f64 = 16.;
/// Quanto a alça de rotação fica acima da forma, em pixels da janela.
const BRACO: f64 = 24.;
const HISTORICO: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Aba {
    Entrada,
    Saida,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Modo {
    Transformar,
    Pontos,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Slice(usize, usize),
    Mascara(usize, usize),
}

/// Campo numérico do painel da direita.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Campo {
    X,
    Y,
    L,
    A,
    Giro,
    Largura,
    Altura,
    Opacidade,
    Brilho,
    Contraste,
    Vermelho,
    Verde,
    Azul,
    Colunas,
    Linhas,
}

const CAMPOS: [Campo; 15] = [
    Campo::X,
    Campo::Y,
    Campo::L,
    Campo::A,
    Campo::Giro,
    Campo::Largura,
    Campo::Altura,
    Campo::Opacidade,
    Campo::Brilho,
    Campo::Contraste,
    Campo::Vermelho,
    Campo::Verde,
    Campo::Azul,
    Campo::Colunas,
    Campo::Linhas,
];

/// A quem um número digitado se aplica.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Alvo {
    Screen(usize),
    Item(Item),
}

struct CampoNumerico {
    campo: Campo,
    entrada: Entity<InputState>,
    /// Texto posto pelo editor: sem mudança, não há o que aplicar.
    mostrado: String,
    /// Alvo no momento em que o campo ganhou o foco.
    alvo: Option<(Alvo, Aba)>,
}

enum Arrasto {
    Mover {
        base: Arc<Avancada>,
        inicio: Ponto,
        /// Shift sobre um item marcado: só alterna se soltar sem arrastar.
        alternar: Option<Item>,
    },
    Redimensionar {
        base: Arc<Avancada>,
        alca: (i8, i8),
    },
    Girar {
        base: Arc<Avancada>,
        centro: Ponto,
        inicio: f64,
    },
    Pontos {
        base: Arc<Avancada>,
        inicio: Ponto,
        alternar: Option<usize>,
    },
    Laco {
        inicio: Ponto,
        fim: Ponto,
        somar: bool,
    },
    Palco {
        inicio: Ponto,
        pan: Ponto,
    },
}

type Acao = Rc<dyn Fn(&mut Editor, &mut Window, &mut Context<Editor>)>;

struct Opcao {
    rotulo: String,
    marcada: bool,
    acao: Acao,
}

struct Menu {
    onde: Point<Pixels>,
    opcoes: Vec<Opcao>,
}

fn opcao(
    rotulo: impl Into<String>,
    marcada: bool,
    acao: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Opcao {
    Opcao {
        rotulo: rotulo.into(),
        marcada,
        acao: Rc::new(acao),
    }
}

#[derive(Clone, PartialEq)]
enum Pergunta {
    NomeDaScreen(usize),
    NomeDoItem(Item),
    SalvarComo,
    RenomearPreset(String),
    RemoverPreset(String),
}

struct Dialogo {
    pergunta: Pergunta,
    entrada: Entity<InputState>,
    erro: Option<String>,
    /// Nome já existente que o usuário confirmou substituir.
    substituir: Option<String>,
    _assinatura: Subscription,
}

pub struct Editor {
    principal: Entity<Principal>,
    foco: FocusHandle,
    aba: Aba,
    modo: Modo,
    screen: usize,
    /// A própria screen foi escolhida na lista (Backspace a remove).
    screen_marcada: bool,
    selecao: Vec<Item>,
    /// Pontos escolhidos do item único selecionado.
    pontos: Vec<usize>,
    zoom: f64,
    pan: Ponto,
    espaco: bool,
    arrasto: Option<Arrasto>,
    /// Máscara livre sendo clicada.
    desenhando: Option<Vec<Ponto>>,
    desfazer: Vec<Arc<Avancada>>,
    refazer: Vec<Arc<Avancada>>,
    /// Área do palco na janela, medida ao desenhar.
    palco: Rc<Cell<Bounds<Pixels>>>,
    menu: Option<Menu>,
    dialogo: Option<Dialogo>,
    campos: Vec<CampoNumerico>,
    preset: Option<String>,
    aviso: Option<String>,
    _assinaturas: Vec<Subscription>,
}

/// Pontos e giro de um item na aba pedida.
fn forma_de(config: &Avancada, item: Item, aba: Aba) -> Option<(Vec<Ponto>, f64)> {
    match item {
        Item::Slice(s, i) => {
            let slice = config.screens.get(s)?.slices.get(i)?;
            let forma = if aba == Aba::Entrada {
                &slice.entrada
            } else {
                &slice.saida
            };
            Some((forma.cantos.to_vec(), forma.giro))
        }
        Item::Mascara(s, i) => {
            let mascara = config.screens.get(s)?.mascaras.get(i)?;
            (aba == Aba::Saida).then(|| (mascara.pontos.clone(), mascara.giro))
        }
    }
}

fn definir_forma(config: &mut Avancada, item: Item, aba: Aba, pontos: &[Ponto], giro: f64) {
    match item {
        Item::Slice(s, i) => {
            let Some(slice) = config.screens.get_mut(s).and_then(|s| s.slices.get_mut(i)) else {
                return;
            };
            let forma = if aba == Aba::Entrada {
                &mut slice.entrada
            } else {
                &mut slice.saida
            };
            if let Ok(cantos) = pontos.try_into() {
                *forma = Forma { cantos, giro };
            }
        }
        Item::Mascara(s, i) => {
            if let Some(m) = config
                .screens
                .get_mut(s)
                .and_then(|s| s.mascaras.get_mut(i))
            {
                m.pontos = pontos.to_vec();
                m.giro = giro;
            }
        }
    }
}

/// A slice cujo warp o modo Edit Points mostra: só na saída.
fn slice_com_warp(config: &Avancada, item: Item, aba: Aba) -> Option<&Slice> {
    match item {
        Item::Slice(s, i) if aba == Aba::Saida => config.screens.get(s)?.slices.get(i),
        _ => None,
    }
}

/// O que o modo Edit Points edita: numa slice da saída, cantos, grade e alças;
/// no resto, os próprios pontos da forma.
fn editaveis(config: &Avancada, item: Item, aba: Aba) -> Vec<Ponto> {
    match slice_com_warp(config, item, aba) {
        Some(slice) => pontos_de_edicao(&slice.saida.cantos, &slice.warp),
        None => forma_de(config, item, aba).map_or_else(Vec::new, |f| f.0),
    }
}

fn mover_escolhidos(config: &mut Avancada, item: Item, aba: Aba, escolhidos: &[usize], d: Ponto) {
    if let Item::Slice(s, i) = item
        && aba == Aba::Saida
    {
        if let Some(slice) = config.screens.get_mut(s).and_then(|s| s.slices.get_mut(i)) {
            mover_pontos(&mut slice.saida.cantos, &mut slice.warp, escolhidos, d);
        }
        return;
    }
    if let Some((mut pontos, giro)) = forma_de(config, item, aba) {
        for &i in escolhidos {
            if let Some(q) = pontos.get_mut(i) {
                *q = q.mais(d);
            }
        }
        definir_forma(config, item, aba, &pontos, giro);
    }
}

fn mover_itens(config: &mut Avancada, itens: &[Item], aba: Aba, d: Ponto) {
    for &item in itens {
        if let Some((mut pontos, giro)) = forma_de(config, item, aba) {
            for p in &mut pontos {
                *p = p.mais(d);
            }
            definir_forma(config, item, aba, &pontos, giro);
        }
    }
}

/// Copia slices e máscaras; devolve as cópias.
fn duplicar(config: &mut Avancada, itens: &[Item]) -> Vec<Item> {
    let mut copias = Vec::new();
    for &item in itens {
        match item {
            Item::Slice(s, i) => {
                let Some(screen) = config.screens.get_mut(s) else {
                    continue;
                };
                if i >= screen.slices.len() || screen.slices.len() >= MAX_SLICES {
                    continue;
                }
                let mut copia = screen.slices[i].clone();
                copia.nome = proximo_nome("Slice", screen.slices.iter().map(|s| s.nome.as_str()));
                screen.slices.push(copia);
                copias.push(Item::Slice(s, screen.slices.len() - 1));
            }
            Item::Mascara(s, i) => {
                let Some(screen) = config.screens.get_mut(s) else {
                    continue;
                };
                if i >= screen.mascaras.len() || screen.mascaras.len() >= MAX_MASCARAS {
                    continue;
                }
                let mut copia = screen.mascaras[i].clone();
                copia.nome = proximo_nome("Mask", screen.mascaras.iter().map(|m| m.nome.as_str()));
                screen.mascaras.push(copia);
                copias.push(Item::Mascara(s, screen.mascaras.len() - 1));
            }
        }
    }
    copias
}

/// Remove os itens. Uma screen nunca fica sem slice.
fn remover(config: &mut Avancada, itens: &[Item]) {
    let mut ordem = itens.to_vec();
    ordem.sort_by_key(|i| match *i {
        Item::Slice(s, i) | Item::Mascara(s, i) => (s, i),
    });
    for item in ordem.into_iter().rev() {
        match item {
            Item::Slice(s, i) => {
                if let Some(screen) = config.screens.get_mut(s)
                    && i < screen.slices.len()
                    && screen.slices.len() > 1
                {
                    screen.slices.remove(i);
                }
            }
            Item::Mascara(s, i) => {
                if let Some(screen) = config.screens.get_mut(s)
                    && i < screen.mascaras.len()
                {
                    screen.mascaras.remove(i);
                }
            }
        }
    }
}

/// Alças de redimensionar (-1, 0, 1 em cada eixo) e a posição de cada uma.
fn alcas(pontos: &[Ponto], giro: f64) -> Vec<((i8, i8), Ponto)> {
    let caixa = caixa_girada(pontos, giro);
    let centro = caixa.centro();
    let mut alcas = Vec::with_capacity(8);
    for hy in [-1i8, 0, 1] {
        for hx in [-1i8, 0, 1] {
            if (hx, hy) != (0, 0) {
                let local = ponto(f64::from(hx) * caixa.l / 2., f64::from(hy) * caixa.a / 2.);
                alcas.push(((hx, hy), local.girado(giro).mais(centro)));
            }
        }
    }
    alcas
}

/// Caixa nova ao puxar a alça `alca` até `mouse`. Shift mantém a proporção;
/// Alt redimensiona a partir do centro.
fn caixa_puxada(
    base: Caixa,
    giro: f64,
    alca: (i8, i8),
    mouse: Ponto,
    proporcao: bool,
    do_centro: bool,
) -> Caixa {
    let centro = base.centro();
    let local = mouse.menos(centro).girado(-giro);
    let eixo = |h: i8, q: f64, tamanho: f64| {
        let (mut ini, mut fim) = (-tamanho / 2., tamanho / 2.);
        match h {
            1 => {
                fim = q.max(if do_centro { 0.5 } else { ini + 1. });
                if do_centro {
                    ini = -fim;
                }
            }
            -1 => {
                ini = q.min(if do_centro { -0.5 } else { fim - 1. });
                if do_centro {
                    fim = -ini;
                }
            }
            _ => {}
        }
        (ini, fim)
    };
    let mut x = eixo(alca.0, local.x, base.l);
    let mut y = eixo(alca.1, local.y, base.a);
    if proporcao && base.l > 0. && base.a > 0. {
        let (fx, fy) = ((x.1 - x.0) / base.l, (y.1 - y.0) / base.a);
        let f = match alca {
            (0, _) => fy,
            (_, 0) => fx,
            _ if (fx - 1.).abs() > (fy - 1.).abs() => fx,
            _ => fy,
        };
        // Mantém parada a borda oposta à alça (ou o meio).
        let escalar = |h: i8, v: (f64, f64), tamanho: f64| {
            let novo = tamanho * f;
            match h {
                1 if !do_centro => (v.0, v.0 + novo),
                -1 if !do_centro => (v.1 - novo, v.1),
                _ => (-novo / 2., novo / 2.),
            }
        };
        x = escalar(alca.0, x, base.l);
        y = escalar(alca.1, y, base.a);
    }
    let (l, a) = ((x.1 - x.0).max(1.), (y.1 - y.0).max(1.));
    let novo = ponto((x.0 + x.1) / 2., (y.0 + y.1) / 2.)
        .girado(giro)
        .mais(centro);
    Caixa {
        x: novo.x - l / 2.,
        y: novo.y - a / 2.,
        l,
        a,
    }
}

/// Deixa o deslocamento num eixo só (o de maior movimento).
fn um_eixo(d: Ponto) -> Ponto {
    if d.x.abs() >= d.y.abs() {
        ponto(d.x, 0.)
    } else {
        ponto(0., d.y)
    }
}

impl Editor {
    pub(super) fn novo(
        principal: Entity<Principal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut assinaturas = vec![cx.observe(&principal, |_, _, cx| cx.notify())];
        let campos = CAMPOS
            .into_iter()
            .map(|campo| {
                let entrada = cx.new(|cx| InputState::new(window, cx));
                assinaturas.push(cx.subscribe_in(
                    &entrada,
                    window,
                    move |e, _, evento: &InputEvent, window, cx| match evento {
                        InputEvent::Focus => e.focou(campo),
                        InputEvent::Blur => e.confirmar(campo, window, cx),
                        InputEvent::PressEnter { .. } => {
                            e.confirmar(campo, window, cx);
                            e.foco.focus(window, cx);
                        }
                        InputEvent::Change => {}
                    },
                ));
                CampoNumerico {
                    campo,
                    entrada,
                    mostrado: String::new(),
                    alvo: None,
                }
            })
            .collect();
        // Fechar a janela grava o que estiver em uso.
        assinaturas.push(cx.on_release(|e: &mut Editor, cx| {
            e.principal.read(cx).guardar_avancada();
        }));
        let foco = cx.focus_handle();
        foco.focus(window, cx);
        Editor {
            principal,
            foco,
            aba: Aba::Entrada,
            modo: Modo::Transformar,
            screen: 0,
            screen_marcada: false,
            selecao: Vec::new(),
            pontos: Vec::new(),
            zoom: 1.,
            pan: Ponto::default(),
            espaco: false,
            arrasto: None,
            desenhando: None,
            desfazer: Vec::new(),
            refazer: Vec::new(),
            palco: Rc::new(Cell::new(Bounds::default())),
            menu: None,
            dialogo: None,
            campos,
            preset: presets::lembrado(),
            aviso: None,
            _assinaturas: assinaturas,
        }
    }

    // --- Configuração ---------------------------------------------------

    fn config(&self, cx: &Context<Self>) -> Arc<Avancada> {
        self.principal.read(cx).avancada()
    }

    /// Aplica uma configuração sem mexer no histórico.
    fn usar(&mut self, nova: Arc<Avancada>, cx: &mut Context<Self>) {
        self.principal
            .update(cx, |p, cx| p.definir_avancada(nova, cx));
        self.sanear(cx);
        cx.notify();
    }

    /// Fecha um passo do desfazer e grava.
    fn registrar(&mut self, antes: Arc<Avancada>, cx: &mut Context<Self>) {
        if *antes == *self.config(cx) {
            return;
        }
        self.desfazer.push(antes);
        if self.desfazer.len() > HISTORICO {
            self.desfazer.remove(0);
        }
        self.refazer.clear();
        // Quem já mexeu na configuração viu o aviso de quando ela foi lida.
        self.principal.update(cx, |p, _| {
            p.mapa.aviso = None;
            p.guardar_avancada();
        });
    }

    fn alterar(&mut self, cx: &mut Context<Self>, mudanca: impl FnOnce(&mut Avancada)) {
        let antes = self.config(cx);
        let mut nova = (*antes).clone();
        mudanca(&mut nova);
        self.usar(Arc::new(nova), cx);
        self.registrar(antes, cx);
    }

    fn voltar(&mut self, refazer: bool, cx: &mut Context<Self>) {
        let atual = self.config(cx);
        let (de, para) = if refazer {
            (&mut self.refazer, &mut self.desfazer)
        } else {
            (&mut self.desfazer, &mut self.refazer)
        };
        let Some(outra) = de.pop() else {
            return;
        };
        para.push(atual);
        self.arrasto = None;
        self.pontos.clear();
        self.usar(outra, cx);
        self.principal.read(cx).guardar_avancada();
    }

    /// Descarta da seleção o que deixou de existir.
    fn sanear(&mut self, cx: &mut Context<Self>) {
        let config = self.config(cx);
        self.screen = self.screen.min(config.screens.len().saturating_sub(1));
        self.selecao.retain(|item| match *item {
            Item::Slice(s, i) => config.screens.get(s).is_some_and(|s| i < s.slices.len()),
            Item::Mascara(s, i) => config.screens.get(s).is_some_and(|s| i < s.mascaras.len()),
        });
        let total = self
            .unico()
            .map_or(0, |i| editaveis(&config, i, self.aba).len());
        self.pontos.retain(|&p| p < total);
    }

    fn unico(&self) -> Option<Item> {
        match self.selecao.as_slice() {
            [item] => Some(*item),
            _ => None,
        }
    }

    fn selecionar(&mut self, item: Item, somar: bool, cx: &mut Context<Self>) {
        self.screen_marcada = false;
        if somar {
            match self.selecao.iter().position(|&i| i == item) {
                Some(p) => {
                    self.selecao.remove(p);
                }
                None => self.selecao.push(item),
            }
            self.pontos.clear();
        } else if !self.selecao.contains(&item) {
            self.selecao = vec![item];
            self.pontos.clear();
        }
        let (Item::Slice(s, _) | Item::Mascara(s, _)) = item;
        self.screen = s;
        self.previa(cx);
        cx.notify();
    }

    fn selecionar_screen(&mut self, s: usize, cx: &mut Context<Self>) {
        self.screen = s;
        self.screen_marcada = true;
        self.selecao.clear();
        self.pontos.clear();
        self.desenhando = None;
        self.previa(cx);
        cx.notify();
    }

    /// Pede a imagem montada da screen que o palco mostra.
    fn previa(&mut self, cx: &mut Context<Self>) {
        let screen = (self.aba == Aba::Saida).then_some(self.screen);
        self.principal.update(cx, |p, cx| p.prever(screen, cx));
    }

    fn trocar_aba(&mut self, aba: Aba, cx: &mut Context<Self>) {
        self.aba = aba;
        self.pontos.clear();
        self.desenhando = None;
        self.arrasto = None;
        if aba == Aba::Entrada {
            self.selecao.retain(|i| matches!(i, Item::Slice(..)));
            self.modo = Modo::Transformar;
        }
        self.zoom = 1.;
        self.pan = Ponto::default();
        self.previa(cx);
        cx.notify();
    }

    // --- Palco ----------------------------------------------------------

    fn tamanho_do_palco(&self, config: &Avancada) -> (f64, f64) {
        match self.aba {
            Aba::Entrada => (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1)),
            Aba::Saida => config
                .screens
                .get(self.screen)
                .map_or((1920., 1080.), Screen::tamanho),
        }
    }

    /// Escala e canto superior esquerdo do palco, em pixels da janela.
    fn vista(&self, config: &Avancada) -> (f64, Ponto) {
        let area = self.palco.get();
        let (al, aa) = (
            f64::from(f32::from(area.size.width)),
            f64::from(f32::from(area.size.height)),
        );
        let (l, a) = self.tamanho_do_palco(config);
        let escala = ((al / l).min(aa / a) * 0.9 * self.zoom).max(1e-4);
        let origem = ponto(
            f64::from(f32::from(area.origin.x)) + (al - l * escala) / 2.,
            f64::from(f32::from(area.origin.y)) + (aa - a * escala) / 2.,
        )
        .mais(self.pan);
        (escala, origem)
    }

    fn no_palco(&self, config: &Avancada, posicao: Point<Pixels>) -> Ponto {
        let (escala, origem) = self.vista(config);
        let p = janela(posicao).menos(origem);
        ponto(p.x / escala, p.y / escala)
    }

    fn ampliar(&mut self, fator: f64, em: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        let config = self.config(cx);
        let area = self.palco.get();
        let em = em.unwrap_or(area.center());
        let preso = self.no_palco(&config, em);
        self.zoom = (self.zoom * fator).clamp(0.1, 16.);
        let (escala, origem) = self.vista(&config);
        let agora = ponto(origem.x + preso.x * escala, origem.y + preso.y * escala);
        self.pan = self.pan.mais(janela(em).menos(agora));
        cx.notify();
    }

    /// Onde cada ponto editável aparece, em pixels da screen. Os pontos da
    /// grade que caem nos quatro cantos recuam para dentro, para não ficarem
    /// escondidos sob os cantos de perspectiva.
    fn exibidos(&self, config: &Avancada, item: Item, escala: f64) -> Vec<Ponto> {
        let mut pontos = editaveis(config, item, self.aba);
        let Some(slice) = slice_com_warp(config, item, self.aba) else {
            return pontos;
        };
        let (c, l) = (slice.warp.colunas, slice.warp.linhas);
        let quinas = [0, c - 1, c * l - 1, c * (l - 1)].map(|k| 4 + k);
        let meio = quinas.iter().fold(Ponto::default(), |m, &k| {
            m.mais(ponto(pontos[k].x / 4., pontos[k].y / 4.))
        });
        for k in quinas {
            let d = meio.menos(pontos[k]);
            let n = d.x.hypot(d.y);
            if n > 0. {
                let f = (RECUO / escala).min(n / 2.) / n;
                pontos[k] = pontos[k].mais(ponto(d.x * f, d.y * f));
            }
        }
        pontos
    }

    /// Itens desenhados no palco, do de cima para o de baixo.
    fn visiveis(&self, config: &Avancada) -> Vec<Item> {
        let mut itens = Vec::new();
        let mut ordem: Vec<usize> = (0..config.screens.len()).collect();
        ordem.sort_by_key(|&s| s != self.screen);
        for s in ordem {
            if self.aba == Aba::Saida && s != self.screen {
                continue;
            }
            let screen = &config.screens[s];
            if self.aba == Aba::Saida {
                itens.extend(
                    (0..screen.mascaras.len())
                        .rev()
                        .map(|i| Item::Mascara(s, i)),
                );
            }
            itens.extend((0..screen.slices.len()).rev().map(|i| Item::Slice(s, i)));
        }
        itens
    }

    /// Bordas e centros em que um arrasto pode encaixar.
    fn alvos_de_encaixe(&self, config: &Avancada, fora: &[Item]) -> (Vec<f64>, Vec<f64>) {
        let (l, a) = self.tamanho_do_palco(config);
        let (mut xs, mut ys) = (vec![0., l / 2., l], vec![0., a / 2., a]);
        for item in self.visiveis(config) {
            if !fora.contains(&item)
                && let Some((pontos, _)) = forma_de(config, item, self.aba)
            {
                let c = Caixa::de(&pontos);
                xs.extend([c.x, c.x + c.l / 2., c.x + c.l]);
                ys.extend([c.y, c.y + c.a / 2., c.y + c.a]);
            }
        }
        (xs, ys)
    }

    // --- Mouse ----------------------------------------------------------

    fn apertar(
        &mut self,
        posicao: Point<Pixels>,
        teclas: Modifiers,
        cliques: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.foco.focus(window, cx);
        let config = self.config(cx);
        let p = self.no_palco(&config, posicao);
        let (escala, _) = self.vista(&config);
        let alcance = ALCANCE / escala;
        if self.espaco {
            self.arrasto = Some(Arrasto::Palco {
                inicio: janela(posicao),
                pan: self.pan,
            });
            return;
        }
        if let Some(pontos) = &mut self.desenhando {
            if pontos.len() >= 3 && pontos[0].distancia(p) <= alcance {
                self.fechar_mascara(cx);
            } else if pontos.len() < MAX_PONTOS {
                pontos.push(p);
                cx.notify();
            }
            return;
        }
        let somar = teclas.shift;
        // Alças e pontos do item único vêm antes dos corpos.
        if let Some(item) = self.unico()
            && let Some((pontos, giro)) = forma_de(&config, item, self.aba)
        {
            if self.modo == Modo::Pontos {
                let perto = self
                    .exibidos(&config, item, escala)
                    .iter()
                    .map(|q| q.distancia(p))
                    .enumerate()
                    .filter(|(_, d)| *d <= alcance)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
                if let Item::Mascara(..) = item
                    && cliques == 2
                {
                    self.ponto_da_mascara(item, perto, p, alcance, cx);
                    return;
                }
                // Na beira de fora da máscara, o primeiro clique do duplo não
                // pode selecionar o que está atrás.
                if let Item::Mascara(..) = item
                    && perto.is_none()
                    && !somar
                    && aresta_proxima(&pontos, p).is_some_and(|(_, d, _)| d <= alcance)
                {
                    cx.notify();
                    return;
                }
                if let Some(i) = perto {
                    let marcado = self.pontos.contains(&i);
                    if somar && !marcado {
                        self.pontos.push(i);
                    } else if !marcado {
                        self.pontos = vec![i];
                    }
                    self.arrasto = Some(Arrasto::Pontos {
                        base: config,
                        inicio: p,
                        alternar: (somar && marcado).then_some(i),
                    });
                    cx.notify();
                    return;
                }
            } else {
                let caixa = caixa_girada(&pontos, giro);
                let braco = ponto(0., -caixa.a / 2. - BRACO / escala)
                    .girado(giro)
                    .mais(caixa.centro());
                if braco.distancia(p) <= alcance {
                    let centro = caixa.centro();
                    let d = p.menos(centro);
                    self.arrasto = Some(Arrasto::Girar {
                        base: config,
                        centro,
                        inicio: d.y.atan2(d.x),
                    });
                    return;
                }
                let alca = alcas(&pontos, giro)
                    .into_iter()
                    .find(|(_, q)| q.distancia(p) <= alcance);
                if let Some((alca, _)) = alca {
                    self.arrasto = Some(Arrasto::Redimensionar { base: config, alca });
                    return;
                }
            }
        }
        let tocado = self.visiveis(&config).into_iter().find(|&item| {
            forma_de(&config, item, self.aba).is_some_and(|(pontos, _)| dentro(&pontos, p))
        });
        // Shift sobre a seleção: arrastar move tudo; só o clique alterna.
        if somar
            && self.selecao.iter().any(|&item| {
                forma_de(&config, item, self.aba).is_some_and(|(pontos, _)| dentro(&pontos, p))
            })
        {
            self.arrasto = Some(Arrasto::Mover {
                base: config,
                inicio: p,
                alternar: tocado,
            });
            cx.notify();
            return;
        }
        // O item já selecionado tem a vez, mesmo coberto por outro.
        let tocado = self
            .selecao
            .iter()
            .copied()
            .find(|&item| {
                !somar
                    && forma_de(&config, item, self.aba)
                        .is_some_and(|(pontos, _)| dentro(&pontos, p))
            })
            .or(tocado);
        match tocado {
            Some(item) => {
                self.selecionar(item, somar, cx);
                if self.selecao.contains(&item) {
                    let mut base = config;
                    // Alt arrasta uma cópia.
                    if teclas.alt && !somar {
                        let mut nova = (*base).clone();
                        let copias = duplicar(&mut nova, &self.selecao);
                        if !copias.is_empty() {
                            let antes = base.clone();
                            base = Arc::new(nova);
                            self.usar(base.clone(), cx);
                            self.registrar(antes, cx);
                            self.selecao = copias;
                        }
                    }
                    self.arrasto = Some(Arrasto::Mover {
                        base,
                        inicio: p,
                        alternar: None,
                    });
                }
            }
            None => {
                if !somar {
                    if self.modo == Modo::Transformar {
                        self.selecao.clear();
                    }
                    self.pontos.clear();
                    self.screen_marcada = false;
                }
                self.arrasto = Some(Arrasto::Laco {
                    inicio: p,
                    fim: p,
                    somar,
                });
            }
        }
        cx.notify();
    }

    fn mover(&mut self, posicao: Point<Pixels>, teclas: Modifiers, cx: &mut Context<Self>) {
        let config = self.config(cx);
        let p = self.no_palco(&config, posicao);
        let (escala, _) = self.vista(&config);
        let ima = if teclas.control || teclas.platform {
            None
        } else {
            Some(IMA / escala)
        };
        let aba = self.aba;
        match &mut self.arrasto {
            None => {
                if self.desenhando.is_some() {
                    cx.notify();
                }
            }
            Some(Arrasto::Palco { inicio, pan }) => {
                self.pan = pan.mais(janela(posicao).menos(*inicio));
                cx.notify();
            }
            Some(Arrasto::Laco { fim, .. }) => {
                *fim = p;
                cx.notify();
            }
            Some(Arrasto::Mover {
                base,
                inicio,
                alternar,
            }) => {
                if p.menos(*inicio).x.hypot(p.menos(*inicio).y) * escala >= 2. {
                    *alternar = None;
                }
                let (base, inicio) = (base.clone(), *inicio);
                let mut d = p.menos(inicio);
                // Um clique sem arrastar não move nem encaixa.
                if d.x.hypot(d.y) * escala < 2. {
                    self.usar(base, cx);
                    return;
                }
                if teclas.shift {
                    d = um_eixo(d);
                }
                if let Some(ima) = ima {
                    let todos: Vec<Ponto> = self
                        .selecao
                        .iter()
                        .filter_map(|&i| forma_de(&base, i, aba))
                        .flat_map(|f| f.0)
                        .collect();
                    let c = Caixa::de(&todos);
                    let (xs, ys) = self.alvos_de_encaixe(&base, &self.selecao);
                    if !(teclas.shift && d.x == 0.) {
                        let x = c.x + d.x;
                        d.x += encaixe(&[x, x + c.l / 2., x + c.l], &xs, ima);
                    }
                    if !(teclas.shift && d.y == 0.) {
                        let y = c.y + d.y;
                        d.y += encaixe(&[y, y + c.a / 2., y + c.a], &ys, ima);
                    }
                }
                let mut nova = (*base).clone();
                mover_itens(&mut nova, &self.selecao, aba, d);
                self.usar(Arc::new(nova), cx);
            }
            Some(Arrasto::Redimensionar { base, alca }) => {
                let (base, alca) = (base.clone(), *alca);
                let Some(item) = self.unico() else { return };
                let Some((mut pontos, giro)) = forma_de(&base, item, aba) else {
                    return;
                };
                let mut mouse = p;
                if let Some(ima) = ima
                    && giro == 0.
                {
                    let (xs, ys) = self.alvos_de_encaixe(&base, &self.selecao);
                    if alca.0 != 0 {
                        mouse.x += encaixe(&[mouse.x], &xs, ima);
                    }
                    if alca.1 != 0 {
                        mouse.y += encaixe(&[mouse.y], &ys, ima);
                    }
                }
                let caixa = caixa_puxada(
                    caixa_girada(&pontos, giro),
                    giro,
                    alca,
                    mouse,
                    teclas.shift,
                    teclas.alt,
                );
                ajustar_caixa(&mut pontos, giro, caixa);
                let mut nova = (*base).clone();
                definir_forma(&mut nova, item, aba, &pontos, giro);
                self.usar(Arc::new(nova), cx);
            }
            Some(Arrasto::Girar {
                base,
                centro,
                inicio,
            }) => {
                let (base, centro, inicio) = (base.clone(), *centro, *inicio);
                let Some(item) = self.unico() else { return };
                let Some((mut pontos, giro)) = forma_de(&base, item, aba) else {
                    return;
                };
                let d = p.menos(centro);
                let mut novo = giro + d.y.atan2(d.x) - inicio;
                if teclas.shift {
                    let passo = std::f64::consts::FRAC_PI_4;
                    novo = (novo / passo).round() * passo;
                }
                for q in &mut pontos {
                    *q = q.girado_em(centro, novo - giro);
                }
                let mut nova = (*base).clone();
                definir_forma(&mut nova, item, aba, &pontos, novo);
                self.usar(Arc::new(nova), cx);
            }
            Some(Arrasto::Pontos {
                base,
                inicio,
                alternar,
            }) => {
                if p.menos(*inicio).x.hypot(p.menos(*inicio).y) * escala >= 2. {
                    *alternar = None;
                }
                let (base, inicio) = (base.clone(), *inicio);
                let Some(item) = self.unico() else { return };
                let pontos = editaveis(&base, item, aba);
                let mut d = p.menos(inicio);
                if d.x.hypot(d.y) * escala < 2. {
                    self.usar(base, cx);
                    return;
                }
                if teclas.shift {
                    d = um_eixo(d);
                }
                if let Some(ima) = ima
                    && let [i] = self.pontos.as_slice()
                    && let Some(&q) = pontos.get(*i)
                {
                    let (xs, ys) = self.alvos_de_encaixe(&base, &self.selecao);
                    let alvo = q.mais(d);
                    d.x += encaixe(&[alvo.x], &xs, ima);
                    d.y += encaixe(&[alvo.y], &ys, ima);
                }
                let mut nova = (*base).clone();
                mover_escolhidos(&mut nova, item, aba, &self.pontos, d);
                self.usar(Arc::new(nova), cx);
            }
        }
    }

    fn soltar(&mut self, cx: &mut Context<Self>) {
        match self.arrasto.take() {
            Some(Arrasto::Mover { base, alternar, .. }) => {
                self.registrar(base, cx);
                if let Some(item) = alternar {
                    self.selecionar(item, true, cx);
                }
            }
            Some(Arrasto::Pontos { base, alternar, .. }) => {
                self.registrar(base, cx);
                if let Some(i) = alternar {
                    self.pontos.retain(|&q| q != i);
                    cx.notify();
                }
            }
            Some(Arrasto::Redimensionar { base, .. } | Arrasto::Girar { base, .. }) => {
                self.registrar(base, cx)
            }
            Some(Arrasto::Laco { inicio, fim, somar }) => {
                let config = self.config(cx);
                let area = Caixa::de(&[inicio, fim]);
                let na_area = |q: &Ponto| {
                    q.x >= area.x
                        && q.x <= area.x + area.l
                        && q.y >= area.y
                        && q.y <= area.y + area.a
                };
                if area.l > 0. || area.a > 0. {
                    if self.modo == Modo::Pontos
                        && let Some(item) = self.unico()
                        && forma_de(&config, item, self.aba).is_some()
                    {
                        if !somar {
                            self.pontos.clear();
                        }
                        // As alças Bezier não entram no laço.
                        let sem_alcas = slice_com_warp(&config, item, self.aba)
                            .map_or(MAX_PONTOS, |s| 4 + s.warp.pontos.len());
                        let pontos = editaveis(&config, item, self.aba);
                        for (i, q) in pontos.iter().enumerate().take(sem_alcas) {
                            if na_area(q) && !self.pontos.contains(&i) {
                                self.pontos.push(i);
                            }
                        }
                    } else {
                        for item in self.visiveis(&config) {
                            let Some((pontos, _)) = forma_de(&config, item, self.aba) else {
                                continue;
                            };
                            // O laço pega o que ele envolve por inteiro.
                            if pontos.iter().all(na_area) && !self.selecao.contains(&item) {
                                self.selecao.push(item);
                            }
                        }
                    }
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    /// Duplo clique em modo de pontos: remove o ponto ou cria um na aresta.
    fn ponto_da_mascara(
        &mut self,
        item: Item,
        perto: Option<usize>,
        p: Ponto,
        alcance: f64,
        cx: &mut Context<Self>,
    ) {
        let config = self.config(cx);
        let Some((mut pontos, giro)) = forma_de(&config, item, self.aba) else {
            return;
        };
        match perto {
            Some(i) if pontos.len() > 3 => {
                pontos.remove(i);
            }
            Some(_) => return,
            None => match aresta_proxima(&pontos, p) {
                Some((i, d, q)) if d <= alcance && pontos.len() < MAX_PONTOS => {
                    pontos.insert(i + 1, q);
                }
                _ => return,
            },
        }
        self.arrasto = None;
        self.pontos.clear();
        self.alterar(cx, |c| definir_forma(c, item, Aba::Saida, &pontos, giro));
    }

    // --- Comandos -------------------------------------------------------

    fn nova_mascara(&mut self, forma: Option<FormaPronta>, cx: &mut Context<Self>) {
        let Some(forma) = forma else {
            self.desenhando = Some(Vec::new());
            self.selecao.clear();
            self.screen_marcada = false;
            cx.notify();
            return;
        };
        let config = self.config(cx);
        let (l, a) = self.tamanho_do_palco(&config);
        self.incluir_mascara(forma.pontos(l, a), cx);
    }

    fn fechar_mascara(&mut self, cx: &mut Context<Self>) {
        if let Some(pontos) = self.desenhando.take()
            && pontos.len() >= 3
        {
            self.incluir_mascara(pontos, cx);
        }
        cx.notify();
    }

    fn incluir_mascara(&mut self, pontos: Vec<Ponto>, cx: &mut Context<Self>) {
        let s = self.screen;
        let mut criada = None;
        self.alterar(cx, |c| {
            if let Some(screen) = c.screens.get_mut(s)
                && screen.mascaras.len() < MAX_MASCARAS
            {
                let nome = proximo_nome("Mask", screen.mascaras.iter().map(|m| m.nome.as_str()));
                screen.mascaras.push(Mascara {
                    nome,
                    pontos,
                    giro: 0.,
                    invertida: false,
                });
                criada = Some(Item::Mascara(s, screen.mascaras.len() - 1));
            }
        });
        if let Some(item) = criada {
            self.selecao.clear();
            self.selecionar(item, false, cx);
        }
    }

    fn nova_slice(&mut self, s: usize, cx: &mut Context<Self>) {
        let mut criada = None;
        self.alterar(cx, |c| {
            if let Some(screen) = c.screens.get_mut(s) {
                criada = screen.nova_slice().map(|i| Item::Slice(s, i));
                screen.recolhida = false;
            }
        });
        if let Some(item) = criada {
            self.selecao.clear();
            self.selecionar(item, false, cx);
        }
    }

    /// Screen nova; `em_monitor` a leva para um monitor livre, se houver.
    fn nova_screen(&mut self, em_monitor: bool, cx: &mut Context<Self>) {
        let livre = em_monitor
            .then(|| {
                let config = self.config(cx);
                self.principal
                    .read(cx)
                    .dispositivos()
                    .into_iter()
                    .find(|(m, principal)| {
                        !principal && config.screens.iter().all(|s| s.monitor != Some(*m))
                    })
                    .map(|(m, _)| m)
            })
            .flatten();
        let mut criada = None;
        self.alterar(cx, |c| {
            if let Some(s) = c.nova_screen() {
                if livre.is_some() {
                    c.escolher_monitor(s, livre);
                }
                criada = Some(s);
            }
        });
        if let Some(s) = criada {
            self.selecionar_screen(s, cx);
        }
        self.aviso = (em_monitor && livre.is_none())
            .then(|| "No free display: the new screen is Virtual.".to_string());
    }

    fn remover_screen(&mut self, s: usize, cx: &mut Context<Self>) {
        self.selecao.clear();
        self.alterar(cx, |c| {
            if c.screens.len() > 1 && s < c.screens.len() {
                c.screens.remove(s);
            }
        });
        self.screen = self.screen.min(self.config(cx).screens.len() - 1);
        self.screen_marcada = false;
        self.previa(cx);
    }

    fn apagar(&mut self, cx: &mut Context<Self>) {
        if self.desenhando.take().is_some() {
            cx.notify();
            return;
        }
        // Pontos de uma máscara: saem só eles, sobrando ao menos três.
        if self.modo == Modo::Pontos
            && !self.pontos.is_empty()
            && let Some(item @ Item::Mascara(..)) = self.unico()
            && let Some((pontos, giro)) = forma_de(&self.config(cx), item, self.aba)
        {
            let restam: Vec<Ponto> = pontos
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.pontos.contains(i))
                .map(|(_, p)| *p)
                .collect();
            if restam.len() >= 3 {
                self.pontos.clear();
                self.alterar(cx, |c| definir_forma(c, item, Aba::Saida, &restam, giro));
            }
            return;
        }
        if !self.selecao.is_empty() {
            let itens = std::mem::take(&mut self.selecao);
            self.pontos.clear();
            self.alterar(cx, |c| remover(c, &itens));
        } else if self.screen_marcada {
            self.remover_screen(self.screen, cx);
        }
    }

    fn duplicar_selecao(&mut self, cx: &mut Context<Self>) {
        let itens = self.selecao.clone();
        let mut copias = Vec::new();
        self.alterar(cx, |c| copias = duplicar(c, &itens));
        if !copias.is_empty() {
            self.selecao = copias;
            self.pontos.clear();
        }
    }

    fn empurrar(&mut self, d: Ponto, cx: &mut Context<Self>) {
        let aba = self.aba;
        let itens = self.selecao.clone();
        let pontos = self.pontos.clone();
        let unico = self.unico();
        let em_pontos = self.modo == Modo::Pontos && !pontos.is_empty();
        self.alterar(cx, |c| match unico {
            Some(item) if em_pontos => mover_escolhidos(c, item, aba, &pontos, d),
            _ => mover_itens(c, &itens, aba, d),
        });
    }

    fn mudar_warp(
        &mut self,
        s: usize,
        i: usize,
        mudanca: impl FnOnce(&mut Slice),
        cx: &mut Context<Self>,
    ) {
        // Os índices dos pontos escolhidos mudam de sentido com a grade.
        self.pontos.clear();
        self.alterar(cx, |c| {
            if let Some(x) = c.screens.get_mut(s).and_then(|s| s.slices.get_mut(i)) {
                mudanca(x);
            }
        });
    }

    fn modificar_selecao(&mut self, acao: Modificador, cx: &mut Context<Self>) {
        let aba = self.aba;
        let itens = self.selecao.clone();
        self.alterar(cx, |c| {
            for item in itens {
                let Item::Slice(s, i) = item else { continue };
                let Some(screen) = c.screens.get_mut(s) else {
                    continue;
                };
                let tamanho = match aba {
                    Aba::Entrada => (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1)),
                    Aba::Saida => screen.tamanho(),
                };
                if let Some(slice) = screen.slices.get_mut(i) {
                    let forma = if aba == Aba::Entrada {
                        &mut slice.entrada
                    } else {
                        &mut slice.saida
                    };
                    modificar(forma, acao, tamanho);
                }
            }
        });
    }

    /// A entrada passa a ter a forma da saída, na escala da composição.
    fn igualar_a_saida(&mut self, cx: &mut Context<Self>) {
        let itens = self.selecao.clone();
        self.alterar(cx, |c| {
            for item in itens {
                let Item::Slice(s, i) = item else { continue };
                let Some(screen) = c.screens.get_mut(s) else {
                    continue;
                };
                let (l, a) = screen.tamanho();
                if let Some(slice) = screen.slices.get_mut(i) {
                    let mut forma = slice.saida;
                    forma.escalar(f64::from(COMPOSICAO.0) / l, f64::from(COMPOSICAO.1) / a);
                    slice.entrada = forma;
                }
            }
        });
    }

    /// Traz para a frente (`+1`) ou manda para trás (`-1`).
    fn reordenar(&mut self, passo: isize, cx: &mut Context<Self>) {
        let Some(Item::Slice(s, i)) = self.unico() else {
            return;
        };
        let total = self.config(cx).screens[s].slices.len();
        let novo = i.saturating_add_signed(passo).min(total - 1);
        if novo != i {
            self.alterar(cx, |c| {
                c.mover_slice((s, i), (s, novo));
            });
            self.selecao = vec![Item::Slice(s, novo)];
        }
    }

    /// Slice arrastada na lista até outra posição ou screen.
    fn mover_na_lista(&mut self, de: (usize, usize), para: (usize, usize), cx: &mut Context<Self>) {
        let mut moveu = false;
        self.alterar(cx, |c| moveu = c.mover_slice(de, para));
        if moveu {
            let total = self.config(cx).screens[para.0].slices.len();
            self.selecao.clear();
            self.selecionar(Item::Slice(para.0, para.1.min(total - 1)), false, cx);
        }
    }

    // --- Teclado --------------------------------------------------------

    fn digitando(&self, window: &Window, cx: &Context<Self>) -> bool {
        self.dialogo.is_some()
            || self
                .campos
                .iter()
                .any(|c| c.entrada.focus_handle(cx).is_focused(window))
    }

    /// Atalhos da janela; devolve se a tecla foi usada.
    pub fn tecla(
        &mut self,
        tecla: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let comando = tecla.modifiers.control || tecla.modifiers.platform;
        let shift = tecla.modifiers.shift;
        let chave = tecla.key.to_ascii_lowercase();
        if comando && shift && chave == "d" {
            let principal = self.principal.clone();
            cx.defer(move |cx| principal.update(cx, |p, cx| p.fechar_saida(cx)));
            return true;
        }
        if chave == "escape" {
            if self.dialogo.take().is_some()
                || self.menu.take().is_some()
                || self.desenhando.take().is_some()
            {
                self.foco.focus(window, cx);
                cx.notify();
                return true;
            }
            if !self.digitando(window, cx) {
                self.selecao.clear();
                self.pontos.clear();
                self.screen_marcada = false;
                cx.notify();
                return true;
            }
            self.foco.focus(window, cx);
            return true;
        }
        if self.digitando(window, cx) {
            return false;
        }
        let passo = if shift { 10. } else { 1. };
        match chave.as_str() {
            "z" if comando => self.voltar(shift, cx),
            "y" if comando => self.voltar(true, cx),
            "d" if comando => self.duplicar_selecao(cx),
            "=" | "+" if comando => self.ampliar(1.25, None, cx),
            "-" if comando => self.ampliar(0.8, None, cx),
            "0" if comando => {
                self.zoom = 1.;
                self.pan = Ponto::default();
            }
            "backspace" | "delete" => self.apagar(cx),
            "enter" if self.desenhando.is_some() => self.fechar_mascara(cx),
            "left" => self.empurrar(ponto(-passo, 0.), cx),
            "right" => self.empurrar(ponto(passo, 0.), cx),
            "up" => self.empurrar(ponto(0., -passo), cx),
            "down" => self.empurrar(ponto(0., passo), cx),
            "space" => self.espaco = true,
            _ => return false,
        }
        cx.notify();
        true
    }

    // --- Campos numéricos -----------------------------------------------

    fn alvo_de(&self, campo: Campo) -> Option<Alvo> {
        let da_screen = matches!(campo, Campo::Largura | Campo::Altura | Campo::Opacidade);
        match self.selecao.first() {
            Some(&item) if !da_screen => Some(Alvo::Item(item)),
            Some(_) => None,
            None => Some(Alvo::Screen(self.screen)),
        }
    }

    /// Valor atual do campo para o alvo; `None` se o campo não se aplica.
    fn valor(config: &Avancada, alvo: Alvo, aba: Aba, campo: Campo) -> Option<f64> {
        let cor = |c: &crate::motor::avancada::Cor| match campo {
            Campo::Brilho => Some(c.brilho),
            Campo::Contraste => Some(c.contraste),
            Campo::Vermelho => Some(c.vermelho),
            Campo::Verde => Some(c.verde),
            Campo::Azul => Some(c.azul),
            _ => None,
        };
        match alvo {
            Alvo::Screen(s) => {
                let screen = config.screens.get(s)?;
                match campo {
                    Campo::Largura => Some(f64::from(screen.largura)),
                    Campo::Altura => Some(f64::from(screen.altura)),
                    Campo::Opacidade => Some(screen.opacidade),
                    _ => cor(&screen.cor),
                }
            }
            Alvo::Item(item) if matches!(campo, Campo::Colunas | Campo::Linhas) => {
                let warp = &slice_com_warp(config, item, aba)?.warp;
                Some(if campo == Campo::Colunas {
                    warp.colunas as f64
                } else {
                    warp.linhas as f64
                })
            }
            Alvo::Item(item) => {
                let (pontos, giro) = forma_de(config, item, aba)?;
                let caixa = caixa_girada(&pontos, giro);
                match campo {
                    Campo::X => Some(caixa.x),
                    Campo::Y => Some(caixa.y),
                    Campo::L => Some(caixa.l),
                    Campo::A => Some(caixa.a),
                    Campo::Giro => Some(giro.to_degrees()),
                    _ => match item {
                        Item::Slice(s, i) if aba == Aba::Saida => {
                            cor(&config.screens[s].slices[i].cor)
                        }
                        _ => None,
                    },
                }
            }
        }
    }

    fn definir_valor(config: &mut Avancada, alvo: Alvo, aba: Aba, campo: Campo, v: f64) {
        let cor = |c: &mut crate::motor::avancada::Cor| {
            let v = v.clamp(-100., 100.);
            match campo {
                Campo::Brilho => c.brilho = v,
                Campo::Contraste => c.contraste = v,
                Campo::Vermelho => c.vermelho = v,
                Campo::Verde => c.verde = v,
                Campo::Azul => c.azul = v,
                _ => {}
            }
        };
        match alvo {
            Alvo::Screen(s) => {
                let Some(screen) = config.screens.get_mut(s) else {
                    return;
                };
                let lado = v.round().clamp(0., 100_000.) as u32;
                match campo {
                    Campo::Largura if screen.monitor.is_none() => {
                        screen.redimensionar(lado, screen.altura)
                    }
                    Campo::Altura if screen.monitor.is_none() => {
                        screen.redimensionar(screen.largura, lado)
                    }
                    Campo::Opacidade => screen.opacidade = v.clamp(0., 100.),
                    _ => cor(&mut screen.cor),
                }
            }
            Alvo::Item(item @ Item::Slice(s, i))
                if matches!(campo, Campo::Colunas | Campo::Linhas) =>
            {
                if slice_com_warp(config, item, aba).is_none() {
                    return;
                }
                let warp = &mut config.screens[s].slices[i].warp;
                let n = v.round().clamp(0., MAX_GRADE as f64) as usize;
                if campo == Campo::Colunas {
                    warp.dividir(n, warp.linhas);
                } else {
                    warp.dividir(warp.colunas, n);
                }
            }
            Alvo::Item(item) => {
                let Some((mut pontos, giro)) = forma_de(config, item, aba) else {
                    return;
                };
                let mut caixa = caixa_girada(&pontos, giro);
                let v_posicao = v.clamp(-32_000., 32_000.);
                match campo {
                    Campo::X => caixa.x = v_posicao,
                    Campo::Y => caixa.y = v_posicao,
                    Campo::L => caixa.l = v.clamp(1., 32_000.),
                    Campo::A => caixa.a = v.clamp(1., 32_000.),
                    Campo::Giro => {
                        let novo = (v % 360.).to_radians();
                        let centro = caixa.centro();
                        for p in &mut pontos {
                            *p = p.girado_em(centro, novo - giro);
                        }
                        definir_forma(config, item, aba, &pontos, novo);
                        return;
                    }
                    _ => {
                        if let Item::Slice(s, i) = item {
                            cor(&mut config.screens[s].slices[i].cor);
                        }
                        return;
                    }
                }
                ajustar_caixa(&mut pontos, giro, caixa);
                definir_forma(config, item, aba, &pontos, giro);
            }
        }
    }

    fn focou(&mut self, campo: Campo) {
        let alvo = self.alvo_de(campo).map(|a| (a, self.aba));
        if let Some(c) = self.campos.iter_mut().find(|c| c.campo == campo) {
            c.alvo = alvo;
        }
    }

    fn confirmar(&mut self, campo: Campo, window: &mut Window, cx: &mut Context<Self>) {
        let Some(c) = self.campos.iter_mut().find(|c| c.campo == campo) else {
            return;
        };
        let texto = c.entrada.read(cx).value().to_string();
        if texto == c.mostrado {
            return;
        }
        let Some((alvo, aba)) = c.alvo else {
            return;
        };
        match calcular(&texto) {
            Some(v) => {
                c.mostrado = texto;
                self.aviso = None;
                if matches!(campo, Campo::Colunas | Campo::Linhas) {
                    self.pontos.clear();
                }
                self.alterar(cx, |config| {
                    Self::definir_valor(config, alvo, aba, campo, v)
                });
            }
            None => self.aviso = Some(format!("Not a number: {texto}")),
        }
        // Mostra o valor que valeu, já calculado.
        self.atualizar_campos(true, window, cx);
        cx.notify();
    }

    fn atualizar_campos(&mut self, todos: bool, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.config(cx);
        for i in 0..self.campos.len() {
            let campo = self.campos[i].campo;
            if !todos && self.campos[i].entrada.focus_handle(cx).is_focused(window) {
                continue;
            }
            let texto = self
                .alvo_de(campo)
                .and_then(|a| Self::valor(&config, a, self.aba, campo))
                .map(numero)
                .unwrap_or_default();
            let c = &mut self.campos[i];
            c.mostrado = texto.clone();
            if c.entrada.read(cx).value() != texto.as_str() {
                c.entrada.update(cx, |e, cx| e.set_value(texto, window, cx));
            }
        }
    }
}

/// Até duas casas, sem zeros sobrando.
fn numero(v: f64) -> String {
    let v = (v * 100.).round() / 100.;
    // Evita "-0".
    format!("{}", if v == 0. { 0. } else { v })
}

fn janela(p: Point<Pixels>) -> Ponto {
    ponto(f64::from(f32::from(p.x)), f64::from(f32::from(p.y)))
}

/// Para o `Monitor` de cada screen na lista de dispositivos.
fn rotulo_do_monitor(m: &Monitor) -> String {
    format!("{}x{} at {},{}", m.largura, m.altura, m.x, m.y)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn puxa_a_alca_com_e_sem_modificadores() {
        let base = Caixa {
            x: 0.,
            y: 0.,
            l: 100.,
            a: 50.,
        };
        let livre = caixa_puxada(base, 0., (1, 1), ponto(200., 60.), false, false);
        assert_eq!((livre.x, livre.y, livre.l, livre.a), (0., 0., 200., 60.));
        let proporcao = caixa_puxada(base, 0., (1, 1), ponto(200., 60.), true, false);
        assert_eq!((proporcao.x, proporcao.l, proporcao.a), (0., 200., 100.));
        let centro = caixa_puxada(base, 0., (1, 0), ponto(150., 25.), false, true);
        assert_eq!((centro.x, centro.l, centro.a), (-50., 200., 50.));
        let minimo = caixa_puxada(base, 0., (1, 1), ponto(-500., -500.), false, false);
        assert_eq!((minimo.l, minimo.a), (1., 1.));
    }

    #[test]
    fn duplica_e_remove_sem_deixar_screen_vazia() {
        let mut config = Avancada::default();
        let copias = duplicar(&mut config, &[Item::Slice(0, 0)]);
        assert_eq!(copias, [Item::Slice(0, 1)]);
        assert_eq!(config.screens[0].slices[1].nome, "Slice 2");
        remover(&mut config, &[Item::Slice(0, 0), Item::Slice(0, 1)]);
        assert_eq!(config.screens[0].slices.len(), 1);
    }

    #[test]
    fn campo_numerico_define_caixa_e_cor() {
        let mut config = Avancada::default();
        let alvo = Alvo::Item(Item::Slice(0, 0));
        let largura = calcular("1920/3").unwrap();
        Editor::definir_valor(&mut config, alvo, Aba::Saida, Campo::L, largura);
        assert_eq!(
            Editor::valor(&config, alvo, Aba::Saida, Campo::L),
            Some(640.)
        );
        Editor::definir_valor(&mut config, alvo, Aba::Saida, Campo::Brilho, 500.);
        assert_eq!(config.screens[0].slices[0].cor.brilho, 100.);
    }
}
