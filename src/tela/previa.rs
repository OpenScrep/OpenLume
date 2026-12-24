//! Preview Monitor em movimento: um decodificador pequeno e de baixa
//! prioridade, ligado só enquanto há o que mostrar e que não está no ar.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{Context, ImageId as RenderImageId, RenderImage};

use super::{Principal, imagem};
use crate::motor::mistura;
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
    /// O selecionado está no ar numa camada que o monitor não mostra sozinha:
    /// uma cópia reduzida dos quadros dela.
    Camada(usize),
    Arquivo(PathBuf, Info),
}

#[derive(Default)]
pub struct Previa {
    /// Arquivo do decodificador atual; fica mesmo se ele falhar, para não
    /// tentar de novo sem parar.
    caminho: Option<PathBuf>,
    reproducao: Option<Reproducao>,
    pub imagem: Option<Arc<RenderImage>>,
    /// Quadro da camada já copiado e quando.
    copiado: Option<(RenderImageId, Instant)>,
}

impl Previa {
    /// Encerra o `ffmpeg` da prévia.
    pub fn parar(&mut self, cx: &mut Context<Principal>) {
        self.caminho = None;
        self.reproducao = None;
        self.copiado = None;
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
        if self.ativo_em(celula).is_some() {
            return if self.aparecendo() == [celula.0] {
                Fonte::NoAr
            } else {
                Fonte::Camada(celula.0)
            };
        }
        if self.disparada(celula) {
            return Fonte::Parada;
        }
        match self.decks.grade().ver(celula) {
            Some(clipe) => match &clipe.info {
                Some(info) => Fonte::Arquivo(clipe.caminho.clone(), info.clone()),
                None => Fonte::Parada,
            },
            None => Fonte::Parada,
        }
    }

    /// Prévia de um clipe no ar no meio da soma: reduz o quadro que a camada
    /// já decodificou, sem outro decodificador.
    fn copiar_camada(&mut self, camada: usize, cx: &mut Context<Self>) -> Option<Duration> {
        if self.previa.caminho.is_some() {
            self.previa.parar(cx);
        }
        let quadro = self.no_ar[camada].as_ref()?.quadro.clone()?;
        let intervalo = Duration::from_secs(1) / FPS;
        if let Some((id, quando)) = self.previa.copiado {
            let passou = quando.elapsed();
            if id == quadro.id || passou < intervalo {
                return Some(
                    intervalo
                        .saturating_sub(passou)
                        .max(Duration::from_millis(15)),
                );
            }
        }
        let tamanho = quadro.size(0);
        let de = (tamanho.width.0 as u32, tamanho.height.0 as u32);
        let para = video::caber(de.0, de.1, LIMITE);
        let dados = mistura::reduzir(quadro.as_bytes(0)?, de, para);
        if let Some(antiga) = std::mem::replace(&mut self.previa.imagem, imagem(para, dados)) {
            cx.drop_image(antiga, None);
        }
        self.previa.copiado = Some((quadro.id, Instant::now()));
        if !self.tocando() {
            cx.notify();
        }
        Some(intervalo)
    }

    /// Volta do relógio da prévia. Devolve quando chamar de novo, se ativa.
    pub(super) fn avancar_previa(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let (caminho, info) = match self.fonte_da_previa() {
            Fonte::Arquivo(caminho, info) => (caminho, info),
            Fonte::Camada(camada) => return self.copiar_camada(camada, cx),
            Fonte::Parada | Fonte::NoAr => {
                if self.previa.caminho.is_some() || self.previa.copiado.is_some() {
                    self.previa.parar(cx);
                    cx.notify();
                }
                return None;
            }
        };
        if self.previa.caminho.as_ref() != Some(&caminho) {
            self.previa.parar(cx);
            cx.notify();
            // Um disparo em andamento tem a vez.
            if self.proximo.iter().any(Option::is_some) {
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
                if !self.tocando() {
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
