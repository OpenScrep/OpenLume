//! Presets do Advanced Output e as caixas de diálogo.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext as _, Context, Focusable as _, Window};

use super::{Dialogo, Editor, Item, Pergunta, rotulo_do_monitor};
use crate::config;
use crate::motor::avancada::Avancada;

/// Nome que serve de arquivo no Windows e no Linux.
fn nome_de_arquivo(nome: &str) -> Option<String> {
    let nome = nome.trim().trim_end_matches('.').to_string();
    let valido = !nome.is_empty()
        && nome.chars().count() <= 60
        && !nome.starts_with('.')
        && !nome
            .chars()
            .any(|c| c.is_control() || "/\\:*?\"<>|".contains(c));
    valido.then_some(nome)
}

fn arquivo(pasta: &Path, nome: &str) -> PathBuf {
    pasta.join(format!("{nome}.xml"))
}

pub(super) fn listar() -> Vec<String> {
    let Some(pasta) = config::pasta_de_presets() else {
        return Vec::new();
    };
    let mut nomes: Vec<String> = std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let caminho = e.path();
            (caminho.extension()? == "xml")
                .then(|| caminho.file_stem()?.to_str().map(str::to_string))?
        })
        .collect();
    nomes.sort_by_key(|n| n.to_lowercase());
    nomes
}

/// O nome do preset em uso fica ao lado da configuração, para voltar ao abrir.
fn arquivo_do_nome() -> Option<PathBuf> {
    config::pasta_do_programa().map(|p| p.join("advanced-preset.txt"))
}

pub(super) fn lembrado() -> Option<String> {
    let nome = nome_de_arquivo(&std::fs::read_to_string(arquivo_do_nome()?).ok()?)?;
    arquivo(&config::pasta_de_presets()?, &nome)
        .exists()
        .then_some(nome)
}

impl Editor {
    fn usar_preset(&mut self, nome: Option<String>) {
        if let Some(caminho) = arquivo_do_nome() {
            // Só o rótulo depende disto: se não gravar, o menu pede o nome de novo.
            let _ = std::fs::write(caminho, nome.as_deref().unwrap_or(""));
        }
        self.preset = nome;
    }

    fn gravar_preset(&mut self, nome: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let pasta = config::pasta_de_presets().ok_or("No documents folder.")?;
        std::fs::create_dir_all(&pasta)
            .and_then(|()| std::fs::write(arquivo(&pasta, nome), self.config(cx).xml()))
            .map_err(|e| format!("Could not save: {e}"))?;
        self.usar_preset(Some(nome.to_string()));
        self.aviso = Some(format!("Preset saved: {nome}"));
        cx.notify();
        Ok(())
    }

    /// Save: grava no preset atual ou pergunta o nome.
    pub(super) fn salvar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.preset.clone() {
            Some(nome) => {
                if let Err(erro) = self.gravar_preset(&nome, cx) {
                    self.aviso = Some(erro);
                }
            }
            None => self.perguntar(Pergunta::SalvarComo, window, cx),
        }
    }

    pub(super) fn carregar_preset(&mut self, nome: &str, cx: &mut Context<Self>) {
        let lido = config::pasta_de_presets()
            .and_then(|p| std::fs::read_to_string(arquivo(&p, nome)).ok())
            .and_then(|t| Avancada::de_xml(&t));
        let Some(mut nova) = lido else {
            self.aviso = Some(format!("Invalid preset file: {nome}"));
            cx.notify();
            return;
        };
        let presentes: Vec<_> = self
            .principal
            .read(cx)
            .dispositivos()
            .into_iter()
            .map(|m| m.0)
            .collect();
        let ausentes: Vec<String> = nova
            .screens
            .iter()
            .filter_map(|s| s.monitor.filter(|m| !presentes.contains(m)))
            .map(|m| rotulo_do_monitor(&m))
            .collect();
        nova.conferir_monitores(&presentes);
        self.aviso = (!ausentes.is_empty()).then(|| {
            format!(
                "Missing display ({}). Screen is now Virtual.",
                ausentes.join("; ")
            )
        });
        self.usar_preset(Some(nome.to_string()));
        self.selecao.clear();
        self.pontos.clear();
        let antes = self.config(cx);
        self.usar(Arc::new(nova), cx);
        self.registrar(antes, cx);
        self.previa(cx);
    }

    pub(super) fn mostrar_na_pasta(&mut self, cx: &mut Context<Self>) {
        let Some(pasta) = config::pasta_de_presets() else {
            return;
        };
        if let Err(erro) = std::fs::create_dir_all(&pasta) {
            self.aviso = Some(format!("Could not open the folder: {erro}"));
            return;
        }
        let alvo = self
            .preset
            .as_deref()
            .map(|n| arquivo(&pasta, n))
            .filter(|a| a.exists())
            .unwrap_or_else(|| pasta.clone());
        self.aviso = Some(format!("Presets folder: {}", pasta.display()));
        cx.reveal_path(&alvo);
        cx.notify();
    }

    pub(super) fn perguntar(
        &mut self,
        pergunta: Pergunta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let config = self.config(cx);
        let inicial = match &pergunta {
            Pergunta::NomeDaScreen(s) => config.screens.get(*s).map(|s| s.nome.clone()),
            Pergunta::NomeDoItem(Item::Slice(s, i)) => config
                .screens
                .get(*s)
                .and_then(|s| s.slices.get(*i))
                .map(|x| x.nome.clone()),
            Pergunta::NomeDoItem(Item::Mascara(s, i)) => config
                .screens
                .get(*s)
                .and_then(|s| s.mascaras.get(*i))
                .map(|x| x.nome.clone()),
            Pergunta::SalvarComo => self.preset.clone(),
            Pergunta::RenomearPreset(nome) | Pergunta::RemoverPreset(nome) => Some(nome.clone()),
        }
        .unwrap_or_default();
        let entrada = cx.new(|cx| InputState::new(window, cx).default_value(inicial));
        let assinatura =
            cx.subscribe_in(&entrada, window, |e, _, evento: &InputEvent, window, cx| {
                if matches!(evento, InputEvent::PressEnter { .. }) {
                    e.responder(window, cx);
                }
            });
        if !matches!(pergunta, Pergunta::RemoverPreset(_)) {
            entrada.focus_handle(cx).focus(window, cx);
        }
        self.dialogo = Some(Dialogo {
            pergunta,
            entrada,
            erro: None,
            substituir: None,
            _assinatura: assinatura,
        });
        cx.notify();
    }

    pub(super) fn responder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut dialogo) = self.dialogo.take() else {
            return;
        };
        let texto = dialogo.entrada.read(cx).value().trim().to_string();
        let erro = self.executar(&mut dialogo, &texto, cx).err();
        match erro {
            Some(erro) => {
                dialogo.erro = Some(erro);
                self.dialogo = Some(dialogo);
            }
            None => self.foco.focus(window, cx),
        }
        cx.notify();
    }

    fn executar(
        &mut self,
        dialogo: &mut Dialogo,
        texto: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        const INVALIDO: &str = "Use a name without / \\ : * ? \" < > | (up to 60 characters).";
        // Sobrescrever pede uma segunda confirmação.
        let mut conferir = |pasta: &Path, nome: &str| {
            if arquivo(pasta, nome).exists() && dialogo.substituir.as_deref() != Some(nome) {
                dialogo.substituir = Some(nome.to_string());
                Err(format!("\"{nome}\" exists. Press OK again to replace it."))
            } else {
                Ok(())
            }
        };
        match dialogo.pergunta.clone() {
            Pergunta::NomeDaScreen(s) => {
                if !texto.is_empty() {
                    let nome: String = texto.chars().take(60).collect();
                    self.alterar(cx, |c| {
                        if let Some(screen) = c.screens.get_mut(s) {
                            screen.nome = nome;
                        }
                    });
                }
            }
            Pergunta::NomeDoItem(item) => {
                if !texto.is_empty() {
                    let nome: String = texto.chars().take(60).collect();
                    self.alterar(cx, |c| match item {
                        Item::Slice(s, i) => {
                            if let Some(x) = c.screens.get_mut(s).and_then(|s| s.slices.get_mut(i))
                            {
                                x.nome = nome;
                            }
                        }
                        Item::Mascara(s, i) => {
                            if let Some(x) =
                                c.screens.get_mut(s).and_then(|s| s.mascaras.get_mut(i))
                            {
                                x.nome = nome;
                            }
                        }
                    });
                }
            }
            Pergunta::SalvarComo => {
                let nome = nome_de_arquivo(texto).ok_or(INVALIDO)?;
                let pasta = config::pasta_de_presets().ok_or("No documents folder.")?;
                if self.preset.as_deref() != Some(&nome) {
                    conferir(&pasta, &nome)?;
                }
                self.gravar_preset(&nome, cx)?;
            }
            Pergunta::RenomearPreset(antigo) => {
                let nome = nome_de_arquivo(texto).ok_or(INVALIDO)?;
                let pasta = config::pasta_de_presets().ok_or("No documents folder.")?;
                if nome != antigo {
                    conferir(&pasta, &nome)?;
                    std::fs::rename(arquivo(&pasta, &antigo), arquivo(&pasta, &nome))
                        .map_err(|e| format!("Could not rename: {e}"))?;
                    if self.preset.as_deref() == Some(&antigo) {
                        self.usar_preset(Some(nome));
                    }
                }
            }
            Pergunta::RemoverPreset(nome) => {
                let pasta = config::pasta_de_presets().ok_or("No documents folder.")?;
                std::fs::remove_file(arquivo(&pasta, &nome))
                    .map_err(|e| format!("Could not remove: {e}"))?;
                if self.preset.as_deref() == Some(&nome) {
                    self.usar_preset(None);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_de_preset_vira_arquivo() {
        assert_eq!(nome_de_arquivo(" Palco 1 "), Some("Palco 1".into()));
        assert_eq!(nome_de_arquivo("../x"), None);
        assert_eq!(nome_de_arquivo("a/b"), None);
        assert_eq!(nome_de_arquivo(""), None);
    }
}
