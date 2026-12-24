//! Composition: nova, abrir, salvar, reabrir a última e não perder alterações.

use std::path::{Path, PathBuf};

use gpui_kit::{Context, PathPromptOptions, PromptLevel, Window};

use super::{Clipe, Principal};
use crate::config;
use crate::motor::composicao::{CAMADAS, COLUNAS};
use crate::motor::projeto::{Camada, ClipeSalvo, EXTENSAO, Projeto};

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
        let mut clipes = Vec::new();
        for camada in 0..CAMADAS {
            for coluna in 0..COLUNAS {
                if let Some(c) = self.grade.ver((camada, coluna)) {
                    clipes.push((
                        (camada, coluna),
                        ClipeSalvo {
                            caminho: c.caminho.clone(),
                            nome: c.nome.clone(),
                            repetir: c.repetir,
                        },
                    ));
                }
            }
        }
        Projeto {
            opacidade: self.opacidade_composicao,
            camadas: std::array::from_fn(|i| Camada {
                opacidade: self.opacidades[i],
                oculta: self.ocultas[i],
            }),
            clipes,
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
        self.terminar_renome(true, cx);
        if !self.alterada() {
            self.executar(depois, window, cx);
            return;
        }
        self.perguntando = true;
        let resposta = window.prompt(
            PromptLevel::Warning,
            self.t(
                "A composição tem alterações não salvas.",
                "The composition has unsaved changes.",
            ),
            Some(self.t(
                "Sem salvar, elas serão perdidas.",
                "If you don't save, they will be lost.",
            )),
            &[
                self.t("Salvar", "Save"),
                self.t("Descartar", "Discard"),
                self.t("Cancelar", "Cancel"),
            ],
            cx,
        );
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |p, window, cx| {
                    p.perguntando = false;
                    match resposta {
                        Ok(0) => p.salvar(Some(depois), window, cx),
                        Ok(1) => p.executar(depois, window, cx),
                        _ => {}
                    }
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
        self.terminar_renome(true, cx);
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
        self.terminar_renome(true, cx);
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
                        Ok(Ok(Some(mut caminho))) => {
                            if !crate::motor::projeto::e_composicao(&caminho) {
                                let mut nome = caminho.into_os_string();
                                nome.push(".");
                                nome.push(EXTENSAO);
                                caminho = nome.into();
                            }
                            if p.gravar_em(caminho, cx)
                                && let Some(depois) = depois
                            {
                                p.executar(depois, window, cx);
                            }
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
            .filter(|m| m.is_file() && m.len() <= 1_000_000)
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
        self.proximo = None;
        self.selecionado = None;
        self.previa_arquivo = None;
        self.previa.parar(cx);
        self.tirar_do_ar(cx);
        // Exames ainda em andamento deixam de valer.
        for carga in self.cargas.iter_mut().flatten() {
            *carga += 1;
        }
        let mut antiga = std::mem::take(&mut self.grade);
        for camada in 0..CAMADAS {
            for coluna in 0..COLUNAS {
                let clipe = antiga.trocar((camada, coluna), None);
                self.soltar_miniatura(clipe, cx);
            }
        }
        self.opacidade_composicao = projeto.opacidade;
        self.fader_composicao
            .update(cx, |s, cx| s.set_value(projeto.opacidade, window, cx));
        for (camada, ajuste) in projeto.camadas.iter().enumerate() {
            self.opacidades[camada] = ajuste.opacidade;
            self.ocultas[camada] = ajuste.oculta;
            self.faders[camada].update(cx, |s, cx| s.set_value(ajuste.opacidade, window, cx));
        }
        self.sincronizar_fader_camada(window, cx);
        for (celula, clipe) in &projeto.clipes {
            self.grade.trocar(
                *celula,
                Some(Clipe {
                    caminho: clipe.caminho.clone(),
                    nome: clipe.nome.clone(),
                    info: None,
                    miniatura: None,
                    repetir: clipe.repetir,
                    indisponivel: false,
                }),
            );
        }
        for (celula, _) in &projeto.clipes {
            self.completar(*celula, false, window, cx);
        }
        self.salvo = self.projeto_atual().xml();
        self.publicar(cx);
    }
}
