//! Desenho da janela "Advanced Output".

use std::sync::Arc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, ClickEvent, ContentMask, Context, DispatchPhase,
    Entity, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder, Pixels, Point, Render,
    RenderImage, ScrollEvent, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    TextAlign, TextRun, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px, rgb,
    rgba, size,
};

use super::super::tema::*;
use super::presets::listar;
use super::{
    Aba, Arrasto, BRACO, Campo, Editor, Item, Menu, Modo, Opcao, Pergunta, alcas, forma_de, opcao,
    rotulo_do_monitor, slice_com_warp,
};
use crate::motor::avancada::{Avancada, FormaPronta, Modificador, Slice, area_da_composicao};
use crate::motor::geometria::{Ponto, Projecao, caixa_girada, dentro, ponto};
use crate::motor::warp::{ModoWarp, Warp};

/// Botão liga/desliga de uma slice: rótulo, estado e o que troca.
type Chave = (&'static str, bool, fn(&mut Slice));

/// Slice arrastada na lista.
#[derive(Clone)]
struct ArrastoDaLista {
    de: (usize, usize),
    nome: SharedString,
}

impl Render for ArrastoDaLista {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .bg(rgb(CONTROLE))
            .border_1()
            .border_color(rgb(SELECAO))
            .text_color(rgb(TEXTO))
            .text_size(px(12.))
            .child(self.nome.clone())
    }
}

fn botao(id: impl Into<SharedString>, rotulo: impl Into<SharedString>) -> Stateful<gpui_kit::Div> {
    div()
        .id(id.into())
        .flex_none()
        .px_2()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .bg(rgb(CONTROLE))
        .border_1()
        .border_color(rgb(CONTROLE))
        .hover(|s| s.border_color(rgb(TEXTO)))
        .child(rotulo.into())
}

fn marcavel(
    id: impl Into<SharedString>,
    rotulo: impl Into<SharedString>,
    ligado: bool,
) -> Stateful<gpui_kit::Div> {
    botao(id, rotulo).when(ligado, |d| {
        d.border_color(rgb(SELECAO)).text_color(rgb(SELECAO))
    })
}

/// Opções do botão direito numa screen.
fn opcoes_da_screen(e: &Editor, s: usize, cx: &Context<Editor>) -> Vec<Opcao> {
    let config = e.config(cx);
    let Some(screen) = config.screens.get(s) else {
        return Vec::new();
    };
    let mut opcoes = opcoes_de_dispositivo(e, s, cx);
    opcoes.push(opcao("Add Slice", false, move |e, _, cx| {
        e.nova_slice(s, cx)
    }));
    opcoes.push(opcao(
        if screen.ligada { "Turn Off" } else { "Turn On" },
        false,
        move |e, _, cx| e.alternar_screen(s, cx),
    ));
    opcoes.push(opcao("Rename", false, move |e, w, cx| {
        e.perguntar(Pergunta::NomeDaScreen(s), w, cx)
    }));
    if config.screens.len() > 1 {
        opcoes.push(opcao("Remove", false, move |e, _, cx| {
            e.remover_screen(s, cx)
        }));
    }
    opcoes
}

/// Monitores e "Virtual".
fn opcoes_de_dispositivo(e: &Editor, s: usize, cx: &Context<Editor>) -> Vec<Opcao> {
    let atual = e.config(cx).screens.get(s).and_then(|s| s.monitor);
    let mut opcoes: Vec<Opcao> = e
        .principal
        .read(cx)
        .dispositivos()
        .into_iter()
        .enumerate()
        .map(|(i, (monitor, principal))| {
            let rotulo = format!(
                "Display {}: {}{}",
                i + 1,
                rotulo_do_monitor(&monitor),
                if principal { " (main)" } else { "" }
            );
            opcao(rotulo, atual == Some(monitor), move |e, _, cx| {
                e.alterar(cx, |c| c.escolher_monitor(s, Some(monitor)));
                e.principal
                    .update(cx, |p, cx| p.ligar_saida_em(monitor, cx));
            })
        })
        .collect();
    opcoes.push(opcao("Virtual", atual.is_none(), move |e, _, cx| {
        e.alterar(cx, |c| c.escolher_monitor(s, None))
    }));
    opcoes
}

/// Opções do botão direito numa slice ou máscara já selecionada.
fn opcoes_do_item(item: Item) -> Vec<Opcao> {
    let mut opcoes = Vec::new();
    if let Item::Slice(..) = item {
        for (rotulo, acao) in [
            ("Center X", Modificador::CentroX),
            ("Center Y", Modificador::CentroY),
            ("Mirror X", Modificador::EspelhoX),
            ("Mirror Y", Modificador::EspelhoY),
            ("Left Half", Modificador::MetadeEsquerda),
            ("Right Half", Modificador::MetadeDireita),
            ("Bottom Half", Modificador::MetadeDeBaixo),
            ("Top Half", Modificador::MetadeDeCima),
            ("Whole Area", Modificador::AreaToda),
        ] {
            opcoes.push(opcao(rotulo, false, move |e, _, cx| {
                e.modificar_selecao(acao, cx)
            }));
        }
        opcoes.push(opcao("Bring Forwards", false, |e, _, cx| {
            e.reordenar(1, cx)
        }));
        opcoes.push(opcao("Bring Backwards", false, |e, _, cx| {
            e.reordenar(-1, cx)
        }));
        opcoes.push(opcao("Match Output Shape", false, |e, _, cx| {
            e.igualar_a_saida(cx)
        }));
    }
    opcoes.push(opcao("Duplicate", false, |e, _, cx| e.duplicar_selecao(cx)));
    opcoes.push(opcao("Rename", false, move |e, w, cx| {
        e.perguntar(Pergunta::NomeDoItem(item), w, cx)
    }));
    opcoes.push(opcao("Remove", false, |e, _, cx| e.apagar(cx)));
    opcoes
}

// --- Palco ---------------------------------------------------------------

/// Contorno de uma forma, já em pixels da janela.
struct Traco {
    pontos: Vec<Point<Pixels>>,
    cor: u32,
    largura: f32,
    fechado: bool,
    nome: Option<SharedString>,
}

struct Desenho {
    fundo: Bounds<Pixels>,
    area_da_imagem: Bounds<Pixels>,
    imagem: Option<Arc<RenderImage>>,
    tracos: Vec<Traco>,
    /// Alças e pontos: posição, se está escolhido e o lado do quadrado.
    alcas: Vec<(Point<Pixels>, bool, f32)>,
}

fn contorno(window: &mut Window, pontos: &[Point<Pixels>], largura: f32, cor: u32, fechado: bool) {
    let Some((&primeiro, resto)) = pontos.split_first() else {
        return;
    };
    let mut caminho = PathBuilder::stroke(px(largura));
    caminho.move_to(primeiro);
    for &p in resto {
        caminho.line_to(p);
    }
    if fechado {
        caminho.close();
    }
    if let Ok(caminho) = caminho.build() {
        window.paint_path(caminho, rgb(cor));
    }
}

fn texto(window: &mut Window, cx: &mut App, onde: Point<Pixels>, nome: SharedString, cor: u32) {
    let corrida = TextRun {
        len: nome.len(),
        font: window.text_style().font(),
        color: rgb(cor).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let linha = window
        .text_system()
        .shape_line(nome, px(11.), &[corrida], None);
    let _ = linha.paint(onde, px(14.), TextAlign::Left, None, window, cx);
}

fn pintar(area: Bounds<Pixels>, desenho: Desenho, window: &mut Window, cx: &mut App) {
    window.paint_quad(fill(area, rgb(FUNDO)));
    window.paint_quad(fill(desenho.fundo, rgb(0x000000)));
    if let Some(imagem) = desenho.imagem {
        // A imagem cabe no palco na proporção dela, como na saída.
        let medida = imagem.size(0);
        let (l, a) = (medida.width.0 as f32, medida.height.0 as f32);
        let palco = desenho.area_da_imagem;
        let escala = (f32::from(palco.size.width) / l).min(f32::from(palco.size.height) / a);
        let (l, a) = (px(l * escala), px(a * escala));
        let canto = point(
            palco.origin.x + (palco.size.width - l) * 0.5,
            palco.origin.y + (palco.size.height - a) * 0.5,
        );
        let destino = Bounds::new(canto, size(l, a));
        let _ = window.paint_image(destino, destino, Default::default(), imagem, 0, false);
    }
    let f = desenho.fundo;
    let fim = f.origin + point(f.size.width, f.size.height);
    let cantos = [
        f.origin,
        point(fim.x, f.origin.y),
        fim,
        point(f.origin.x, fim.y),
    ];
    contorno(window, &cantos, 1., BORDA, true);
    for traco in desenho.tracos {
        contorno(
            window,
            &traco.pontos,
            traco.largura,
            traco.cor,
            traco.fechado,
        );
        if let (Some(nome), Some(&canto)) = (traco.nome, traco.pontos.first()) {
            texto(window, cx, canto + point(px(4.), px(2.)), nome, traco.cor);
        }
    }
    for (p, escolhida, lado) in desenho.alcas {
        let lado = px(lado);
        let quadrado = Bounds::new(p - point(lado * 0.5, lado * 0.5), size(lado, lado));
        window.paint_quad(fill(quadrado, rgb(if escolhida { AR } else { TEXTO })));
    }
}

impl Editor {
    fn desenho(&self, config: &Avancada, window: &Window, cx: &Context<Self>) -> Desenho {
        let (escala, origem) = self.vista(config);
        let na_janela = |p: Ponto| {
            point(
                px((origem.x + p.x * escala) as f32),
                px((origem.y + p.y * escala) as f32),
            )
        };
        let (l, a) = self.tamanho_do_palco(config);
        let fundo = Bounds::new(
            na_janela(ponto(0., 0.)),
            size(px((l * escala) as f32), px((a * escala) as f32)),
        );
        let principal = self.principal.read(cx);
        let (imagem, enquadrar) = match self.aba {
            Aba::Entrada => (principal.quadro.imagem.clone(), false),
            Aba::Saida => principal.previa_da(self.screen),
        };
        let area_da_imagem = if enquadrar {
            let caixa = area_da_composicao(l, a).caixa();
            Bounds::new(
                na_janela(ponto(caixa.x, caixa.y)),
                size(px((caixa.l * escala) as f32), px((caixa.a * escala) as f32)),
            )
        } else {
            fundo
        };
        let mut tracos = Vec::new();
        // De trás para a frente, com a seleção por cima.
        let mut itens = self.visiveis(config);
        itens.reverse();
        itens.sort_by_key(|i| self.selecao.contains(i));
        for item in itens {
            let Some((pontos, _)) = forma_de(config, item, self.aba) else {
                continue;
            };
            let escolhido = self.selecao.contains(&item);
            let (nome, cor) = match item {
                Item::Slice(s, i) => (
                    config.screens[s].slices[i].nome.clone(),
                    if s == self.screen { TEXTO } else { BORDA },
                ),
                Item::Mascara(s, i) => (config.screens[s].mascaras[i].nome.clone(), LIGADA),
            };
            tracos.push(Traco {
                pontos: pontos.iter().map(|&p| na_janela(p)).collect(),
                cor: if escolhido { SELECAO } else { cor },
                largura: if escolhido { 2. } else { 1. },
                fechado: true,
                nome: Some(nome.into()),
            });
        }
        let mut quadrados = Vec::new();
        if let Some(item) = self.unico()
            && let Some((pontos, giro)) = forma_de(config, item, self.aba)
        {
            if self.modo == Modo::Pontos {
                let exibidos = self.exibidos(config, item, escala);
                let warp = slice_com_warp(config, item, self.aba);
                let total = warp.map_or(0, |s| s.warp.pontos.len());
                if let Some(slice) = warp {
                    let projecao = Projecao::do_quadrado(&slice.saida.cantos);
                    tracos.extend(slice.warp.grade(&projecao).into_iter().map(|linha| Traco {
                        pontos: linha.into_iter().map(na_janela).collect(),
                        cor: AR,
                        largura: 1.,
                        fechado: false,
                        nome: None,
                    }));
                    // Um traço liga cada alça ao seu ponto.
                    for (k, par) in exibidos[4 + total..].chunks(2).enumerate() {
                        tracos.extend(par.iter().map(|&alca| Traco {
                            pontos: vec![na_janela(exibidos[4 + k]), na_janela(alca)],
                            cor: SECUNDARIO,
                            largura: 1.,
                            fechado: false,
                            nome: None,
                        }));
                    }
                }
                quadrados.extend(exibidos.iter().enumerate().map(|(i, &p)| {
                    let lado = match warp {
                        Some(_) if i >= 4 + total => 6.,
                        Some(_) if i >= 4 => 8.,
                        Some(_) => 11.,
                        None => 8.,
                    };
                    (na_janela(p), self.pontos.contains(&i), lado)
                }));
            } else {
                quadrados.extend(
                    alcas(&pontos, giro)
                        .into_iter()
                        .map(|(_, p)| (na_janela(p), false, 8.)),
                );
                let caixa = caixa_girada(&pontos, giro);
                let topo = |d: f64| {
                    ponto(0., -caixa.a / 2. - d)
                        .girado(giro)
                        .mais(caixa.centro())
                };
                let (base, braco) = (topo(0.), topo(BRACO / escala));
                tracos.push(Traco {
                    pontos: vec![na_janela(base), na_janela(braco)],
                    cor: SELECAO,
                    largura: 1.,
                    fechado: false,
                    nome: None,
                });
                quadrados.push((na_janela(braco), true, 8.));
            }
        }
        if let Some(pontos) = &self.desenhando {
            let mouse = self.no_palco(config, window.mouse_position());
            tracos.push(Traco {
                pontos: pontos
                    .iter()
                    .chain([&mouse])
                    .map(|&p| na_janela(p))
                    .collect(),
                cor: AR,
                largura: 1.5,
                fechado: false,
                nome: None,
            });
            quadrados.extend(pontos.iter().map(|&p| (na_janela(p), false, 8.)));
        }
        if let Some(Arrasto::Laco { inicio, fim, .. }) = &self.arrasto {
            tracos.push(Traco {
                pontos: [
                    *inicio,
                    ponto(fim.x, inicio.y),
                    *fim,
                    ponto(inicio.x, fim.y),
                ]
                .map(na_janela)
                .to_vec(),
                cor: AR,
                largura: 1.,
                fechado: true,
                nome: None,
            });
        }
        Desenho {
            fundo,
            area_da_imagem,
            imagem,
            tracos,
            alcas: quadrados,
        }
    }

    fn abrir_menu(&mut self, onde: Point<Pixels>, opcoes: Vec<Opcao>, cx: &mut Context<Self>) {
        self.menu = (!opcoes.is_empty()).then_some(Menu { onde, opcoes });
        cx.notify();
    }

    fn botao_direito(&mut self, onde: Point<Pixels>, cx: &mut Context<Self>) {
        let config = self.config(cx);
        let p = self.no_palco(&config, onde);
        let tocado = self.visiveis(&config).into_iter().find(|&item| {
            forma_de(&config, item, self.aba).is_some_and(|(pontos, _)| dentro(&pontos, p))
        });
        match tocado {
            Some(item) => {
                self.selecionar(item, false, cx);
                self.abrir_menu(onde, opcoes_do_item(item), cx);
            }
            None => {
                let opcoes = opcoes_da_screen(self, self.screen, cx);
                self.abrir_menu(onde, opcoes, cx);
            }
        }
    }

    fn alternar_screen(&mut self, s: usize, cx: &mut Context<Self>) {
        self.alterar(cx, |c| {
            if let Some(screen) = c.screens.get_mut(s) {
                screen.ligada = !screen.ligada;
            }
        });
    }

    fn palco_central(
        &self,
        config: &Arc<Avancada>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let desenho = self.desenho(config, window, cx);
        let medida = self.palco.clone();
        let editor: Entity<Editor> = cx.entity();
        let entidade = editor.clone();
        let tela = canvas(
            move |area, _, cx| {
                // Na primeira medida o desenho ainda não existe: repete.
                if medida.get() != area {
                    medida.set(area);
                    entidade.update(cx, |_, cx| cx.notify());
                }
            },
            move |area, _, window, cx| {
                window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
                    pintar(area, desenho, window, cx)
                });
                // Na janela inteira: o arrasto continua fora do palco.
                let ao_mover = editor.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, fase, _, cx| {
                    if fase == DispatchPhase::Bubble {
                        ao_mover.update(cx, |e, cx| e.mover(ev.position, ev.modifiers, cx));
                    }
                });
                let ao_soltar = editor.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| {
                    if fase == DispatchPhase::Bubble {
                        ao_soltar.update(cx, |e, cx| {
                            if e.arrasto.is_some() {
                                e.soltar(cx);
                            }
                        });
                    }
                });
            },
        )
        .size_full();
        div()
            .id("palco")
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|e, ev: &MouseDownEvent, window, cx| {
                    e.apertar(ev.position, ev.modifiers, ev.click_count, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|e, ev: &MouseDownEvent, _, cx| e.botao_direito(ev.position, cx)),
            )
            .on_scroll(cx.listener(|e, ev: &ScrollEvent, _, cx| {
                let y = f32::from(ev.delta.pixel_delta(px(20.)).y);
                if y != 0. {
                    e.ampliar(if y > 0. { 1.1 } else { 1. / 1.1 }, Some(ev.position), cx);
                }
            }))
            .child(tela)
    }

    // --- Lista ----------------------------------------------------------

    fn lista(&self, config: &Avancada, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut lista = div()
            .id("lista")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        for (s, screen) in config.screens.iter().enumerate() {
            let marcada = self.screen == s && self.selecao.is_empty();
            let linha = div()
                .id(SharedString::from(format!("screen-{s}")))
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .py_1()
                .cursor_pointer()
                .when(marcada, |d| d.bg(rgb(CONTROLE)))
                .child(
                    div()
                        .id(SharedString::from(format!("dobrar-{s}")))
                        .w(px(16.))
                        .child(if screen.recolhida { "▸" } else { "▾" })
                        .on_click(cx.listener(move |e, _, _, cx| {
                            cx.stop_propagation();
                            e.alterar(cx, |c| {
                                if let Some(screen) = c.screens.get_mut(s) {
                                    screen.recolhida = !screen.recolhida;
                                }
                            });
                        })),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("ligar-{s}")))
                        .size(px(12.))
                        .rounded_sm()
                        .border_1()
                        .border_color(rgb(BORDA))
                        .when(screen.ligada, |d| d.bg(rgb(LIGADA)))
                        .on_click(cx.listener(move |e, _, _, cx| {
                            cx.stop_propagation();
                            e.alternar_screen(s, cx);
                        })),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::BOLD)
                        .child(screen.nome.clone()),
                )
                .child(
                    div()
                        .text_color(rgb(SECUNDARIO))
                        .child(if screen.monitor.is_some() {
                            "Display"
                        } else {
                            "Virtual"
                        }),
                )
                .on_click(cx.listener(move |e, ev: &ClickEvent, w, cx| {
                    e.selecionar_screen(s, cx);
                    if ev.click_count() == 2 {
                        e.perguntar(Pergunta::NomeDaScreen(s), w, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |e, ev: &MouseDownEvent, _, cx| {
                        e.selecionar_screen(s, cx);
                        let opcoes = opcoes_da_screen(e, s, cx);
                        e.abrir_menu(ev.position, opcoes, cx);
                    }),
                )
                .on_drop(cx.listener(move |e, a: &ArrastoDaLista, _, cx| {
                    e.mover_na_lista(a.de, (s, usize::MAX), cx)
                }));
            lista = lista.child(linha);
            if screen.recolhida {
                continue;
            }
            for (i, slice) in screen.slices.iter().enumerate() {
                let item = Item::Slice(s, i);
                let arrasto = ArrastoDaLista {
                    de: (s, i),
                    nome: slice.nome.clone().into(),
                };
                lista = lista.child(
                    self.linha_do_item(item, slice.nome.clone(), cx)
                        .on_drag(arrasto, |a, _, _, cx| cx.new(|_| a.clone()))
                        .on_drop(cx.listener(move |e, a: &ArrastoDaLista, _, cx| {
                            e.mover_na_lista(a.de, (s, i), cx)
                        })),
                );
            }
            if self.aba == Aba::Saida {
                for (i, mascara) in screen.mascaras.iter().enumerate() {
                    let item = Item::Mascara(s, i);
                    lista = lista.child(self.linha_do_item(item, mascara.nome.clone(), cx));
                }
            }
        }
        lista
    }

    fn linha_do_item(
        &self,
        item: Item,
        nome: String,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let (id, cor) = match item {
            Item::Slice(s, i) => (format!("slice-{s}-{i}"), TEXTO),
            Item::Mascara(s, i) => (format!("mascara-{s}-{i}"), LIGADA),
        };
        div()
            .id(SharedString::from(id))
            .pl(px(36.))
            .pr_1()
            .py_1()
            .truncate()
            .cursor_pointer()
            .text_color(rgb(cor))
            .when(self.selecao.contains(&item), |d| {
                d.bg(rgb(CONTROLE)).text_color(rgb(SELECAO))
            })
            .child(nome)
            .on_click(cx.listener(move |e, ev: &ClickEvent, w, cx| {
                let somar = ev.modifiers().shift;
                if !somar {
                    e.selecao.clear();
                }
                e.selecionar(item, somar, cx);
                e.foco.focus(w, cx);
                if ev.click_count() == 2 {
                    e.perguntar(Pergunta::NomeDoItem(item), w, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |e, ev: &MouseDownEvent, _, cx| {
                    e.selecionar(item, false, cx);
                    e.abrir_menu(ev.position, opcoes_do_item(item), cx);
                }),
            )
    }

    // --- Propriedades ---------------------------------------------------

    fn campo(&self, rotulo: &'static str, campo: Campo) -> AnyElement {
        let entrada = self.campos.iter().find(|c| c.campo == campo);
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(78.)).text_color(rgb(SECUNDARIO)).child(rotulo))
            .children(entrada.map(|c| div().flex_1().child(Input::new(&c.entrada).small())))
            .into_any_element()
    }

    fn propriedades(&self, config: &Avancada, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut painel = div()
            .id("propriedades")
            .w(px(230.))
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(rgb(PAINEL));
        let titulo = |t: String| div().font_weight(FontWeight::BOLD).child(t);
        let cores = [
            ("Brightness", Campo::Brilho),
            ("Contrast", Campo::Contraste),
            ("Red", Campo::Vermelho),
            ("Green", Campo::Verde),
            ("Blue", Campo::Azul),
        ];
        let geometria = [
            ("X", Campo::X),
            ("Y", Campo::Y),
            ("Width", Campo::L),
            ("Height", Campo::A),
            ("Rotation", Campo::Giro),
        ];
        match self.selecao.first().copied() {
            None => {
                let s = self.screen;
                let Some(screen) = config.screens.get(s) else {
                    return painel;
                };
                let dispositivo = screen.monitor.map_or("Virtual".to_string(), |m| {
                    let presentes = self.principal.read(cx).dispositivos();
                    let falta = !presentes.iter().any(|d| d.0 == m);
                    let marca = if falta { " (missing)" } else { "" };
                    format!("{}{marca}", rotulo_do_monitor(&m))
                });
                painel =
                    painel
                        .child(titulo(screen.nome.clone()))
                        .child(div().text_color(rgb(SECUNDARIO)).child("Device"))
                        .child(botao("dispositivo", format!("{dispositivo} ▾")).on_click(
                            cx.listener(move |e, ev: &ClickEvent, _, cx| {
                                let opcoes = opcoes_de_dispositivo(e, s, cx);
                                e.abrir_menu(ev.position(), opcoes, cx);
                            }),
                        ));
                if screen.monitor.is_none() {
                    painel = painel
                        .child(self.campo("Width", Campo::Largura))
                        .child(self.campo("Height", Campo::Altura));
                } else {
                    painel = painel.child(format!("{} x {}", screen.largura, screen.altura));
                }
                painel = painel.child(self.campo("Opacity", Campo::Opacidade));
                for (rotulo, c) in cores {
                    painel = painel.child(self.campo(rotulo, c));
                }
            }
            Some(item) => {
                let nome = match item {
                    Item::Slice(s, i) => config.screens[s].slices[i].nome.clone(),
                    Item::Mascara(s, i) => config.screens[s].mascaras[i].nome.clone(),
                };
                painel = painel.child(titulo(if self.selecao.len() > 1 {
                    format!("{} selected", self.selecao.len())
                } else {
                    nome
                }));
                if self.selecao.len() > 1 {
                    return painel;
                }
                for (rotulo, c) in geometria {
                    painel = painel.child(self.campo(rotulo, c));
                }
                match item {
                    Item::Slice(s, i) if self.aba == Aba::Saida => {
                        for (rotulo, c) in cores {
                            painel = painel.child(self.campo(rotulo, c));
                        }
                        let slice = &config.screens[s].slices[i];
                        if self.modo == Modo::Pontos {
                            let bezier = slice.warp.modo == ModoWarp::Bezier;
                            painel = painel.child(titulo("Warping".into()));
                            for (rotulo, ligado, modo) in [
                                ("Linear", !bezier, ModoWarp::Linear),
                                ("Bezier", bezier, ModoWarp::Bezier),
                            ] {
                                painel = painel.child(marcavel(rotulo, rotulo, ligado).on_click(
                                    cx.listener(move |e, _, _, cx| {
                                        e.mudar_warp(s, i, |x| x.warp.modo = modo, cx)
                                    }),
                                ));
                            }
                            painel = painel
                                .child(self.campo("Points X", Campo::Colunas))
                                .child(self.campo("Points Y", Campo::Linhas))
                                .child(botao("reset-warp", "Reset Warp").on_click(cx.listener(
                                    move |e, _, _, cx| {
                                        e.mudar_warp(
                                            s,
                                            i,
                                            |x| {
                                                let w = &x.warp;
                                                x.warp = Warp::reto(w.modo, w.colunas, w.linhas);
                                            },
                                            cx,
                                        )
                                    },
                                )));
                        }
                        let chaves: [Chave; 4] = [
                            ("Flip Horizontal", slice.flip_h, |x| x.flip_h = !x.flip_h),
                            ("Flip Vertical", slice.flip_v, |x| x.flip_v = !x.flip_v),
                            ("Is Key", slice.chave, |x| x.chave = !x.chave),
                            ("Black BG", slice.fundo_preto, |x| {
                                x.fundo_preto = !x.fundo_preto
                            }),
                        ];
                        for (rotulo, ligado, trocar) in chaves {
                            painel = painel.child(marcavel(rotulo, rotulo, ligado).on_click(
                                cx.listener(move |e, _, _, cx| {
                                    e.alterar(cx, |c| {
                                        if let Some(x) =
                                            c.screens.get_mut(s).and_then(|s| s.slices.get_mut(i))
                                        {
                                            trocar(x);
                                        }
                                    })
                                }),
                            ));
                        }
                    }
                    Item::Slice(..) => {
                        painel = painel.child(
                            botao("igualar", "Match Output Shape")
                                .on_click(cx.listener(|e, _, _, cx| e.igualar_a_saida(cx))),
                        );
                    }
                    Item::Mascara(s, i) => {
                        let invertida = config.screens[s].mascaras[i].invertida;
                        painel = painel.child(marcavel("inverter", "Invert", invertida).on_click(
                            cx.listener(move |e, _, _, cx| {
                                e.alterar(cx, |c| {
                                    if let Some(m) =
                                        c.screens.get_mut(s).and_then(|s| s.mascaras.get_mut(i))
                                    {
                                        m.invertida = !m.invertida;
                                    }
                                })
                            }),
                        ));
                    }
                }
            }
        }
        painel
    }

    // --- Barras ---------------------------------------------------------

    fn menu_de_presets(&mut self, onde: Point<Pixels>, cx: &mut Context<Self>) {
        let atual = self.preset.clone();
        let mut opcoes = vec![
            opcao("Save", false, |e, w, cx| e.salvar(w, cx)),
            opcao("Save As…", false, |e, w, cx| {
                e.perguntar(Pergunta::SalvarComo, w, cx)
            }),
        ];
        for nome in listar() {
            let marcado = atual.as_deref() == Some(nome.as_str());
            opcoes.push(opcao(format!("Load: {nome}"), marcado, move |e, _, cx| {
                e.carregar_preset(&nome, cx)
            }));
        }
        if let Some(nome) = atual {
            let n = nome.clone();
            opcoes.push(opcao("Rename…", false, move |e, w, cx| {
                e.perguntar(Pergunta::RenomearPreset(n.clone()), w, cx)
            }));
            opcoes.push(opcao("Remove…", false, move |e, w, cx| {
                e.perguntar(Pergunta::RemoverPreset(nome.clone()), w, cx)
            }));
        }
        opcoes.push(opcao("Show in Folder", false, |e, _, cx| {
            e.mostrar_na_pasta(cx)
        }));
        self.abrir_menu(onde, opcoes, cx);
    }

    fn barra(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let principal = self.principal.read(cx);
        let teste = principal.mapa.teste;
        let ligada = principal.mapa.ligada() || principal.mapa.abrindo();
        let religar = principal.pode_religar();
        let rotulo = match (ligada, religar) {
            (true, _) => "Turn Outputs Off (Ctrl+Shift+D)",
            (false, true) => "Turn Outputs On",
            (false, false) => "Outputs Off",
        };
        let preset = format!("Preset: {} ▾", self.preset.as_deref().unwrap_or("(none)"));
        let aba = |rotulo: &'static str, qual: Aba, atual: Aba, cx: &mut Context<Self>| {
            marcavel(rotulo, rotulo, qual == atual)
                .on_click(cx.listener(move |e, _, _, cx| e.trocar_aba(qual, cx)))
        };
        let modo = |rotulo: &'static str, qual: Modo, atual: Modo, cx: &mut Context<Self>| {
            marcavel(rotulo, rotulo, qual == atual).on_click(cx.listener(move |e, _, _, cx| {
                e.modo = qual;
                e.pontos.clear();
                cx.notify();
            }))
        };
        let mut segunda = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(aba("Input Selection", Aba::Entrada, self.aba, cx))
            .child(aba("Output Transformation", Aba::Saida, self.aba, cx));
        if self.aba == Aba::Saida {
            segunda = segunda
                .child(div().w(px(16.)))
                .child(modo("Transform", Modo::Transformar, self.modo, cx))
                .child(modo("Edit Points", Modo::Pontos, self.modo, cx))
                .child(div().w(px(16.)))
                .child(div().text_color(rgb(SECUNDARIO)).child("Add Mask:"));
            for (rotulo, forma) in [
                ("Rectangle", Some(FormaPronta::Retangulo)),
                ("Triangle", Some(FormaPronta::Triangulo)),
                ("Circle", Some(FormaPronta::Circulo)),
                ("Freeform", None),
            ] {
                segunda = segunda.child(
                    marcavel(rotulo, rotulo, forma.is_none() && self.desenhando.is_some())
                        .on_click(cx.listener(move |e, _, _, cx| e.nova_mascara(forma, cx))),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .p_2()
            .bg(rgb(PAINEL))
            .border_b_1()
            .border_color(rgb(CONTROLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(botao("presets", preset).on_click(cx.listener(
                        |e, ev: &ClickEvent, _, cx| e.menu_de_presets(ev.position(), cx),
                    )))
                    .child(
                        botao("desfazer", "Undo")
                            .when(self.desfazer.is_empty(), |d| d.text_color(rgb(BORDA)))
                            .on_click(cx.listener(|e, _, _, cx| e.voltar(false, cx))),
                    )
                    .child(
                        botao("refazer", "Redo")
                            .when(self.refazer.is_empty(), |d| d.text_color(rgb(BORDA)))
                            .on_click(cx.listener(|e, _, _, cx| e.voltar(true, cx))),
                    )
                    .child(div().flex_1())
                    .child(marcavel("teste", "Test Card", teste).on_click(cx.listener(
                        |e, _, _, cx| {
                            e.principal.update(cx, |p, cx| p.alternar_teste(cx));
                        },
                    )))
                    .child(
                        botao("desligar", rotulo)
                            .when(!ligada && !religar, |d| d.text_color(rgb(BORDA)))
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.principal.update(cx, |p, cx| {
                                    if ligada {
                                        p.fechar_saida(cx);
                                    } else if religar {
                                        p.abrir_saida(None, cx);
                                    }
                                });
                            })),
                    ),
            )
            .child(segunda)
    }

    fn coluna_esquerda(
        &self,
        config: &Avancada,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mais = botao("mais", "+").on_click(cx.listener(|e, ev: &ClickEvent, _, cx| {
            let s = e.screen;
            let opcoes = vec![
                opcao("Screen", false, |e, _, cx| e.nova_screen(true, cx)),
                opcao("Virtual Screen", false, |e, _, cx| e.nova_screen(false, cx)),
                opcao("Slice", false, move |e, _, cx| e.nova_slice(s, cx)),
            ];
            e.abrir_menu(ev.position(), opcoes, cx);
        }));
        div()
            .w(px(220.))
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(PAINEL))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_1()
                    .child("Screens")
                    .child(mais),
            )
            .child(self.lista(config, cx))
    }

    fn menu_aberto(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let area = window.viewport_size();
        let altura = (menu.opcoes.len() as f32 * 24. + 10.).min(f32::from(area.height) - 8.);
        let x = f32::from(menu.onde.x).min(f32::from(area.width) - 250.);
        let y = f32::from(menu.onde.y).min(f32::from(area.height) - altura - 4.);
        let mut caixa = div()
            .id("menu")
            .absolute()
            .left(px(x.max(0.)))
            .top(px(y.max(0.)))
            .w(px(240.))
            .h(px(altura))
            .overflow_y_scroll()
            .occlude()
            .flex()
            .flex_col()
            .py_1()
            .rounded_md()
            .bg(rgb(CONTROLE))
            .border_1()
            .border_color(rgb(BORDA));
        for (i, o) in menu.opcoes.iter().enumerate() {
            let acao = o.acao.clone();
            caixa = caixa.child(
                div()
                    .id(SharedString::from(format!("opcao-{i}")))
                    .flex_none()
                    .h(px(24.))
                    .px_2()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(PAINEL)))
                    .child(format!("{}{}", if o.marcada { "✓ " } else { "" }, o.rotulo))
                    .on_click(cx.listener(move |e, _, window, cx| {
                        e.menu = None;
                        e.foco.focus(window, cx);
                        acao(e, window, cx);
                        cx.notify();
                    })),
            );
        }
        let fechar = cx.listener(|e: &mut Editor, _: &MouseDownEvent, _, cx| {
            e.menu = None;
            cx.notify();
        });
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("fora-do-menu")
                        .size_full()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, fechar),
                )
                .child(caixa)
                .into_any_element(),
        )
    }

    fn dialogo_aberto(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialogo = self.dialogo.as_ref()?;
        let (titulo, com_campo) = match &dialogo.pergunta {
            Pergunta::NomeDaScreen(_) | Pergunta::NomeDoItem(_) => ("Rename".to_string(), true),
            Pergunta::SalvarComo => ("Save preset as".to_string(), true),
            Pergunta::RenomearPreset(_) => ("Rename preset".to_string(), true),
            Pergunta::RemoverPreset(nome) => (
                format!("Remove preset \"{nome}\"? The file is deleted."),
                false,
            ),
        };
        let cancelar = botao("cancelar", "Cancel").on_click(cx.listener(|e, _, window, cx| {
            e.dialogo = None;
            e.foco.focus(window, cx);
            cx.notify();
        }));
        let ok = botao("ok", if com_campo { "OK" } else { "Remove" })
            .on_click(cx.listener(|e, _, window, cx| e.responder(window, cx)));
        let caixa = div()
            .w(px(360.))
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(rgb(PAINEL))
            .border_1()
            .border_color(rgb(BORDA))
            .child(titulo)
            .when(com_campo, |d| d.child(Input::new(&dialogo.entrada)))
            .children(
                dialogo
                    .erro
                    .clone()
                    .map(|erro| div().text_color(rgb(ERRO)).child(erro)),
            )
            .child(div().flex().justify_end().gap_2().child(cancelar).child(ok));
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .bg(rgba(0x000000b0))
                .child(caixa)
                .into_any_element(),
        )
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sanear(cx);
        self.atualizar_campos(false, window, cx);
        let config = self.config(cx);
        let dica = if self.desenhando.is_some() {
            "Click to add points. Click the first point or press Enter to close; Esc cancels."
        } else if self.modo == Modo::Pontos {
            "Drag corners or points. Double-click a mask edge or point to add or remove it."
        } else {
            "Wheel or Ctrl +/-: zoom. Space+drag: pan. Shift: one axis. Alt: duplicate. Ctrl: no snapping."
        };
        let aviso = self
            .aviso
            .clone()
            .or_else(|| self.principal.read(cx).mapa.aviso.clone());
        let com_aviso = aviso.is_some();
        let status = aviso.unwrap_or_else(|| dica.to_string());
        let corpo = div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(self.coluna_esquerda(&config, cx))
            .child(self.palco_central(&config, window, cx))
            .child(self.propriedades(&config, cx));
        let barra = self.barra(cx);
        let menu = self.menu_aberto(window, cx);
        let dialogo = self.dialogo_aberto(cx);
        div()
            .track_focus(&self.foco)
            .on_key_up(cx.listener(|e, ev: &gpui_kit::KeyUpEvent, _, cx| {
                if ev.keystroke.key == "space" {
                    e.espaco = false;
                    cx.notify();
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(FUNDO))
            .text_color(rgb(TEXTO))
            .text_size(px(12.))
            .child(barra)
            .child(corpo)
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .truncate()
                    .bg(rgb(PAINEL))
                    .text_color(rgb(if com_aviso { AR } else { SECUNDARIO }))
                    .child(status),
            )
            .children(menu)
            .children(dialogo)
    }
}
