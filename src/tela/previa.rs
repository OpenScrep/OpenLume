//! Preview Monitor em movimento: um decodificador pequeno e de baixa
//! prioridade, ligado só enquanto há o que mostrar e que não está no ar.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{Context, RenderImage};

use super::{Principal, imagem};
use crate::motor::reproducao::{Passo, Reproducao};
use crate::motor::video::{self, Info};

/// Maior tamanho e taxa da prévia.
const LIMITE: (u32, u32) = (320, 180);
const FPS: u32 = 15;

/// O que o Preview Monitor mostra.
pub enum Fonte {
    /// Imagem parada (ou nada): clipe indisponível ou entrando no ar.
    Parada,
    /// O clipe selecionado é o que está no ar: repete o quadro do monitor,
    /// sem abrir outro decodificador.
    NoAr,
    Arquivo(PathBuf, Info),
}

#[derive(Default)]
pub struct Previa {
    /// Arquivo do decodificador atual; fica mesmo se ele falhar, para não
    /// tentar de novo sem parar.
    caminho: Option<PathBuf>,
    reproducao: Option<Reproducao>,
    pub imagem: Option<Arc<RenderImage>>,
}

impl Previa {
    /// Encerra o `ffmpeg` da prévia.
    pub fn parar(&mut self, cx: &mut Context<Principal>) {
        self.caminho = None;
        self.reproducao = None;
        if let Some(antiga) = self.imagem.take() {
            cx.drop_image(antiga, None);
        }
    }
}

/// A prévia roda em taxa menor que a do vídeo, nunca maior.
fn reduzida(info: &Info) -> Info {
    let mut leve = info.clone();
    if leve.fps > f64::from(FPS) {
        leve.fps = f64::from(FPS);
        leve.taxa = format!("{FPS}/1");
    }
    leve.duracao = None;
    leve
}

impl Principal {
    pub(super) fn fonte_da_previa(&self) -> Fonte {
        if let Some(arquivo) = &self.previa_arquivo {
            return match &arquivo.info {
                Some(info) => Fonte::Arquivo(arquivo.caminho.clone(), info.clone()),
                None => Fonte::Parada,
            };
        }
        let Some(celula) = self.selecionado else {
            return Fonte::Parada;
        };
        if self.no_ar.as_ref().is_some_and(|a| a.celula == celula) {
            return Fonte::NoAr;
        }
        if self
            .proximo
            .as_ref()
            .is_some_and(|(a, _)| a.celula == celula)
        {
            return Fonte::Parada;
        }
        match self.grade.ver(celula) {
            Some(clipe) => match &clipe.info {
                Some(info) => Fonte::Arquivo(clipe.caminho.clone(), info.clone()),
                None => Fonte::Parada,
            },
            None => Fonte::Parada,
        }
    }

    /// Volta do relógio da prévia. Devolve quando chamar de novo, se ativa.
    pub(super) fn avancar_previa(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let Fonte::Arquivo(caminho, info) = self.fonte_da_previa() else {
            if self.previa.caminho.is_some() {
                self.previa.parar(cx);
                cx.notify();
            }
            return None;
        };
        if self.previa.caminho.as_ref() != Some(&caminho) {
            self.previa.parar(cx);
            cx.notify();
            // Um disparo em andamento tem a vez.
            if self.proximo.is_some() {
                return None;
            }
            let tamanho = video::caber(info.largura, info.altura, LIMITE);
            self.previa.reproducao = Reproducao::previa(&caminho, reduzida(&info), tamanho).ok();
            self.previa.caminho = Some(caminho);
        }
        let reproducao = self.previa.reproducao.as_mut()?;
        let agora = Instant::now();
        match reproducao.avancar(agora) {
            Passo::Quadro(dados) => {
                let tamanho = reproducao.tamanho;
                if let Some(nova) = imagem(tamanho, dados)
                    && let Some(antiga) = self.previa.imagem.replace(nova)
                {
                    cx.drop_image(antiga, None);
                }
                // Com o vídeo no ar, o monitor já redesenha a janela: a prévia
                // pega carona e não rouba desenho da saída.
                let tocando = self
                    .no_ar
                    .as_ref()
                    .is_some_and(|a| !a.reproducao.pausado() && !a.reproducao.terminou());
                if !tocando {
                    cx.notify();
                }
            }
            Passo::Falhou(_) => {
                self.previa.reproducao = None;
                return None;
            }
            Passo::Nada => {}
        }
        let reproducao = self.previa.reproducao.as_ref()?;
        Some(reproducao.proximo().map_or(Duration::from_millis(5), |v| {
            v.saturating_duration_since(Instant::now())
                .max(Duration::from_millis(5))
        }))
    }
}
