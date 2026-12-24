//! Decks na tela: trocar de página, o menu Deck e o arraste do nome do clipe.
//! Trocar de deck não mexe no que está no ar.

use gpui_kit::component::input::{InputEvent, InputState, SelectAll};
use gpui_kit::{AppContext as _, Context, Focusable as _, Window};

use super::{Clipe, Principal};
use crate::motor::composicao::{Arraste, CAMADAS, Celula};
use crate::motor::deck::{Deck, MAXIMO};

impl Principal {
    /// Grava o nome que estiver em algum campo, de clipe ou de deck.
    pub(super) fn terminar_renomes(&mut self, cx: &mut Context<Self>) {
        self.terminar_renome(true, cx);
        self.terminar_renome_de_deck(true, cx);
    }

    pub(super) fn mostrar_deck(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if id == self.decks.atual().id {
            return;
        }
        self.terminar_renomes(cx);
        if self.decks.mostrar(id) {
            self.deck_mudou(window, cx);
        }
    }

    /// O deck à vista é outro: a seleção era de uma célula do anterior.
    fn deck_mudou(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.selecionado = None;
        // Um deck novo pode nascer fora da largura da barra.
        self.mostrar_aba_do_deck();
        self.completar_deck(window, cx);
        self.sincronizar_fader_camada(window, cx);
        cx.notify();
    }

    /// Rola a barra até a aba do deck à vista (uma aba por deck, na ordem).
    pub(super) fn mostrar_aba_do_deck(&self) {
        let atual = self.decks.atual().id;
        if let Some(aba) = self.decks.lista().iter().position(|d| d.id == atual) {
            self.rolagem_decks.scroll_to_item(aba);
        }
    }

    pub(super) fn novo_deck(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminar_renomes(cx);
        if self.decks.novo().is_some() {
            self.deck_mudou(window, cx);
        } else {
            self.avisar_limite_de_decks(cx);
        }
    }

    pub(super) fn duplicar_deck(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminar_renomes(cx);
        let nome = format!("{} ({})", self.decks.atual().nome, self.t("cópia", "copy"));
        if self.decks.duplicar(nome).is_some() {
            self.deck_mudou(window, cx);
        } else {
            self.avisar_limite_de_decks(cx);
        }
    }

    fn avisar_limite_de_decks(&mut self, cx: &mut Context<Self>) {
        let texto = self.t("Limite de decks:", "Deck limit:");
        self.aviso = Some(format!("{texto} {MAXIMO}"));
        cx.notify();
    }

    pub(super) fn renomear_deck(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminar_renomes(cx);
        let id = self.decks.atual().id;
        let nome = self.decks.atual().nome.clone();
        let campo = cx.new(|cx| InputState::new(window, cx).default_value(nome));
        let assinatura = cx.subscribe(&campo, |p, _, evento: &InputEvent, cx| {
            if matches!(evento, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                p.terminar_renome_de_deck(true, cx);
            }
        });
        campo.focus_handle(cx).focus(window, cx);
        // Como no nome do clipe: o campo só recebe a ação depois de desenhado.
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |_, window, cx| {
                window.dispatch_action(Box::new(SelectAll), cx);
            });
        });
        self.renomeando_deck = Some((id, campo, assinatura));
        cx.notify();
    }

    pub(super) fn terminar_renome_de_deck(&mut self, gravar: bool, cx: &mut Context<Self>) {
        let Some((id, campo, _)) = self.renomeando_deck.take() else {
            return;
        };
        let nome = campo.read(cx).value().trim().to_string();
        if let Some(deck) = self.decks.ver_mut(id)
            && gravar
            && !nome.is_empty()
        {
            deck.nome = nome;
        }
        cx.notify();
    }

    /// Remover o deck à vista. Com clipes, pergunta antes.
    pub(super) fn pedir_remover_deck(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.perguntando || self.decks.lista().len() == 1 {
            return;
        }
        self.terminar_renomes(cx);
        let deck = self.decks.atual();
        let (id, clipes) = (deck.id, deck.grade.ocupadas().count());
        if clipes == 0 {
            self.remover_deck(id, window, cx);
            return;
        }
        // A pergunta não quebra linhas sozinha: nome curto e uma frase por linha.
        let mut nome: String = deck.nome.chars().take(16).collect();
        if nome.len() < deck.nome.len() {
            nome.push('…');
        }
        let mensagem = format!("{} \"{nome}\"?", self.t("Remover o deck", "Remove deck"));
        let no_ar = self
            .no_ar
            .iter()
            .flatten()
            .chain(self.proximo.iter().flatten().map(|(a, _)| a))
            .any(|a| a.deck == id);
        let mut detalhe = format!(
            "{} {clipes}\n{}",
            self.t("Clipes no deck:", "Clips in the deck:"),
            self.t("Os vídeos não são apagados.", "Video files are kept.")
        );
        if no_ar {
            detalhe.push('\n');
            detalhe.push_str(self.t("O que está no ar sai da saída.", "What is on air goes off."));
        }
        self.perguntar(
            &mensagem,
            &detalhe,
            &[self.t("Remover", "Remove"), self.t("Cancelar", "Cancel")],
            window,
            cx,
            move |p, resposta, window, cx| {
                if resposta == 0 {
                    p.remover_deck(id, window, cx);
                }
            },
        );
    }

    fn remover_deck(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let era_o_atual = id == self.decks.atual().id;
        let Some(deck) = self.decks.remover(id) else {
            return;
        };
        for camada in 0..CAMADAS {
            if self.proximo[camada]
                .as_ref()
                .is_some_and(|(a, _)| a.deck == id)
            {
                self.proximo[camada] = None;
                self.disparos[camada] += 1;
                self.troca.largar(camada);
            }
            if self.no_ar[camada].as_ref().is_some_and(|a| a.deck == id) {
                self.no_ar[camada] = None;
                self.camadas_mudaram(cx);
            }
        }
        // Um clipe dele ainda sendo examinado não entra mais.
        for ((camada, _), clipe) in deck.grade.ocupadas() {
            if clipe.info.is_none() {
                self.troca.largar(camada);
            }
        }
        self.cargas.retain(|&(d, _), _| d != id);
        // O aviso de vídeos ausentes não cita mais os deste deck.
        if deck.grade.ocupadas().any(|(_, c)| c.indisponivel) && self.avisando_indisponiveis() {
            self.avisar_indisponiveis(cx);
        }
        self.soltar_deck(deck, cx);
        if era_o_atual {
            self.deck_mudou(window, cx);
        }
        cx.notify();
    }

    /// Libera as miniaturas de um deck que saiu.
    pub(super) fn soltar_deck(&mut self, mut deck: Deck<Clipe>, cx: &mut Context<Self>) {
        let celulas: Vec<Celula> = deck.grade.ocupadas().map(|(c, _)| c).collect();
        for celula in celulas {
            let clipe = deck.grade.trocar(celula, None);
            self.soltar_miniatura(clipe, cx);
        }
    }

    /// O nome de um clipe foi solto em outra célula: move (ou troca de lugar);
    /// com Ctrl ao soltar, copia.
    pub(super) fn arrastar_clipe(
        &mut self,
        deck: u64,
        de: Celula,
        para: Celula,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if deck != self.decks.atual().id {
            return;
        }
        self.terminar_renomes(cx);
        let copiar = window.modifiers().control;
        let feito = self.decks.grade_mut().arrastar(de, para, copiar);
        match feito {
            Arraste::Nada => return,
            Arraste::Recusado => {
                self.aviso = Some(
                    self.t(
                        "Para copiar, solte numa célula vazia.",
                        "To copy, drop on an empty slot.",
                    )
                    .to_string(),
                );
                cx.notify();
                return;
            }
            Arraste::Movido | Arraste::Trocados => self.levar_o_que_toca(deck, de, para),
            Arraste::Copiado => {}
        }
        // Os exames das duas células valiam para o conteúdo anterior.
        for celula in [de, para] {
            self.cargas.remove(&(deck, celula));
            if self
                .decks
                .grade()
                .ver(celula)
                .is_some_and(|c| c.info.is_none())
            {
                self.troca.largar(celula.0);
            }
        }
        self.completar_deck(window, cx);
        self.selecionar(para, window, cx);
    }

    /// O que está no ar acompanha o clipe que mudou de coluna. Levado para
    /// outra camada, continua tocando na camada em que está, sem célula.
    fn levar_o_que_toca(&mut self, deck: u64, de: Celula, para: Celula) {
        let entrando = self.proximo.iter_mut().flatten().map(|(a, _)| a);
        for ativo in self.no_ar.iter_mut().flatten().chain(entrando) {
            if ativo.solto || ativo.deck != deck {
                continue;
            }
            let novo = if ativo.celula == de {
                para
            } else if ativo.celula == para {
                de
            } else {
                continue;
            };
            if novo.0 == ativo.celula.0 {
                ativo.celula = novo;
            } else {
                ativo.solto = true;
            }
        }
    }
}
