//! Desenho das áreas da janela principal, de A a M (seção 2 da especificação).

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use gpui_kit::component::input::Input;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::slider::Slider;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName};
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, ExternalPaths, Image, ImageFormat,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, RenderImage,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, img,
    point, prelude::FluentBuilder as _, px, rgb, size,
};

use super::Principal;
use super::previa::Fonte;
use super::tema::*;
use crate::config::Config;
use crate::motor::composicao::{CAMADAS, COLUNAS, Celula, pasta_acima};

const CELULA_L: f32 = 116.;
const MINIATURA_A: f32 = 62.;
const LINHA: f32 = 96.;
const FAIXA_L: f32 = 236.;

static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../../assets/logo.svg").to_vec(),
    ))
});

/// Clipe arrastado pelo nome.
#[derive(Clone)]
struct ArrastoDeClipe {
    deck: u64,
    celula: Celula,
    nome: SharedString,
}

impl Render for ArrastoDeClipe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(rgb(CONTROLE))
            .border_1()
            .border_color(rgb(SELECAO))
            .text_size(px(11.))
            .text_color(rgb(TEXTO))
            .child(self.nome.clone())
    }
}

/// Vídeo arrastado do painel Files.
#[derive(Clone)]
struct Arrastado(PathBuf);

impl Render for Arrastado {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let nome = self.0.file_name().unwrap_or_default().to_string_lossy();
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(rgb(CONTROLE))
            .border_1()
            .border_color(rgb(SELECAO))
            .text_color(rgb(TEXTO))
            .text_size(px(12.))
            .child(SharedString::from(nome.into_owned()))
    }
}

/// Imagem inteira dentro da área, na proporção dela.
fn pintar(imagem: Option<Arc<RenderImage>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |area, _, window, _| {
            let Some(imagem) = imagem else {
                return;
            };
            let medida = imagem.size(0);
            let (l, a) = (medida.width.0 as f32, medida.height.0 as f32);
            let escala = (f32::from(area.size.width) / l).min(f32::from(area.size.height) / a);
            let (l, a) = (px(l * escala), px(a * escala));
            let canto = point(
                area.origin.x + (area.size.width - l) * 0.5,
                area.origin.y + (area.size.height - a) * 0.5,
            );
            let destino = Bounds::new(canto, size(l, a));
            let _ = window.paint_image(destino, destino, Default::default(), imagem, 0, false);
        },
    )
    .size_full()
}

/// Área preta de um monitor.
fn visor(imagem: Option<Arc<RenderImage>>, opacidade: f32) -> gpui_kit::Div {
    div()
        .flex_1()
        .w_full()
        .min_h(px(40.))
        .bg(rgb(0x000000))
        .border_1()
        .border_color(rgb(CONTROLE))
        .child(div().size_full().opacity(opacidade).child(pintar(imagem)))
}

fn caixa(id: impl Into<SharedString>) -> Stateful<gpui_kit::Div> {
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(24.))
        .h(px(24.))
        .px_1p5()
        .rounded_sm()
        .bg(rgb(CONTROLE))
}

fn cabecalho(texto: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px_2()
        .bg(rgb(CONTROLE))
        .text_size(px(12.))
        .child(texto.into())
}

fn secundario(texto: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(SECUNDARIO))
        .child(texto.into())
}

impl Principal {
    /// Controle sem motor: cinza, não reage e diz por quê.
    fn inativo(
        &self,
        id: impl Into<SharedString>,
        rotulo: &'static str,
    ) -> Stateful<gpui_kit::Div> {
        let dica = self.t("Ainda não disponível", "Not available yet");
        let dica: SharedString = dica.to_string().into();
        caixa(id)
            .text_color(rgb(BORDA))
            .text_size(px(12.))
            .border_1()
            .border_color(rgb(CONTROLE))
            .child(rotulo)
            .tooltip(move |window, cx| Tooltip::new(dica.clone()).build(window, cx))
    }

    /// Controle que funciona, com a explicação no painel de ajuda.
    fn botao(
        &self,
        id: impl Into<SharedString>,
        ajuda: (&'static str, &'static str),
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        caixa(id)
            .cursor_pointer()
            .border_1()
            .border_color(rgb(BORDA))
            .text_size(px(12.))
            .hover(|s| s.border_color(rgb(TEXTO)))
            .on_hover(self.explicar(ajuda, cx))
    }

    fn explicar(
        &self,
        ajuda: (&'static str, &'static str),
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |p, sobre: &bool, _, cx| {
            if *sobre {
                p.ajuda = Some(ajuda);
                cx.notify();
            }
        })
    }

    pub(super) fn logo(&self) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .pl_2()
            .child(img(LOGO.clone()).w(px(20.)).h(px(20.)))
    }

    // --- A grade: composição, camadas, colunas e clipes (B, C, D) -------

    fn grade_de_clipes(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let disparadas: [bool; COLUNAS] = std::array::from_fn(|coluna| {
            let deck = self.decks.atual().id;
            self.no_ar
                .iter()
                .flatten()
                .any(|a| !a.solto && a.deck == deck && a.celula.1 == coluna)
        });
        let composicao = div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(26.))
            .px_1()
            .bg(rgb(CONTROLE))
            .text_size(px(12.))
            .child(div().flex_1().child("Composition"))
            .child(
                self.botao(
                    "comp-x",
                    (
                        "X: tira do ar os clipes de todas as camadas.",
                        "X: ejects the clips on every layer.",
                    ),
                    cx,
                )
                .child("X")
                .on_click(cx.listener(|p, _, _, cx| p.ejetar_tudo(cx))),
            )
            .child(
                self.botao(
                    "comp-b",
                    (
                        "B: apagão. A saída fica preta até apertar de novo.",
                        "B: blackout. The output stays black until pressed again.",
                    ),
                    cx,
                )
                .child("B")
                .when(self.apagao, |d| d.bg(rgb(ERRO)).text_color(rgb(FUNDO)))
                .on_click(cx.listener(|p, _, _, cx| p.alternar_apagao(cx))),
            )
            .child(self.inativo("comp-m", "M"))
            .child(self.inativo("comp-s", "S"));

        let mut faixas = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(FAIXA_L))
            .child(composicao);
        // A camada 1 fica embaixo.
        for camada in (0..CAMADAS).rev() {
            faixas = faixas.child(self.faixa(camada, cx));
        }

        let mut colunas = div().flex().flex_none().gap_1().h(px(26.));
        for (coluna, &no_ar) in disparadas.iter().enumerate() {
            colunas = colunas.child(
                self.botao(
                    format!("coluna-{coluna}"),
                    (
                        "Coluna: toca os clipes dela, cada um na sua camada. Espaço vazio tira a \
                         camada do ar quando os clipes entram, salvo com Ignore Column Trigger.",
                        "Column: plays its clips, each on its layer. An empty slot ejects the \
                         layer once the clips come in, unless it has Ignore Column Trigger on.",
                    ),
                    cx,
                )
                .w(px(CELULA_L))
                .h(px(26.))
                .bg(rgb(CONTROLE))
                .when(no_ar, |d| d.border_color(rgb(AR)))
                .child(SharedString::from(format!(
                    "{}Column {}",
                    if no_ar { "▶ " } else { "" },
                    coluna + 1
                )))
                .on_click(
                    cx.listener(move |p, _, window, cx| p.disparar_coluna(coluna, window, cx)),
                ),
            );
        }
        let mut celulas = div().flex().flex_col().flex_none().child(colunas);
        for camada in (0..CAMADAS).rev() {
            let mut linha = div().flex().flex_none().gap_1().h(px(LINHA)).items_center();
            for coluna in 0..COLUNAS {
                linha = linha.child(self.celula((camada, coluna), cx));
            }
            celulas = celulas.child(linha);
        }

        div()
            .id("grade")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(PAINEL))
            .child(
                div().flex().items_start().child(faixas).child(
                    div()
                        .id("colunas")
                        .flex_1()
                        .min_w_0()
                        .overflow_x_scroll()
                        .pl_1()
                        .child(celulas),
                ),
            )
            .into_any_element()
    }

    fn faixa(&mut self, camada: usize, cx: &mut Context<Self>) -> AnyElement {
        let oculta = self.ocultas[camada];
        let no_ar = self.no_ar[camada].is_some();
        let ignora = self.ignora_coluna[camada];
        let ejetar = self
            .botao(
                format!("x-{camada}"),
                (
                    "X: tira do ar o clipe desta camada.",
                    "X: ejects the clip on this layer.",
                ),
                cx,
            )
            .child("X")
            .on_click(cx.listener(move |p, _, _, cx| p.ejetar(camada, cx)));
        let ocultar = self
            .botao(
                format!("b-{camada}"),
                (
                    "B: esconde a camada. O vídeo continua correndo.",
                    "B: hides the layer. The video keeps running.",
                ),
                cx,
            )
            .child("B")
            .when(oculta, |d| d.bg(rgb(ERRO)).text_color(rgb(FUNDO)))
            .on_click(cx.listener(move |p, _, _, cx| p.alternar_oculta(camada, cx)));
        let isolar = self
            .botao(
                format!("s-{camada}"),
                (
                    "S: solo. Mostra só esta camada; clique de novo para voltar todas.",
                    "S: solo. Shows only this layer; click again to bring the others back.",
                ),
                cx,
            )
            .child("S")
            .when(self.solo == Some(camada), |d| {
                d.bg(rgb(AR)).text_color(rgb(FUNDO))
            })
            .on_click(cx.listener(move |p, _, _, cx| p.alternar_solo(camada, cx)));
        let modo = self.botao_de_mescla(camada, cx);
        let fader = div()
            .id(SharedString::from(format!("v-{camada}")))
            .flex()
            .flex_col()
            .items_center()
            .w(px(28.))
            .h(px(LINHA - 6.))
            .on_hover(self.explicar(
                (
                    "V: opacidade da camada. Botão direito volta a 100%.",
                    "V: layer opacity. Right click goes back to 100%.",
                ),
                cx,
            ))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |p, _, window, cx| p.opacidade_camada(camada, 1., window, cx)),
            )
            .child(
                div().h(px(LINHA - 24.)).py_2().child(
                    Slider::new(&self.faders[camada])
                        .vertical()
                        .h(px(LINHA - 40.)),
                ),
            )
            .child(secundario("V"));

        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(LINHA))
            .px_1()
            .border_t_1()
            .border_color(rgb(CONTROLE))
            .child(ejetar)
            .child(ocultar)
            .child(isolar)
            .child(self.inativo(format!("m-{camada}"), "M"))
            .child(self.inativo(format!("a-{camada}"), "A"))
            .child(fader)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .items_start()
                    .child(
                        div()
                            .text_size(px(12.))
                            .when(no_ar, |d| d.text_color(rgb(AR)))
                            .child(SharedString::from(format!(
                                "{}Layer {}{}",
                                if no_ar { "▶ " } else { "" },
                                camada + 1,
                                // Ignore Column Trigger ligado.
                                if ignora { " ⊘" } else { "" }
                            ))),
                    )
                    .child(modo)
                    .child(self.inativo(format!("ab-{camada}"), "A B")),
            )
            .into_any_element()
    }

    fn celula(&mut self, celula: Celula, cx: &mut Context<Self>) -> AnyElement {
        let (camada, coluna) = celula;
        let no_ar = self.ativo_em(celula).is_some();
        let selecionada = self.selecionado == Some(celula);
        let clipe = self.decks.grade().ver(celula);
        let cheia = clipe.is_some();
        let miniatura = clipe.and_then(|c| c.miniatura.clone());
        let indisponivel = clipe.is_some_and(|c| c.indisponivel);
        let nome: SharedString = clipe.map(|c| c.nome.clone()).unwrap_or_default().into();

        let disparo = div()
            .id(SharedString::from(format!("mini-{camada}-{coluna}")))
            .h(px(MINIATURA_A))
            .w_full()
            .bg(rgb(0x000000))
            .child(pintar(miniatura))
            .when(indisponivel, |d| {
                d.flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(rgb(ERRO))
                    .child(self.t("⚠ indisponível", "⚠ unavailable").to_string())
            })
            .when(cheia, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(move |p, _, window, cx| p.disparar(celula, window, cx)))
            })
            .on_hover(self.explicar(
                (
                    "Miniatura: clique para tocar. Substitui o clipe desta camada; as outras \
                     continuam.",
                    "Thumbnail: click to play. It replaces this layer's clip; the other layers \
                     keep playing.",
                ),
                cx,
            ));

        let renomeando = self
            .renomeando
            .as_ref()
            .filter(|r| r.0 == celula)
            .map(|r| r.1.clone());
        let faixa = div()
            .id(SharedString::from(format!("nome-{camada}-{coluna}")))
            .flex()
            .items_center()
            .h(px(24.))
            .w_full()
            .px_1()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(11.))
            .bg(rgb(if no_ar { AR } else { CONTROLE }))
            .text_color(rgb(if no_ar { FUNDO } else { TEXTO }))
            .on_hover(self.explicar(
                (
                    "Nome do clipe: clique só seleciona. Arraste para mover (sobre outro, trocam \
                     de lugar); com Ctrl ao soltar, copia. Botão direito renomeia ou limpa.",
                    "Clip name: click only selects. Drag to move (onto another, they swap); \
                     hold Ctrl on release to copy. Right click renames or clears.",
                ),
                cx,
            ))
            .on_click(cx.listener(move |p, _, window, cx| p.selecionar(celula, window, cx)));
        let faixa = faixa.when(cheia && renomeando.is_none(), |d| {
            let arrasto = ArrastoDeClipe {
                deck: self.decks.atual().id,
                celula,
                nome: nome.clone(),
            };
            d.on_drag(arrasto, |a, _, _, cx| cx.new(|_| a.clone()))
        });
        let faixa = match renomeando {
            Some(campo) => faixa.child(Input::new(&campo)),
            None if no_ar => faixa.child(SharedString::from(format!("▶ {nome}"))),
            None => faixa.child(nome),
        };

        let principal = cx.entity().downgrade();
        let ingles = self.config.ingles;
        let interno = div()
            .id(SharedString::from(format!("celula-{camada}-{coluna}")))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .border_2()
            .border_color(rgb(if no_ar { AR } else { CONTROLE }))
            .bg(rgb(FUNDO))
            .child(disparo)
            .child(faixa)
            .drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(rgb(SELECAO)))
            .drag_over::<Arrastado>(|s, _, _, _| s.border_color(rgb(SELECAO)))
            .drag_over::<ArrastoDeClipe>(|s, _, _, _| s.border_color(rgb(SELECAO)))
            .on_drop(cx.listener(move |p, clipe: &ArrastoDeClipe, window, cx| {
                p.arrastar_clipe(clipe.deck, clipe.celula, celula, window, cx);
            }))
            .on_drop(cx.listener(move |p, soltos: &ExternalPaths, window, cx| {
                p.soltar_na_celula(soltos.paths(), celula, window, cx);
            }))
            .on_drop(cx.listener(move |p, arrastado: &Arrastado, window, cx| {
                p.soltar_na_celula(std::slice::from_ref(&arrastado.0), celula, window, cx);
            }));

        let externo = div()
            .w(px(CELULA_L))
            .h(px(LINHA - 2.))
            .flex_none()
            .border_1()
            .border_dashed()
            .border_color(rgb(if selecionada { SELECAO } else { PAINEL }));
        if cheia {
            externo
                .child(interno.context_menu(move |menu, _, cx| {
                    super::menu::do_clipe(menu, &principal, celula, ingles, cx)
                }))
                .into_any_element()
        } else {
            externo.child(interno).into_any_element()
        }
    }

    // --- Misturador, decks e barra (E, F, G) ----------------------------

    fn barra_de_decks(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let atual = self.decks.atual().id;
        let mut abas = div()
            .id("decks")
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .track_scroll(&self.rolagem_decks);
        let lista: Vec<(u64, SharedString)> = self
            .decks
            .lista()
            .iter()
            .map(|d| (d.id, d.nome.clone().into()))
            .collect();
        for (id, nome) in lista {
            // ▶ marca o deck que tem clipe no ar ou entrando.
            let no_ar = self
                .no_ar
                .iter()
                .flatten()
                .chain(self.proximo.iter().flatten().map(|(a, _)| a))
                .any(|a| a.deck == id);
            let campo = self
                .renomeando_deck
                .as_ref()
                .filter(|r| r.0 == id)
                .map(|r| r.1.clone());
            if let Some(campo) = campo {
                abas = abas.child(div().flex_none().w(px(160.)).child(Input::new(&campo)));
                continue;
            }
            abas = abas.child(
                self.botao(
                    format!("deck-{id}"),
                    (
                        "Deck: página de clipes. Clique para ver os clipes dele; o que está no \
                         ar continua tocando. Menu Deck: novo, duplicar, renomear, remover.",
                        "Deck: a page of clips. Click to see its clips; whatever is on air keeps \
                         playing. Deck menu: new, duplicate, rename, remove.",
                    ),
                    cx,
                )
                .flex_none()
                .max_w(px(160.))
                .overflow_hidden()
                .whitespace_nowrap()
                .when(id == atual, |d| d.bg(rgb(SELECAO)).text_color(rgb(FUNDO)))
                .when(no_ar, |d| d.border_color(rgb(AR)))
                // Nome comprido termina em reticências.
                .child(div().min_w_0().truncate().child(if no_ar {
                    SharedString::from(format!("▶ {nome}"))
                } else {
                    nome
                }))
                .on_click(cx.listener(move |p, _, window, cx| p.mostrar_deck(id, window, cx))),
            );
        }
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px_1()
            .h(px(30.))
            .bg(rgb(PAINEL))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(FAIXA_L - 4.))
                    .gap_1()
                    .child(self.inativo("crossfader", "A ────┼──── B"))
                    .child(self.inativo("ab-ant", "⏮"))
                    .child(self.inativo("ab-prox", "⏭")),
            )
            .child(abas)
    }

    fn barra_de_tempo(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let apagao = self
            .botao(
                "apagao",
                (
                    "Apagão (Espaço): a saída fica preta até apertar de novo.",
                    "Blackout (Space): the output stays black until pressed again.",
                ),
                cx,
            )
            .h(px(44.))
            .min_w(px(150.))
            .border_2()
            .border_color(rgb(ERRO))
            .map(|d| {
                if self.apagao {
                    d.bg(rgb(ERRO))
                        .text_color(rgb(FUNDO))
                        .child(self.t("⚠ APAGÃO LIGADO", "⚠ BLACKOUT ON").to_string())
                } else {
                    d.text_color(rgb(ERRO))
                        .child(self.t("Apagão (Espaço)", "Blackout (Space)").to_string())
                }
            })
            .on_click(cx.listener(|p, _, _, cx| p.alternar_apagao(cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .px_1()
            .h(px(48.))
            .bg(rgb(PAINEL))
            .border_t_1()
            .border_color(rgb(CONTROLE))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_1()
                    .child(self.inativo("bpm", "BPM 120"))
                    .child(self.inativo("menos", "-"))
                    .child(self.inativo("mais", "+"))
                    .child(self.inativo("metade", "/2"))
                    .child(self.inativo("dobro", "*2"))
                    .child(self.inativo("tap", "TAP"))
                    .child(self.inativo("resync", "RESYNC"))
                    .child(self.inativo("pause-tudo", "PAUSE"))
                    .child(div().flex_1())
                    .child(self.inativo("record", "● RECORD")),
            )
            .child(self.inativo("show", "Show"))
            .child(apagao)
    }

    // --- Monitores (H) --------------------------------------------------

    fn monitores(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let abrir = self
            .botao(
                "abrir",
                (
                    "Abre um vídeo, coloca na grade e toca.",
                    "Opens a video, puts it on the grid and plays it.",
                ),
                cx,
            )
            .bg(rgb(AR))
            .text_color(rgb(FUNDO))
            .child(self.t("Abrir vídeo", "Open video").to_string())
            .on_click(cx.listener(|p, _, window, cx| p.escolher_arquivo(window, cx)));
        let tem_segunda = self.segunda_tela().is_some();
        let botao_saida = self.botao(
            "saida",
            (
                "Saída: a imagem vai para a outra tela, sem controles. Esc encerra, F alterna a \
                 tela cheia.",
                "Output: the picture goes to the other screen, with no controls. Esc closes it, F \
                 toggles full screen.",
            ),
            cx,
        );
        let botao_saida = if self.mapa.ligada() {
            botao_saida
                .border_color(rgb(LIGADA))
                .child(
                    self.t("Encerrar saída (Esc)", "Close output (Esc)")
                        .to_string(),
                )
                .on_click(cx.listener(|p, _, _, cx| p.fechar_saida(cx)))
        } else {
            botao_saida
                .child(if tem_segunda {
                    self.t("Saída na segunda tela", "Output on second screen")
                        .to_string()
                } else {
                    self.t("Saída em janela", "Output in a window").to_string()
                })
                .on_click(cx.listener(|p, _, _, cx| p.abrir_saida(None, cx)))
        };

        // Prévia: o arquivo escolhido no Files ou o clipe selecionado.
        let (parada, legenda) = match &self.previa_arquivo {
            Some(arquivo) => (
                arquivo.miniatura.clone(),
                arquivo
                    .caminho
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            ),
            None => self
                .selecionado
                .and_then(|c| self.decks.grade().ver(c))
                .map_or((None, String::new()), |c| {
                    (c.miniatura.clone(), c.nome.clone())
                }),
        };
        let previa = match self.fonte_da_previa() {
            Fonte::NoAr => self.monitor.imagem.clone(),
            Fonte::Camada(_) | Fonte::Arquivo(..) => self.previa.imagem.clone(),
            Fonte::Parada => None,
        }
        .or(parada);

        div()
            .id("monitores")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .gap_1()
            .p_1()
            .bg(rgb(PAINEL))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().text_size(px(12.)).child("Output Monitor"))
                    .child(self.inativo("fonte", "⚙")),
            )
            .child(visor(self.monitor.imagem.clone(), self.monitor.opacidade))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(abrir)
                    .child(botao_saida),
            )
            .when(!tem_segunda, |d| {
                d.child(secundario(
                    self.t(
                        "Só há uma tela conectada. A saída pode ser aberta em janela.",
                        "Only one screen is connected. The output can open in a window.",
                    )
                    .to_string(),
                ))
            })
            .child(div().text_size(px(12.)).child("Preview Monitor"))
            .child(visor(previa, 1.))
            .child(secundario(if legenda.is_empty() {
                self.t(
                    "Selecione um clipe para ver aqui.",
                    "Select a clip to see it here.",
                )
                .to_string()
            } else {
                legenda
            }))
            .into_any_element()
    }

    // --- Composition | Layer (I) ----------------------------------------

    fn composicao_e_camada(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let camada = self.camada_atual();
        let mut abas = div().flex().gap_1();
        for (id, rotulo, de_camada) in [
            ("aba-comp", "Composition".to_string(), false),
            ("aba-camada", format!("Layer {}", camada + 1), true),
        ] {
            abas = abas.child(
                self.botao(
                    id,
                    (
                        "Composition vale para a imagem toda; Layer, para a camada escolhida.",
                        "Composition applies to the whole picture; Layer, to the chosen layer.",
                    ),
                    cx,
                )
                .when(self.aba_camada == de_camada, |d| {
                    d.border_color(rgb(SELECAO)).bg(rgb(FUNDO))
                })
                .child(rotulo)
                .on_click(cx.listener(move |p, _, _, cx| {
                    p.aba_camada = de_camada;
                    cx.notify();
                })),
            );
        }
        let (estado, valor) = if self.aba_camada {
            (&self.fader_camada, self.opacidades[camada])
        } else {
            (&self.fader_composicao, self.opacidade_composicao)
        };
        let aba_camada = self.aba_camada;
        let opacidade = div()
            .id("opacidade")
            .flex()
            .items_center()
            .gap_2()
            .h(px(28.))
            .on_hover(self.explicar(
                (
                    "Opacity: deixa a imagem mais transparente sobre o preto. Botão direito volta \
                     a 100%.",
                    "Opacity: fades the picture over black. Right click goes back to 100%.",
                ),
                cx,
            ))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |p, _, window, cx| {
                    if aba_camada {
                        p.opacidade_camada(p.camada_atual(), 1., window, cx);
                    } else {
                        p.opacidade_da_composicao(1., window, cx);
                    }
                }),
            )
            .child(div().text_size(px(12.)).child("Opacity"))
            .child(div().flex_1().child(Slider::new(estado)))
            .child(
                div()
                    .w(px(36.))
                    .text_size(px(12.))
                    .child(SharedString::from(format!("{:.0}%", valor * 100.))),
            );

        div()
            .id("ajustes")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .gap_1()
            .p_1()
            .bg(rgb(PAINEL))
            .child(abas)
            .child(self.inativo("dash-i", "▸ Dashboard"))
            .child(cabecalho("▾ Video"))
            .child(opacidade)
            .child(self.inativo("crossfader-i", "▸ CrossFader"))
            .child(self.inativo("transform-i", "▸ Transform"))
            .child(self.inativo("efeito", "Effects"))
            .into_any_element()
    }

    // --- Clip (J) -------------------------------------------------------

    fn painel_do_clipe(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let painel = div()
            .id("clipe")
            .flex()
            .flex_col()
            .size_full()
            .overflow_y_scroll()
            .gap_1()
            .p_1()
            .bg(rgb(PAINEL))
            .child(div().text_size(px(12.)).child("Clip"));
        let celula = self.celula_do_painel();
        let Some(clipe) = celula.and_then(|c| self.decks.grade().ver(c)) else {
            return painel
                .child(secundario(
                    self.t("Nenhum clipe selecionado.", "No clip selected.")
                        .to_string(),
                ))
                .into_any_element();
        };
        let ativo = celula.and_then(|c| self.ativo_em(c));
        let tocando = ativo.is_some_and(|a| !a.reproducao.pausado() && !a.reproducao.terminou());
        let pausado = ativo.is_some_and(|a| a.reproducao.pausado());
        let repetir = clipe.repetir;
        let nome: SharedString = clipe.nome.clone().into();
        let arquivo: SharedString = clipe.caminho.display().to_string().into();
        let dados: SharedString = match &clipe.info {
            Some(info) => format!(
                "{}x{}  ·  {:.2} fps  ·  {}",
                info.largura,
                info.altura,
                info.fps,
                info.duracao
                    .map_or_else(|| "?".into(), |d| format!("{d:.1} s")),
            ),
            None if clipe.indisponivel => self
                .t("Arquivo ausente ou inválido", "Missing or invalid file")
                .to_string(),
            None => self.t("Lendo o arquivo…", "Reading the file…").to_string(),
        }
        .into();

        let play = self
            .botao(
                "play",
                (
                    "Toca o clipe do ponto em que está.",
                    "Plays the clip from where it is.",
                ),
                cx,
            )
            .h(px(32.))
            .min_w(px(40.))
            .when(tocando, |d| d.bg(rgb(AR)).text_color(rgb(FUNDO)))
            .child(Icon::new(IconName::Play))
            .on_click(cx.listener(|p, _, window, cx| p.tocar(window, cx)));
        let pausa = self
            .botao("pausa", ("Pausa o clipe.", "Pauses the clip."), cx)
            .h(px(32.))
            .min_w(px(40.))
            .when(pausado, |d| d.bg(rgb(SELECAO)).text_color(rgb(FUNDO)))
            .child(Icon::new(IconName::Pause))
            .on_click(cx.listener(|p, _, _, cx| p.pausar(cx)));
        let laco = self
            .botao(
                "loop",
                (
                    "Loop: repete o clipe. Desligado, ele para no último quadro.",
                    "Loop: repeats the clip. Off, it stops on the last frame.",
                ),
                cx,
            )
            .h(px(32.))
            .when(repetir, |d| d.border_color(rgb(AR)).text_color(rgb(AR)))
            .child(if repetir {
                self.t("Loop: ligado", "Loop: on").to_string()
            } else {
                self.t("Loop: desligado", "Loop: off").to_string()
            })
            .on_click(cx.listener(|p, _, _, cx| p.alternar_repeticao(cx)));

        painel
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().min_w_0().overflow_hidden().child(nome))
                    .child(self.inativo("clipe-ajustes", "⚙")),
            )
            .child(self.inativo("dash-j", "▸ Dashboard"))
            .child(cabecalho("▾ Transport"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(self.inativo("reverso", "◀"))
                    .child(pausa)
                    .child(play)
                    .child(laco),
            )
            .child(self.inativo("velocidade", "Speed 1.00"))
            .child(self.inativo("cuepoints", "▸ Cuepoints"))
            .child(self.inativo("autopilot", "▸ Autopilot"))
            .child(cabecalho(self.t("▾ Arquivo", "▾ File").to_string()))
            .child(secundario(arquivo))
            .child(secundario(dados))
            .child(self.inativo("transform-j", "▸ Transform"))
            .into_any_element()
    }

    // --- Navegador e ajuda (K, L) ---------------------------------------

    fn navegador(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let abas = div()
            .flex()
            .flex_wrap()
            .gap_1()
            .child(
                caixa("aba-files")
                    .text_size(px(12.))
                    .border_1()
                    .border_color(rgb(SELECAO))
                    .child("Files"),
            )
            .child(self.inativo("aba-compositions", "Compositions"))
            .child(self.inativo("aba-effects", "Effects"))
            .child(self.inativo("aba-sources", "Sources"));

        let acima = pasta_acima(&self.pasta);
        let caminho = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.botao("acima", ("Sobe uma pasta.", "Goes up one folder."), cx)
                    .child(Icon::new(IconName::ArrowUp))
                    .on_click(cx.listener(move |p, _, _, cx| {
                        if let Some(acima) = acima.clone() {
                            p.ir_para(acima, cx);
                        }
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(secundario(if self.pasta.as_os_str().is_empty() {
                        self.t("Unidades", "Drives").to_string()
                    } else {
                        self.pasta.display().to_string()
                    })),
            );

        let mut lista = div()
            .id("lista")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(60.))
            .overflow_y_scroll();
        // Pastas muito grandes: mostra o começo para a tela não travar.
        for (i, (item, pasta)) in self.itens.iter().take(300).enumerate() {
            // Uma unidade (`D:\`) não tem nome de arquivo: mostra o caminho.
            let nome: SharedString = item
                .file_name()
                .unwrap_or(item.as_os_str())
                .to_string_lossy()
                .into_owned()
                .into();
            let (item, pasta) = (item.clone(), *pasta);
            let escolhido = self
                .previa_arquivo
                .as_ref()
                .is_some_and(|a| a.caminho == item);
            let linha = div()
                .id(("item", i))
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .h(px(24.))
                .px_1()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(12.))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CONTROLE)))
                .when(escolhido, |d| {
                    d.bg(rgb(CONTROLE)).border_1().border_color(rgb(SELECAO))
                })
                .child(Icon::new(if pasta {
                    IconName::Folder
                } else {
                    IconName::File
                }))
                .child(nome);
            lista = lista.child(if pasta {
                linha.on_click(cx.listener(move |p, _, _, cx| p.ir_para(item.clone(), cx)))
            } else {
                let arrastado = Arrastado(item.clone());
                linha
                    .on_drag(arrastado, |a, _, _, cx| cx.new(|_| a.clone()))
                    .on_click(cx.listener(move |p, _, window, cx| {
                        p.ver_arquivo(item.clone(), window, cx);
                    }))
            });
        }

        let ajuda = self
            .ajuda
            .map(|(pt, en)| self.t(pt, en).to_string())
            .unwrap_or_else(|| {
                self.t(
                    "Passe o ponteiro sobre um controle para ver o que ele faz. As camadas tocam \
                     juntas, somadas de baixo (Layer 1) para cima.",
                    "Point at a control to see what it does. Layers play together, combined from \
                     bottom (Layer 1) to top.",
                )
                .to_string()
            });

        div()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .gap_1()
            .p_1()
            .bg(rgb(PAINEL))
            .child(abas)
            .child(caminho)
            .child(lista)
            .child(cabecalho(self.t("Ajuda", "Help").to_string()))
            .child(
                div()
                    .id("ajuda-controle")
                    .flex_none()
                    .h(px(84.))
                    .overflow_y_scroll()
                    .child(secundario(ajuda)),
            )
            .into_any_element()
    }

    // --- Status (M) e janela de ajuda -----------------------------------

    fn status(&self) -> impl IntoElement + use<> {
        let medidas = self.principal().map(|a| {
            let r = &a.reproducao;
            format!(
                "{} {:.1} fps  ·  {} {:.1} fps  ·  {} {}",
                self.t("origem", "source"),
                r.info.fps,
                self.t("exibido", "shown"),
                if r.pausado() || r.terminou() {
                    0.
                } else {
                    r.fps_exibido
                },
                self.t("quadros perdidos", "dropped frames"),
                r.perdidos(std::time::Instant::now()),
            )
        });
        let saida = if self.mapa.ligada() {
            self.t("● Saída ligada", "● Output on")
        } else {
            self.t("○ Saída desligada", "○ Output off")
        }
        .to_string();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_2()
            .h(px(24.))
            .overflow_hidden()
            .whitespace_nowrap()
            .bg(rgb(CONTROLE))
            .text_size(px(12.))
            .child(format!("OpenLume {}", env!("CARGO_PKG_VERSION")))
            .child(
                div()
                    .when(self.mapa.ligada(), |d| d.text_color(rgb(LIGADA)))
                    .child(saida),
            )
            .children(self.apagao.then(|| {
                div()
                    .text_color(rgb(ERRO))
                    .child(self.t("⚠ Apagão", "⚠ Blackout").to_string())
            }))
            .children(medidas)
    }

    fn janela_de_ajuda(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let linhas: [(&str, &str); 9] = [
            (
                "As camadas tocam juntas, somadas de baixo (Layer 1) para cima. Disparar um clipe \
                 só troca o da camada dele. O título da coluna dispara os dela e limpa a camada com \
                 espaço vazio; Ignore Column Trigger (em Add ▾) deixa a camada como está (⊘).",
                "Layers play together, stacked from the bottom (Layer 1) up. Triggering a clip \
                 only replaces the one on its layer. A column title triggers its clips and clears \
                 layers with an empty slot; Ignore Column Trigger (in Add ▾) keeps a layer as is (⊘).",
            ),
            (
                "Arraste um vídeo para uma célula, ou use Abrir vídeo. Clique na miniatura para \
                 tocar; clique no nome só para selecionar. Arraste o nome para mover o clipe (sobre \
                 outro, trocam de lugar); com Ctrl ao soltar numa célula vazia, copia.",
                "Drag a video onto a cell, or use Open video. Click the thumbnail to play; click \
                 the name to just select. Drag the name to move the clip (onto another, they swap); \
                 hold Ctrl on release over an empty slot to copy.",
            ),
            (
                "Decks são páginas de clipes: clique no nome, abaixo da grade, para trocar; o que \
                 está no ar continua. O menu Deck cria, duplica, renomeia e remove.",
                "Decks are pages of clips: click a name below the grid to switch; whatever is on \
                 air keeps playing. The Deck menu creates, duplicates, renames and removes them.",
            ),
            (
                "Por camada: X tira do ar, B esconde, S mostra só ela, V ajusta a opacidade (botão \
                 direito: 100%) e Add ▾ escolhe a mescla: Add, Alpha, Screen ou Multiply.",
                "Per layer: X ejects, B hides, S solos, V sets opacity (right click: 100%) and \
                 Add ▾ picks the blend mode: Add, Alpha, Screen or Multiply.",
            ),
            (
                "Espaço: apagão. Esc: encerra a saída. F na janela de saída: tela cheia. \
                 Ctrl+Shift+D: desliga a saída. Delete: limpa o clipe selecionado.",
                "Space: blackout. Esc: closes the output. F on the output window: full screen. \
                 Ctrl+Shift+D: turns the output off. Delete: clears the selected clip.",
            ),
            (
                "Output > Advanced: mapeamento por screens e slices, máscaras, warp (cantos em \
                 perspectiva e, em Edit Points, grade Linear ou Bezier) e presets. Ainda não tem: \
                 Edge Blending e Black Level, Polygon Slices, máscaras por slice no Input \
                 Selection, Delay, screen virtual como entrada de outra, NDI, Syphon/Spout, \
                 placas de captura, DMX, guias, opções de vista e importação de arquivos do \
                 Resolume.",
                "Output > Advanced: screens and slices mapping, masks, warping (perspective \
                 corners and, in Edit Points, a Linear or Bezier grid) and presets. Not available \
                 yet: Edge Blending and Black Level, Polygon Slices, per-slice masks in Input \
                 Selection, Delay, virtual screen as input, NDI, Syphon/Spout, capture cards, \
                 DMX, guides, view options and importing Resolume files.",
            ),
            (
                "O que aparece em cinza ainda não está disponível. O vídeo sai sem áudio.",
                "Greyed controls are not available yet. Video plays without sound.",
            ),
            (
                "É preciso ter o ffmpeg instalado; o pacote do OpenLume não o inclui.",
                "ffmpeg must be installed; the OpenLume package does not include it.",
            ),
            (
                "Composition: Ctrl+N nova, Ctrl+O abre, Ctrl+S salva, Ctrl+Shift+S salva como. A \
                 última composição salva volta ao abrir o programa.",
                "Composition: Ctrl+N new, Ctrl+O open, Ctrl+S save, Ctrl+Shift+S save as. The last \
                 saved composition comes back when the program opens.",
            ),
        ];
        let fechar = self
            .botao("fechar-ajuda", ("Fecha a ajuda.", "Closes help."), cx)
            .child(self.t("Fechar (Esc)", "Close (Esc)").to_string())
            .on_click(cx.listener(|p, _, _, cx| {
                p.ajuda_aberta = false;
                cx.notify();
            }));
        let mut painel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .w(px(520.))
            .max_h_full()
            .id("painel-ajuda")
            .overflow_y_scroll()
            .rounded_md()
            .bg(rgb(PAINEL))
            .border_1()
            .border_color(rgb(BORDA))
            .child(
                div()
                    .text_size(px(16.))
                    .child(self.t("Ajuda", "Help").to_string()),
            );
        for (pt, en) in linhas {
            painel = painel.child(div().child(self.t(pt, en).to_string()));
        }
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .bg(gpui_kit::rgba(0x000000b0))
            .child(painel.child(div().flex().child(fechar)))
    }
}

/// Com a divisão de fábrica, mostra as 3 camadas em telas baixas, sem passar
/// de 55% da altura. A divisão escolhida pelo usuário é respeitada.
fn altura_da_grade(livre: f32, fracao: f32) -> f32 {
    let escolhida = (livre * fracao).max(130.);
    if (fracao - Config::default().grade).abs() < 0.001 {
        escolhida.max((34. + 3. * LINHA).min(livre * 0.55))
    } else {
        escolhida
    }
}

impl Render for Principal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.atualizar_titulo(window);
        // Sem saída aberta, o monitor é a janela medida.
        if !self.mapa.ligada() && self.monitor.imagem.is_some() {
            for contador in self.contadores() {
                contador.desenhou(self.monitor.numero);
            }
        }
        // Com a saída aberta, os números são os dela.
        self.mapa.contar_em(self.contadores(), cx);

        let area = window.viewport_size();
        let (largura, altura) = (f32::from(area.width), f32::from(area.height));
        // O que sobra depois do menu, das barras e do status.
        let livre = (altura - 30. - 30. - 48. - 24.).max(200.);
        let grade = self.grade_de_clipes(cx);
        let decks = self.barra_de_decks(cx);
        let tempo = self.barra_de_tempo(cx);
        let paineis = [
            self.monitores(cx),
            self.composicao_e_camada(cx),
            self.painel_do_clipe(cx),
            self.navegador(cx),
        ];

        let principal = cx.entity().downgrade();
        let mut embaixo = h_resizable(("paineis", self.geracao_paineis as usize))
            .with_state(&self.divisao_paineis)
            .on_resize(move |estado, window, cx| {
                let total = f32::from(window.viewport_size().width);
                let medidas = estado.read(cx).sizes().clone();
                principal
                    .update(cx, |p, _| {
                        if medidas.len() == 4 {
                            for (i, m) in medidas.iter().enumerate() {
                                p.config.larguras[i] = f32::from(*m) / total;
                            }
                            p.config.gravar();
                        }
                    })
                    .ok();
            });
        for (i, painel) in paineis.into_iter().enumerate() {
            embaixo = embaixo.child(
                resizable_panel()
                    .size(px(largura * self.config.larguras[i]))
                    .size_range(px(120.)..px(4000.))
                    .child(painel),
            );
        }

        let principal = cx.entity().downgrade();
        let corpo = v_resizable(("corpo", self.geracao_paineis as usize))
            .with_state(&self.divisao_vertical)
            .on_resize(move |estado, window, cx| {
                let livre = (f32::from(window.viewport_size().height) - 132.).max(200.);
                let medidas = estado.read(cx).sizes().clone();
                principal
                    .update(cx, |p, _| {
                        if let Some(primeira) = medidas.first() {
                            p.config.grade = f32::from(*primeira) / livre;
                            p.config.gravar();
                        }
                    })
                    .ok();
            })
            .child(
                resizable_panel()
                    .size(px(altura_da_grade(livre, self.config.grade)))
                    .size_range(px(130.)..px(2000.))
                    .child(grade),
            )
            .child(
                resizable_panel().child(
                    div()
                        .flex()
                        .flex_col()
                        .size_full()
                        .overflow_hidden()
                        .child(decks)
                        .child(tempo)
                        .child(div().flex_1().min_h_0().child(embaixo)),
                ),
            );

        let aviso = self
            .aviso
            .clone()
            .or_else(|| self.mapa.aviso.clone())
            .map(|aviso| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .bg(rgb(PAINEL))
                    .text_color(rgb(ERRO))
                    .child(Icon::new(IconName::TriangleAlert))
                    .child(div().flex_1().min_w_0().child(aviso))
                    .child(
                        self.botao(
                            "fechar-aviso",
                            ("Fecha o aviso.", "Dismisses the message."),
                            cx,
                        )
                        .child("X")
                        .on_click(cx.listener(|p, _, _, cx| {
                            p.aviso = None;
                            p.mapa.aviso = None;
                            cx.notify();
                        })),
                    )
            });

        let menu = self.barra_de_menu(cx);
        let status = self.status();
        let ajuda = self.ajuda_aberta.then(|| self.janela_de_ajuda(cx));

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(FUNDO))
            .text_color(rgb(TEXTO))
            .text_size(px(13.))
            // Soltar fora da grade abre e toca, como na 0.2.0.
            .on_drop(cx.listener(|p, soltos: &ExternalPaths, window, cx| {
                if let Some(caminho) = soltos.paths().first() {
                    p.abrir(caminho.clone(), window, cx);
                }
            }))
            .on_drop(cx.listener(|p, arrastado: &Arrastado, window, cx| {
                p.abrir(arrastado.0.clone(), window, cx);
            }))
            .child(menu)
            .child(div().flex_1().min_h_0().child(corpo))
            .child(status)
            // Por cima de tudo, para a grade não sair do lugar no meio do show.
            .children(aviso.map(|a| a.absolute().left_0().right_0().bottom(px(26.))))
            .children(ajuda)
            // Fica por baixo da pergunta e por cima de todo o resto.
            .when(self.bloqueada, |d| {
                d.child(div().absolute().top_0().left_0().size_full().occlude())
            })
    }
}
