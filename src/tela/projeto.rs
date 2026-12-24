//! Composition: nova, abrir, salvar, reabrir a última e não perder alterações.

use std::path::{Path, PathBuf};

use gpui_kit::{Context, PathPromptOptions, PromptLevel, Window};

use super::{Clipe, Principal};
use crate::config;
use crate::motor::composicao::Grade;
use crate::motor::projeto::{
    Camada, ClipeSalvo, DeckSalvo, EXTENSAO, Projeto, TAMANHO_MAXIMO, e_composicao,
};

/// O que fazer depois de resolver as alterações não salvas.
#[derive(Clone)]
pub(super) enum Depois {
    Nova,
    /// Sem caminho, pergunta qual arquivo.
    Abrir(Option<PathBuf>),
    Sair,
}

impl Principal {
    pub(super) fn projeto_atual(&self) -> Projeto {
        let decks = self
            .decks
            .lista()
            .iter()
            .map(|d| DeckSalvo {
                nome: d.nome.clone(),
                clipes: d
                    .grade
                    .ocupadas()
                    .map(|(celula, c)| {
                        let clipe = ClipeSalvo {
                            caminho: c.caminho.clone(),
                            nome: c.nome.clone(),
                            repetir: c.repetir,
                        };
                        (celula, clipe)
                    })
                    .collect(),
            })
            .collect();
        Projeto {
            opacidade: self.opacidade_composicao,
            camadas: std::array::from_fn(|i| Camada {
                opacidade: self.opacidades[i],
                oculta: self.ocultas[i],
                mescla: self.mesclas[i],
                solo: self.solo == Some(i),
                ignora_coluna: self.ignora_coluna[i],
            }),
            decks,
        }
    }

    fn alterada(&self) -> bool {
        self.projeto_atual().xml() != self.salvo
    }

    /// Nome do arquivo na barra de título; `*` marca o que não foi salvo.
    pub(super) fn atualizar_titulo(&mut self, window: &mut Window) {
        let alterada = self.alterada();
        let nome = self
            .arquivo
            .as_deref()
            .and_then(Path::file_stem)
            .map(|n| n.to_string_lossy().into_owned())
            .or_else(|| alterada.then(|| self.t("sem título", "untitled").to_string()));
        let titulo = match nome {
            Some(nome) => format!("OpenLume - {nome}{}", if alterada { " *" } else { "" }),
            None => "OpenLume".into(),
        };
        if titulo != self.titulo {
            window.set_window_title(&titulo);
            self.titulo = titulo;
        }
    }

    /// Executa a ação, perguntando antes se há o que perder.
    pub(super) fn pedir(&mut self, depois: Depois, window: &mut Window, cx: &mut Context<Self>) {
        if self.perguntando {
            return;
        }
        self.terminar_renomes(cx);
        // Nova e Abrir tiram da saída o que está tocando.
        let apaga_a_saida = matches!(depois, Depois::Nova | Depois::Abrir(_)) && self.algo_no_ar();
        if self.alterada() {
            let detalhe = if apaga_a_saida {
                self.t(
                    "O clipe no ar vai sair da saída.",
                    "The clip on air leaves the output.",
                )
            } else {
                self.t(
                    "Sem salvar, elas serão perdidas.",
                    "If you don't save, they will be lost.",
                )
            };
            self.perguntar(
                self.t(
                    "A composição tem alterações não salvas.",
                    "The composition has unsaved changes.",
                ),
                detalhe,
                &[
                    self.t("Salvar", "Save"),
                    self.t("Descartar", "Discard"),
                    self.t("Cancelar", "Cancel"),
                ],
                window,
                cx,
                move |p, resposta, window, cx| match resposta {
                    0 => p.salvar(Some(depois), window, cx),
                    1 => p.executar(depois, window, cx),
                    _ => {}
                },
            );
        } else if apaga_a_saida {
            self.perguntar(
                self.t("Há um clipe no ar.", "A clip is on air."),
                self.t("A saída vai apagar.", "The output will go black."),
                &[
                    self.t("Continuar", "Continue"),
                    self.t("Cancelar", "Cancel"),
                ],
                window,
                cx,
                move |p, resposta, window, cx| {
                    if resposta == 0 {
                        p.executar(depois, window, cx);
                    }
                },
            );
        } else {
            self.executar(depois, window, cx);
        }
    }

    /// Pergunta na janela principal. Enquanto espera, o mouse não alcança os
    /// controles de trás.
    pub(super) fn perguntar(
        &mut self,
        mensagem: &str,
        detalhe: &str,
        botoes: &[&str],
        window: &mut Window,
        cx: &mut Context<Self>,
        responder: impl FnOnce(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.perguntando = true;
        self.bloqueada = true;
        let resposta = window.prompt(PromptLevel::Warning, mensagem, Some(detalhe), botoes, cx);
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |p, window, cx| {
                    p.perguntando = false;
                    p.bloqueada = false;
                    if let Ok(resposta) = resposta {
                        responder(p, resposta, window, cx);
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    fn executar(&mut self, depois: Depois, window: &mut Window, cx: &mut Context<Self>) {
        match depois {
            Depois::Nova => {
                self.aplicar(Projeto::default(), window, cx);
                self.lembrar(None);
                self.aviso = None;
            }
            Depois::Abrir(Some(caminho)) => self.abrir_composicao(&caminho, window, cx),
            Depois::Abrir(None) => self.escolher_composicao(window, cx),
            Depois::Sair => {
                self.parar_tudo();
                cx.quit();
            }
        }
        cx.notify();
    }

    /// Fechar a janela principal: `true` se pode fechar já.
    pub fn pode_fechar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Um nome ainda no campo conta como alteração.
        if !self.perguntando {
            self.terminar_renomes(cx);
        }
        if self.medicao.is_some() || (!self.perguntando && !self.alterada()) {
            return true;
        }
        self.pedir(Depois::Sair, window, cx);
        false
    }

    /// Grava no arquivo atual; na primeira vez, pergunta onde.
    pub(super) fn salvar(
        &mut self,
        depois: Option<Depois>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.perguntando {
            return;
        }
        self.terminar_renomes(cx);
        match self.arquivo.clone() {
            Some(caminho) => {
                if self.gravar_em(caminho, cx)
                    && let Some(depois) = depois
                {
                    self.executar(depois, window, cx);
                }
            }
            None => self.salvar_como(depois, window, cx),
        }
    }

    pub(super) fn salvar_como(
        &mut self,
        depois: Option<Depois>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.perguntando {
            return;
        }
        self.terminar_renomes(cx);
        let pasta = self
            .arquivo
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(config::pasta_de_composicoes)
            .unwrap_or_else(|| PathBuf::from("."));
        let _ = std::fs::create_dir_all(&pasta);
        let nome = self
            .arquivo
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(
                || format!("Composition.{EXTENSAO}"),
                |n| n.to_string_lossy().into_owned(),
            );
        self.perguntando = true;
        let resposta = cx.prompt_for_new_path(&pasta, Some(&nome));
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |p, window, cx| {
                    p.perguntando = false;
                    match resposta {
                        Ok(Ok(Some(escolhido))) => {
                            p.salvar_no_escolhido(escolhido, depois, window, cx);
                        }
                        Ok(Ok(None)) | Err(_) => {}
                        // Sem janela de arquivos: grava na pasta padrão e diz
                        // onde, sem seguir adiante, para o aviso ser lido.
                        Ok(Err(_)) => p.salvar_na_pasta_padrao(&pasta, cx),
                    }
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    /// A janela de arquivos só confirmou o nome como foi digitado: se a
    /// extensão foi posta depois e o arquivo existe, confirma antes.
    fn salvar_no_escolhido(
        &mut self,
        escolhido: PathBuf,
        depois: Option<Depois>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (caminho, confirmar) = destino_de_salvar(escolhido, self.arquivo.as_deref());
        if !confirmar {
            self.gravar_e_seguir(caminho, depois, window, cx);
            return;
        }
        let nome = caminho
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mensagem = format!(
            "{} {nome}",
            self.t("Já existe o arquivo", "The file already exists:")
        );
        self.perguntar(
            &mensagem,
            self.t("Substituir apaga o que há nele.", "Replacing erases it."),
            &[
                self.t("Substituir", "Replace"),
                self.t("Cancelar", "Cancel"),
            ],
            window,
            cx,
            move |p, resposta, window, cx| {
                if resposta == 0 {
                    p.gravar_e_seguir(caminho, depois, window, cx);
                }
            },
        );
    }

    fn gravar_e_seguir(
        &mut self,
        caminho: PathBuf,
        depois: Option<Depois>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.gravar_em(caminho, cx)
            && let Some(depois) = depois
        {
            self.executar(depois, window, cx);
        }
    }

    fn salvar_na_pasta_padrao(&mut self, pasta: &Path, cx: &mut Context<Self>) {
        let livre = (1..1000)
            .map(|n| pasta.join(format!("Composition {n}.{EXTENSAO}")))
            .find(|c| !c.exists());
        let Some(caminho) = livre else {
            return;
        };
        if self.gravar_em(caminho.clone(), cx) {
            self.aviso = Some(format!(
                "{} {}",
                self.t(
                    "A janela de arquivos não abriu. A composição foi salva em:",
                    "The file dialog did not open. The composition was saved to:",
                ),
                caminho.display()
            ));
        }
    }

    /// Gravação atômica. Falha mantém a composição como não salva.
    fn gravar_em(&mut self, caminho: PathBuf, cx: &mut Context<Self>) -> bool {
        let projeto = self.projeto_atual();
        let texto = projeto.xml();
        let resultado = if projeto.gravavel() {
            config::gravar(&caminho, &texto).map_err(|e| e.to_string())
        } else {
            Err(self
                .t(
                    "há um vídeo com caractere inválido no caminho",
                    "a video path has an invalid character",
                )
                .to_string())
        };
        cx.notify();
        match resultado {
            Ok(()) => {
                self.salvo = texto;
                self.lembrar(Some(caminho));
                self.aviso = None;
                true
            }
            Err(erro) => {
                self.aviso = Some(format!(
                    "{} {}: {erro}",
                    self.t("Não foi possível salvar", "Could not save"),
                    caminho.display()
                ));
                false
            }
        }
    }

    /// Guarda qual composição reabrir na próxima vez.
    fn lembrar(&mut self, caminho: Option<PathBuf>) {
        self.arquivo = caminho.clone();
        self.config.composicao = caminho;
        self.config.gravar();
    }

    fn escolher_composicao(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.perguntando = true;
        let resposta = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.t("Abrir", "Open").to_string().into()),
        });
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |p, window, cx| {
                    p.perguntando = false;
                    match resposta {
                        Ok(Ok(Some(caminhos))) => {
                            if let Some(caminho) = caminhos.into_iter().next() {
                                p.abrir_composicao(&caminho, window, cx);
                            }
                        }
                        Ok(Ok(None)) | Err(_) => {}
                        Ok(Err(erro)) => {
                            let texto = p.t(
                                "Não foi possível abrir a janela de arquivos. Arraste a \
                                 composição para cá ou rode: openlume <arquivo>. Detalhe:",
                                "Could not open the file dialog. Drag the composition here or \
                                 run: openlume <file>. Detail:",
                            );
                            p.aviso = Some(format!("{texto} {erro}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    /// Arquivo ausente ou inválido só avisa: a grade atual fica como está.
    pub fn abrir_composicao(
        &mut self,
        caminho: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let caminho = std::path::absolute(caminho).unwrap_or_else(|_| caminho.to_path_buf());
        let lido = std::fs::metadata(&caminho)
            .ok()
            .filter(|m| m.is_file() && m.len() <= TAMANHO_MAXIMO as u64)
            .and_then(|_| std::fs::read_to_string(&caminho).ok())
            .and_then(|t| Projeto::de_xml(&t));
        match lido {
            Some(projeto) => {
                self.aviso = None;
                self.aplicar(projeto, window, cx);
                self.lembrar(Some(caminho));
            }
            None => {
                self.aviso = Some(format!(
                    "{} {}",
                    self.t(
                        "Composição não encontrada ou inválida:",
                        "Composition not found or invalid:",
                    ),
                    caminho.display()
                ));
            }
        }
        cx.notify();
    }

    /// Troca a grade e os ajustes. Os vídeos são examinados em segundo plano.
    fn aplicar(&mut self, projeto: Projeto, window: &mut Window, cx: &mut Context<Self>) {
        self.renomeando = None;
        self.selecionado = None;
        self.fechar_previa_arquivo(cx);
        self.previa.parar(cx);
        self.ejetar_tudo(cx);
        // Exames ainda em andamento deixam de valer.
        self.cargas.clear();
        self.renomeando_deck = None;
        self.opacidade_composicao = projeto.opacidade;
        self.fader_composicao
            .update(cx, |s, cx| s.set_value(projeto.opacidade, window, cx));
        for (camada, ajuste) in projeto.camadas.iter().enumerate() {
            self.opacidades[camada] = ajuste.opacidade;
            self.ocultas[camada] = ajuste.oculta;
            self.mesclas[camada] = ajuste.mescla;
            self.ignora_coluna[camada] = ajuste.ignora_coluna;
            self.faders[camada].update(cx, |s, cx| s.set_value(ajuste.opacidade, window, cx));
        }
        self.solo = projeto.camadas.iter().position(|c| c.solo);
        self.sincronizar_fader_camada(window, cx);
        let antigos = self.decks.substituir(projeto.decks.into_iter().map(|d| {
            let mut grade = Grade::default();
            for (celula, clipe) in d.clipes {
                grade.trocar(
                    celula,
                    Some(Clipe {
                        caminho: clipe.caminho,
                        nome: clipe.nome,
                        info: None,
                        miniatura: None,
                        repetir: clipe.repetir,
                        indisponivel: false,
                    }),
                );
            }
            (d.nome, grade)
        }));
        for deck in antigos {
            self.soltar_deck(deck, cx);
        }
        self.mostrar_aba_do_deck();
        // Só o deck à vista é examinado já; os outros, ao serem abertos.
        self.completar_deck(window, cx);
        self.salvo = self.projeto_atual().xml();
        self.publicar(cx);
    }
}

/// Onde gravar o nome escolhido em "Salvar como", e se é preciso confirmar a
/// substituição de um arquivo que a janela não mostrou.
fn destino_de_salvar(escolhido: PathBuf, atual: Option<&Path>) -> (PathBuf, bool) {
    if e_composicao(&escolhido) {
        return (escolhido, false);
    }
    let mut nome = escolhido.into_os_string();
    nome.push(".");
    nome.push(EXTENSAO);
    let caminho = PathBuf::from(nome);
    let confirmar = caminho.exists() && atual != Some(caminho.as_path());
    (caminho, confirmar)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn salvar_como_sem_extensao_nao_sobrescreve_sem_confirmar() {
        let pasta = std::env::temp_dir().join(format!("openlume-salvar-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let existente = pasta.join("show.olcomp");
        std::fs::write(&existente, "x").unwrap();

        let sem = |nome: &str, atual| destino_de_salvar(pasta.join(nome), atual);
        assert_eq!(sem("show", None), (existente.clone(), true));
        assert_eq!(sem("novo", None), (pasta.join("novo.olcomp"), false));
        // Regravar a composição aberta não precisa perguntar.
        assert_eq!(sem("show", Some(&existente)), (existente.clone(), false));
        // Com a extensão, a própria janela de arquivos já confirmou.
        assert_eq!(sem("show.olcomp", None), (existente.clone(), false));

        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
