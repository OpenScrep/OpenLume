//! Relógio de um clipe tocando: tocar, pausar, repetir e contar quadros.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use super::video::{Decodificador, Erro, Info, Mensagem};

/// Quadros realmente desenhados na janela que está sendo medida.
#[derive(Clone, Default)]
pub struct Contador(Rc<Cell<(u64, u64)>>);

impl Contador {
    /// Chamado no desenho: conta cada quadro do vídeo uma vez só.
    pub fn desenhou(&self, numero: u64) {
        let (ultimo, total) = self.0.get();
        if numero != ultimo {
            self.0.set((numero, total + 1));
        }
    }

    pub fn total(&self) -> u64 {
        self.0.get().1
    }
}

/// O que aconteceu numa volta do relógio.
pub enum Passo {
    /// Quadro BGRA que deve aparecer agora.
    Quadro(Vec<u8>),
    /// Cedo demais, fila vazia, pausado ou parado no último quadro.
    Nada,
    /// O ffmpeg parou; traz a última linha de erro dele.
    Falhou(String),
}

pub struct Reproducao {
    pub info: Info,
    pub tamanho: (u32, u32),
    decodificador: Decodificador,
    /// Instante do primeiro quadro, deslocado pelas pausas.
    pub inicio: Option<Instant>,
    /// Quadros já retirados da fila.
    consumidos: u64,
    pausado_em: Option<Instant>,
    /// Sem repetição, o quadro em que o clipe para.
    parar_em: Option<u64>,
    pub contador: Contador,
    amostra: (Instant, u64),
    pub fps_exibido: f64,
}

impl Reproducao {
    pub fn iniciar(
        caminho: &Path,
        info: Info,
        tamanho: (u32, u32),
        repetir: bool,
    ) -> Result<Self, Erro> {
        let decodificador = Decodificador::iniciar(caminho, &info, tamanho, false)?;
        let mut reproducao = Self::com(info, tamanho, decodificador);
        reproducao.repetir(repetir);
        Ok(reproducao)
    }

    /// Para o Preview Monitor: pequena, repetindo e sem disputar o processador.
    pub fn previa(caminho: &Path, info: Info, tamanho: (u32, u32)) -> Result<Self, Erro> {
        let decodificador = Decodificador::iniciar(caminho, &info, tamanho, true)?;
        Ok(Self::com(info, tamanho, decodificador))
    }

    fn com(info: Info, tamanho: (u32, u32), decodificador: Decodificador) -> Self {
        Self {
            info,
            tamanho,
            decodificador,
            inicio: None,
            consumidos: 0,
            pausado_em: None,
            parar_em: None,
            contador: Contador::default(),
            amostra: (Instant::now(), 0),
            fps_exibido: 0.0,
        }
    }

    /// Liga ou desliga a repetição. Sem ela, o clipe para no fim do ciclo atual.
    pub fn repetir(&mut self, repetir: bool) {
        self.repetir_em(repetir, Instant::now());
    }

    fn repetir_em(&mut self, repetir: bool, agora: Instant) {
        let estava_parado = self.terminou();
        self.parar_em = self
            .info
            .duracao
            .filter(|_| !repetir)
            .map(|d| fim_do_ciclo(self.consumidos, (d * self.info.fps).round() as u64));
        // Voltando a tocar um clipe parado: o tempo parado não conta, senão os
        // quadros "atrasados" sairiam todos de uma vez, acelerados.
        if estava_parado && !self.terminou() && self.inicio.is_some() {
            let tocado = Duration::from_secs_f64(self.consumidos as f64 / self.info.fps);
            self.inicio = self.pausado_em.unwrap_or(agora).checked_sub(tocado);
        }
    }

    /// Chegou ao fim sem repetição.
    pub fn terminou(&self) -> bool {
        self.parar_em.is_some_and(|fim| self.consumidos >= fim)
    }

    pub fn pausado(&self) -> bool {
        self.pausado_em.is_some()
    }

    pub fn pausar(&mut self, pausar: bool) {
        let agora = Instant::now();
        match (pausar, self.pausado_em) {
            (true, None) => self.pausado_em = Some(agora),
            (false, Some(desde)) => {
                self.inicio = self.inicio.map(|i| i + (agora - desde));
                self.pausado_em = None;
                self.amostra = (agora, self.contador.total());
            }
            _ => {}
        }
    }

    /// Quadros que já deveriam ter aparecido.
    fn devidos(&self, agora: Instant) -> u64 {
        let agora = self.pausado_em.unwrap_or(agora);
        let devidos = self.inicio.map_or(0, |inicio| {
            (agora.saturating_duration_since(inicio).as_secs_f64() * self.info.fps) as u64 + 1
        });
        self.parar_em.map_or(devidos, |fim| devidos.min(fim))
    }

    pub fn perdidos(&self, agora: Instant) -> u64 {
        // O quadro da vez pode ainda não ter sido desenhado.
        self.devidos(agora)
            .saturating_sub(self.contador.total() + 1)
    }

    pub fn avancar(&mut self, agora: Instant) -> Passo {
        if agora - self.amostra.0 >= Duration::from_secs(1) {
            let total = self.contador.total();
            self.fps_exibido =
                (total - self.amostra.1) as f64 / (agora - self.amostra.0).as_secs_f64();
            self.amostra = (agora, total);
        }
        if self.pausado() && self.inicio.is_some() {
            return Passo::Nada;
        }
        // Atrasado? Retira os quadros vencidos e mostra só o mais novo.
        let devidos = if self.terminou() {
            0
        } else {
            self.devidos(agora).max(1)
        };
        let mut novo = None;
        while self.consumidos < devidos {
            match self.decodificador.quadros.try_recv() {
                Ok(Mensagem::Quadro(dados)) => {
                    self.consumidos += 1;
                    novo = Some(dados);
                }
                Ok(Mensagem::Fim(erro)) => return Passo::Falhou(erro),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Passo::Falhou(String::new()),
            }
        }
        match novo {
            Some(dados) => {
                self.inicio.get_or_insert(agora);
                Passo::Quadro(dados)
            }
            None => Passo::Nada,
        }
    }

    /// Quando o próximo quadro vence.
    pub fn proximo(&self) -> Option<Instant> {
        self.inicio
            .map(|i| i + Duration::from_secs_f64(self.consumidos as f64 / self.info.fps))
    }
}

/// Próximo múltiplo do ciclo depois dos quadros já consumidos.
fn fim_do_ciclo(consumidos: u64, ciclo: u64) -> u64 {
    let ciclo = ciclo.max(1);
    consumidos.div_ceil(ciclo).max(1) * ciclo
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn para_no_fim_do_ciclo_atual() {
        assert_eq!(fim_do_ciclo(0, 240), 240);
        assert_eq!(fim_do_ciclo(100, 240), 240);
        assert_eq!(fim_do_ciclo(241, 240), 480);
    }

    #[test]
    fn religar_o_loop_nao_acelera() {
        let (envio, quadros) = std::sync::mpsc::channel();
        let info = Info {
            largura: 2,
            altura: 2,
            taxa: "10/1".into(),
            fps: 10.0,
            duracao: Some(1.0),
        };
        let mut clipe = Reproducao::com(info, (2, 2), Decodificador::falso(quadros));
        let enviar = |n| {
            for _ in 0..n {
                envio.send(Mensagem::Quadro(vec![0; 16])).unwrap();
            }
        };
        let t0 = Instant::now() + Duration::from_secs(100);
        clipe.repetir_em(false, t0);
        enviar(10);
        clipe.avancar(t0);
        clipe.avancar(t0 + Duration::from_secs(2));
        assert!(clipe.terminou());

        let depois = t0 + Duration::from_secs(60);
        clipe.repetir_em(true, depois);
        enviar(5);
        clipe.avancar(depois);
        assert!(clipe.consumidos <= 11, "consumiu {}", clipe.consumidos);
        clipe.avancar(depois + Duration::from_millis(250));
        assert!((12..=13).contains(&clipe.consumidos));
    }
}
