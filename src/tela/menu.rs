//! Barra de menu (área A) e menu de contexto do clipe.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    Context, DismissEvent, IntoElement, ParentElement as _, Styled as _, WeakEntity, Window, div,
    px, rgb,
};

use super::Principal;
use super::projeto::Depois;
use super::tema::{CONTROLE, PAINEL};
use crate::motor::composicao::Celula;
use crate::motor::mistura::Mescla;

fn item(
    principal: &WeakEntity<Principal>,
    rotulo: impl Into<gpui_kit::SharedString>,
    acao: impl Fn(&mut Principal, &mut Window, &mut Context<Principal>) + 'static,
) -> PopupMenuItem {
    let principal = principal.clone();
    PopupMenuItem::new(rotulo).on_click(move |_, window, cx| {
        principal.update(cx, |p, cx| acao(p, window, cx)).ok();
    })
}

fn indisponivel(rotulo: &str, ingles: bool) -> PopupMenuItem {
    let motivo = if ingles {
        "not available yet"
    } else {
        "ainda não disponível"
    };
    PopupMenuItem::new(format!("{rotulo} ({motivo})")).disabled(true)
}

/// Avisa a tela enquanto um menu está aberto, para o Esc não fechar a saída.
fn marcar(principal: &WeakEntity<Principal>, cx: &mut Context<PopupMenu>) {
    let ao_fechar = principal.clone();
    let este = cx.entity();
    cx.subscribe(&este, move |_, _, _: &DismissEvent, cx| {
        ao_fechar.update(cx, |p, _| p.menu_aberto = false).ok();
    })
    .detach();
    principal.update(cx, |p, _| p.menu_aberto = true).ok();
}

pub(super) fn do_clipe(
    menu: PopupMenu,
    principal: &WeakEntity<Principal>,
    celula: Celula,
    ingles: bool,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    marcar(principal, cx);
    let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
    menu.item(item(principal, t("Renomear", "Rename"), move |p, w, cx| {
        p.renomear(celula, w, cx)
    }))
    .item(item(principal, t("Limpar", "Clear"), move |p, _, cx| {
        p.limpar(celula, cx)
    }))
    .separator()
    .item(indisponivel(t("Cor", "Color"), ingles))
    .item(indisponivel(t("Modo de disparo", "Trigger mode"), ingles))
}

type Montar =
    Box<dyn Fn(PopupMenu, &WeakEntity<Principal>, bool, &mut Context<PopupMenu>) -> PopupMenu>;

impl Principal {
    /// "Add ▾" da faixa da camada: o modo como ela se junta às de baixo.
    pub(super) fn botao_de_mescla(
        &self,
        camada: usize,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let principal = cx.entity().downgrade();
        let atual = self.mesclas[camada];
        let ignora = self.ignora_coluna[camada];
        Button::new(("mescla", camada))
            .label(format!("{} ▾", atual.nome()))
            .xsmall()
            .outline()
            .dropdown_menu(move |mut menu, _, cx| {
                marcar(&principal, cx);
                for modo in Mescla::TODAS {
                    let escolha = item(&principal, modo.nome(), move |p, _, cx| {
                        p.mesclar(camada, modo, cx)
                    });
                    menu = menu.item(escolha.checked(modo == atual));
                }
                // O mesmo nome do Resolume (Trigger Options).
                let ignorar = item(&principal, "Ignore Column Trigger", move |p, _, cx| {
                    p.alternar_ignora_coluna(camada, cx)
                });
                menu.separator().item(ignorar.checked(ignora))
            })
            .into_any_element()
    }

    fn menu_de(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
        montar: Montar,
    ) -> gpui_kit::AnyElement {
        let principal = cx.entity().downgrade();
        let ingles = self.config.ingles;
        Button::new(id)
            .label(id)
            .ghost()
            .small()
            .dropdown_menu(move |menu, _, cx| {
                marcar(&principal, cx);
                montar(menu, &principal, ingles, cx)
            })
            .into_any_element()
    }

    pub(super) fn barra_de_menu(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let openlume = self.menu_de(
            "OpenLume",
            cx,
            Box::new(|menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                menu.item(item(p, t("Ajuda", "Help"), |p, _, cx| {
                    p.ajuda_aberta = true;
                    cx.notify();
                }))
                .item(item(p, t("Sair", "Quit"), |p, w, cx| {
                    p.pedir(Depois::Sair, w, cx)
                }))
            }),
        );
        let composicao = self.menu_de(
            "Composition",
            cx,
            Box::new(|menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                // Os mesmos nomes e atalhos do Resolume.
                menu.item(item(p, "New Composition (Ctrl+N)", |p, w, cx| {
                    p.pedir(Depois::Nova, w, cx)
                }))
                .item(item(p, "Open Composition… (Ctrl+O)", |p, w, cx| {
                    p.pedir(Depois::Abrir(None), w, cx)
                }))
                .item(item(p, "Save Composition (Ctrl+S)", |p, w, cx| {
                    p.salvar(None, w, cx)
                }))
                .item(item(
                    p,
                    "Save Composition As… (Ctrl+Shift+S)",
                    |p, w, cx| p.salvar_como(None, w, cx),
                ))
                .separator()
                .item(item(
                    p,
                    t("Abrir vídeo…", "Open video…"),
                    |p, w, cx| p.escolher_arquivo(w, cx),
                ))
            }),
        );
        let um_deck = self.decks.lista().len() == 1;
        let deck = self.menu_de(
            "Deck",
            cx,
            Box::new(move |menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                let remover = t("Remover", "Remove");
                menu.item(item(p, t("Novo", "New"), |p, w, cx| p.novo_deck(w, cx)))
                    .item(item(p, t("Duplicar", "Duplicate"), |p, w, cx| {
                        p.duplicar_deck(w, cx)
                    }))
                    .item(item(p, t("Renomear", "Rename"), |p, w, cx| {
                        p.renomear_deck(w, cx)
                    }))
                    .item(
                        item(p, remover, |p, w, cx| p.pedir_remover_deck(w, cx)).disabled(um_deck),
                    )
            }),
        );
        let grupo = self.menu_de(
            "Group",
            cx,
            Box::new(|menu, _, ingles, _| menu.item(indisponivel("Group", ingles))),
        );
        let ignora = self.ignora_coluna[self.camada_atual()];
        let camada = self.menu_de(
            "Layer",
            cx,
            Box::new(move |menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                menu.item(item(p, t("Ejetar (X)", "Eject (X)"), |p, _, cx| {
                    p.ejetar(p.camada_atual(), cx)
                }))
                .item(item(
                    p,
                    t("Esconder ou mostrar (B)", "Hide or show (B)"),
                    |p, _, cx| p.alternar_oculta(p.camada_atual(), cx),
                ))
                .item(item(
                    p,
                    t("Solo: só esta camada (S)", "Solo this layer (S)"),
                    |p, _, cx| p.alternar_solo(p.camada_atual(), cx),
                ))
                .item(
                    item(p, "Ignore Column Trigger", |p, _, cx| {
                        p.alternar_ignora_coluna(p.camada_atual(), cx)
                    })
                    .checked(ignora),
                )
                .item(indisponivel(t("Nova camada", "New layer"), ingles))
            }),
        );
        let coluna = self.menu_de(
            "Column",
            cx,
            Box::new(|menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                menu.item(item(
                    p,
                    t("Disparar a coluna do clipe", "Trigger the clip's column"),
                    |p, w, cx| {
                        if let Some((_, c)) = p.celula_do_painel() {
                            p.disparar_coluna(c, w, cx);
                        }
                    },
                ))
            }),
        );
        let clipe = self.menu_de(
            "Clip",
            cx,
            Box::new(|menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                menu.item(item(p, t("Renomear", "Rename"), |p, w, cx| {
                    if let Some(c) = p.celula_do_painel() {
                        p.renomear(c, w, cx);
                    }
                }))
                .item(item(p, t("Limpar", "Clear"), |p, _, cx| {
                    if let Some(c) = p.celula_do_painel() {
                        p.limpar(c, cx);
                    }
                }))
            }),
        );
        let telas: Vec<String> = self
            .telas
            .iter()
            .enumerate()
            .map(|(i, t)| {
                format!(
                    "{} {}: {}x{}{}",
                    self.t("Saída na tela", "Output on screen"),
                    i + 1,
                    t.pixels.0,
                    t.pixels.1,
                    if t.da_janela {
                        self.t(" (esta janela)", " (this window)")
                    } else {
                        ""
                    }
                )
            })
            .collect();
        let teste = self.mapa.teste;
        let saida = self.menu_de(
            "Output",
            cx,
            Box::new(move |mut menu, p, ingles, _| {
                let t = |pt: &'static str, en: &'static str| if ingles { en } else { pt };
                for (i, rotulo) in telas.iter().enumerate() {
                    menu = menu.item(item(p, rotulo.clone(), move |p, w, cx| {
                        let _ = w;
                        p.fechar_saida(cx);
                        p.abrir_saida(Some(i), cx);
                    }));
                }
                menu.item(item(
                    p,
                    t(
                        "Desligar saída (Ctrl+Shift+D)",
                        "Turn output off (Ctrl+Shift+D)",
                    ),
                    |p, _, cx| p.fechar_saida(cx),
                ))
                .item(indisponivel(
                    t("Identificar telas", "Identify screens"),
                    ingles,
                ))
                .separator()
                .item(item(p, "Advanced", |p, _, cx| p.abrir_avancado(cx)))
                .item(item(p, "Show Test Card", |p, _, cx| p.alternar_teste(cx)).checked(teste))
            }),
        );
        let atalhos = self.menu_de(
            "Shortcuts",
            cx,
            Box::new(|menu, _, ingles, _| {
                menu.item(indisponivel("Keyboard", ingles))
                    .item(indisponivel("MIDI", ingles))
            }),
        );
        let ver = self.menu_de(
            "View",
            cx,
            Box::new(|menu, p, _, _| {
                menu.item(item(p, "Português", |p, _, cx| p.idioma(false, cx)))
                    .item(item(p, "English", |p, _, cx| p.idioma(true, cx)))
                    .separator()
                    .item(item(p, "Restaurar painéis / Reset panels", |p, _, cx| {
                        p.restaurar_paineis(cx)
                    }))
            }),
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(30.))
            .overflow_hidden()
            .bg(rgb(PAINEL))
            .border_b_1()
            .border_color(rgb(CONTROLE))
            .child(self.logo())
            .child(openlume)
            .child(composicao)
            .child(deck)
            .child(grupo)
            .child(camada)
            .child(coluna)
            .child(clipe)
            .child(saida)
            .child(atalhos)
            .child(ver)
    }

    fn idioma(&mut self, ingles: bool, cx: &mut Context<Self>) {
        self.config.ingles = ingles;
        self.config.gravar();
        self.aviso = None;
        cx.notify();
    }

    fn restaurar_paineis(&mut self, cx: &mut Context<Self>) {
        let padrao = crate::config::Config::default();
        self.config.larguras = padrao.larguras;
        self.config.grade = padrao.grade;
        self.config.gravar();
        self.geracao_paineis += 1;
        self.divisao_paineis = gpui_kit::AppContext::new(cx, |_| Default::default());
        self.divisao_vertical = gpui_kit::AppContext::new(cx, |_| Default::default());
        cx.notify();
    }
}
