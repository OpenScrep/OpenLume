//! As camadas no ar: cada uma toca o seu clipe, e a saída é a soma delas.
//! Com uma camada só aparecendo, o quadro decodificado vai direto para a tela,
//! sem composição; com duas ou mais, a soma é feita numa thread à parte.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{Context, RenderImage, Window};

use super::saida::Quadro;
use super::{Principal, imagem};
use crate::motor::composicao::{CAMADAS, Celula};
use crate::motor::mistura::{self, Compositor, Mescla, Parcela, Pedido};
use crate::motor::reproducao::{Contador, Passo, Reproducao};
use crate::motor::video;

const POUCO: Duration = Duration::from_millis(2);
/// Quanto o monitor pode ficar atrás da saída. Maior que o passo dele com vídeo
/// correndo, para só valer quando o quadro seguinte não vem (camadas pausadas).
const ESPERA_MONITOR: Duration = Duration::from_millis(150);

/// O clipe no ar numa camada, ou o que está sendo preparado para entrar.
pub(super) struct Ativo {
    /// Deck e célula do clipe na grade.
    pub deck: u64,
    pub celula: Celula,
    /// O clipe foi levado para outra camada e continua tocando nesta: ainda é
    /// do deck, mas nenhuma célula o representa.
    pub solto: bool,
    pub reproducao: Reproducao,
    /// Último quadro decodificado.
    pub quadro: Option<Arc<RenderImage>>,
}

/// Estado da composição das camadas.
#[derive(Default)]
pub(super) struct Mistura {
    compositor: Option<Compositor>,
    /// Há quadro novo de alguma camada ainda não composto.
    sujo: bool,
    /// Número do último pedido, do último recebido e do mais antigo que ainda
    /// vale: os anteriores podem conter uma camada que já saiu.
    pedido: u64,
    recebido: u64,
    minimo: u64,
    ultimo: Option<Instant>,
    /// Quanto da opacidade vem da imagem atual: a da camada, quando ela vai
    /// direto; 1 na composta, que já a traz aplicada.
    pub(super) base: f32,
    /// Disparos esperando aparecer numa composição: pedido e instante.
    disparos: Vec<(u64, Instant)>,
    /// Tempos das composições desde o último relatório (`OPENLUME_LOG`).
    tempos: Vec<f64>,
    relatorio: Option<Instant>,
}

/// Sem relatório não há quem esvazie a lista: não guarda nada.
fn anotar_tempo(tempos: &mut Vec<f64>, ms: f64, relatando: bool) {
    if relatando {
        tempos.push(ms);
    }
}

/// O monitor ficou para trás e já passou da hora de alcançar a saída.
fn monitor_atrasado(monitor: &Quadro, quadro: &Quadro, parado: Duration) -> bool {
    (monitor.numero != quadro.numero || monitor.opacidade != quadro.opacidade)
        && parado >= ESPERA_MONITOR
}

fn registrar() -> bool {
    std::env::var_os("OPENLUME_LOG").is_some()
}

fn registrar_disparo(espera: Duration) {
    if registrar() {
        eprintln!("disparo_ms={}", espera.as_millis());
    }
}

impl Principal {
    // --- Consultas ------------------------------------------------------

    pub(super) fn ativo_em(&self, celula: Celula) -> Option<&Ativo> {
        self.no_ar[celula.0]
            .as_ref()
            .filter(|a| self.da_celula(a, celula))
    }

    /// O clipe no ar é o desta célula do deck à vista.
    pub(super) fn da_celula(&self, ativo: &Ativo, celula: Celula) -> bool {
        !ativo.solto && ativo.deck == self.decks.atual().id && ativo.celula == celula
    }

    /// O clipe está no ar ou entrando.
    pub(super) fn disparada(&self, celula: Celula) -> bool {
        self.ativo_em(celula).is_some()
            || self.proximo[celula.0]
                .as_ref()
                .is_some_and(|(a, _)| self.da_celula(a, celula))
    }

    pub(super) fn algo_no_ar(&self) -> bool {
        self.no_ar.iter().any(Option::is_some) || self.proximo.iter().any(Option::is_some)
    }

    /// Nem escondida (B) nem deixada de fora pelo solo (S) de outra.
    pub(super) fn visivel(&self, camada: usize) -> bool {
        !self.ocultas[camada] && self.solo.is_none_or(|s| s == camada)
    }

    /// Camadas que aparecem na saída, de baixo para cima.
    pub(super) fn aparecendo(&self) -> Vec<usize> {
        (0..CAMADAS)
            .filter(|&c| {
                self.no_ar[c].as_ref().is_some_and(|a| a.quadro.is_some())
                    && self.visivel(c)
                    && self.opacidades[c] > 0.
            })
            .collect()
    }

    /// A camada que dá o ritmo e os números do rodapé: entre as que aparecem,
    /// a que está correndo com mais quadros por segundo.
    pub(super) fn camada_principal(&self) -> Option<usize> {
        let mut candidatas = self.aparecendo();
        if candidatas.is_empty() {
            candidatas = (0..CAMADAS).filter(|&c| self.no_ar[c].is_some()).collect();
        }
        let nota = |c: usize| {
            self.no_ar[c].as_ref().map_or((false, 0.), |a| {
                let r = &a.reproducao;
                (!r.pausado() && !r.terminou(), r.info.fps)
            })
        };
        candidatas.into_iter().rev().max_by(|&a, &b| {
            nota(a)
                .partial_cmp(&nota(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    pub(super) fn principal(&self) -> Option<&Ativo> {
        self.camada_principal().and_then(|c| self.no_ar[c].as_ref())
    }

    /// Contadores de quadros desenhados das camadas que aparecem.
    pub(super) fn contadores(&self) -> Vec<Contador> {
        self.aparecendo()
            .into_iter()
            .filter_map(|c| self.no_ar[c].as_ref())
            .map(|a| a.reproducao.contador.clone())
            .collect()
    }

    /// Algum clipe no ar está correndo (e redesenhando o monitor).
    pub(super) fn tocando(&self) -> bool {
        self.no_ar
            .iter()
            .flatten()
            .any(|a| !a.reproducao.pausado() && !a.reproducao.terminou())
    }

    // --- Disparar e tirar do ar -----------------------------------------

    /// Limite de decodificação: o maior monitor.
    fn limite(&self) -> (u32, u32) {
        self.telas
            .iter()
            .map(|t| t.pixels)
            .max_by_key(|(l, a)| u64::from(*l) * u64::from(*a))
            .unwrap_or((1920, 1080))
    }

    /// Põe o clipe no ar na camada dele, sem mexer nas outras. O anterior
    /// continua até o primeiro quadro do novo.
    pub(super) fn disparar(&mut self, celula: Celula, window: &mut Window, cx: &mut Context<Self>) {
        // A camada passa a ser deste disparo, e não de uma coluna anterior.
        self.troca.largar(celula.0);
        self.tocar_clipe(self.decks.atual().id, celula, window, cx);
    }

    /// O disparo em si, também o de uma coluna ou o que esperava o exame (o
    /// deck do clipe pode já não ser o da vista).
    pub(super) fn tocar_clipe(
        &mut self,
        deck: u64,
        celula: Celula,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.atualizar_telas(window, cx);
        let limite = self.limite();
        let camada = celula.0;
        self.disparos[camada] += 1;
        let Some(clipe) = self.decks.ver(deck).and_then(|d| d.grade.ver(celula)) else {
            self.troca.largar(camada);
            return;
        };
        let a_vista = deck == self.decks.atual().id;
        let Some(info) = clipe.info.clone() else {
            // Ausente ou ainda não examinado: tenta de novo e toca.
            if a_vista {
                self.selecionado = Some(celula);
            }
            self.completar(deck, celula, true, window, cx);
            return;
        };
        let tamanho = video::caber(info.largura, info.altura, limite);
        // A prévia sai da frente antes do disparo.
        self.previa.parar(cx);
        let Some(clipe) = self.decks.ver(deck).and_then(|d| d.grade.ver(celula)) else {
            return;
        };
        let pedido = Instant::now();
        match Reproducao::iniciar(&clipe.caminho, info, tamanho, clipe.repetir) {
            Ok(reproducao) => {
                if a_vista {
                    self.selecionado = Some(celula);
                }
                self.fechar_previa_arquivo(cx);
                self.proximo[camada] = Some((
                    Ativo {
                        deck,
                        celula,
                        solto: false,
                        reproducao,
                        quadro: None,
                    },
                    pedido,
                ));
                self.sincronizar_fader_camada(window, cx);
            }
            Err(erro) => {
                self.troca.largar(camada);
                self.avisar(erro, cx);
            }
        }
        cx.notify();
    }

    /// Dispara o clipe de cada camada na coluna. A camada com o espaço vazio
    /// sai do ar quando o primeiro desses clipes entra (na hora, se a coluna
    /// está toda vazia). Camada com Ignore Column Trigger não muda.
    pub(super) fn disparar_coluna(
        &mut self,
        coluna: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let alvos = self.decks.grade().coluna(coluna, &self.ignora_coluna);
        let deck = self.decks.atual().id;
        // O que ainda estava abrindo nessas camadas não entra mais.
        for &((camada, _), _) in &alvos {
            self.disparos[camada] += 1;
            self.proximo[camada] = None;
        }
        for camada in self.troca.disparar(&alvos) {
            self.tirar(camada, cx);
        }
        for (celula, tem_clipe) in alvos {
            if tem_clipe {
                self.tocar_clipe(deck, celula, window, cx);
            }
        }
        cx.notify();
    }

    /// X da camada.
    pub(super) fn ejetar(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.troca.largar(camada);
        self.tirar(camada, cx);
    }

    fn tirar(&mut self, camada: usize, cx: &mut Context<Self>) {
        self.disparos[camada] += 1;
        self.proximo[camada] = None;
        if self.no_ar[camada].take().is_some() {
            self.camadas_mudaram(cx);
        }
        cx.notify();
    }

    /// X da composição.
    pub(super) fn ejetar_tudo(&mut self, cx: &mut Context<Self>) {
        for camada in 0..CAMADAS {
            self.ejetar(camada, cx);
        }
    }

    // --- Saída ----------------------------------------------------------

    /// Opacidade final do quadro atual.
    fn opacidade_final(&self) -> f32 {
        if self.apagao {
            0.
        } else {
            self.mistura.base * self.opacidade_composicao
        }
    }

    /// Uma camada saiu, entrou, foi escondida ou isolada: composições pedidas
    /// antes disso não valem mais.
    pub(super) fn camadas_mudaram(&mut self, cx: &mut Context<Self>) {
        self.mistura.minimo = self.mistura.pedido + 1;
        self.publicar(cx);
    }

    /// Guarda a imagem para ser solta do atlas quando sair de uso.
    fn usar(&mut self, imagem: Arc<RenderImage>) {
        if !self.imagens.iter().any(|i| i.id == imagem.id) {
            self.imagens.push(imagem.clone());
        }
        self.numero += 1;
        self.quadro = Quadro {
            imagem: Some(imagem),
            numero: self.numero,
            opacidade: 0.,
            composicao: true,
        };
    }

    /// Ajusta o quadro da saída ao estado das camadas. Com duas ou mais, pede
    /// uma composição nova.
    fn ajustar_quadro(&mut self) {
        match self.aparecendo()[..] {
            [] => {
                self.mistura.sujo = false;
                self.mistura.base = 0.;
                if self.no_ar.iter().all(Option::is_none) {
                    self.quadro = Quadro::default();
                }
            }
            [camada] => {
                self.mistura.sujo = false;
                let Some(quadro) = self.no_ar[camada].as_ref().and_then(|a| a.quadro.clone())
                else {
                    return;
                };
                // Multiplicar o preto do fundo dá preto.
                self.mistura.base = match self.mesclas[camada] {
                    Mescla::Multiply => 0.,
                    _ => self.opacidades[camada],
                };
                if self.quadro.imagem.as_ref().map(|i| i.id) != Some(quadro.id) {
                    self.usar(quadro);
                }
            }
            _ => self.pedir_mistura(),
        }
        self.quadro.opacidade = self.opacidade_final();
    }

    /// Manda o estado atual para a saída e para o monitor.
    pub(super) fn publicar(&mut self, cx: &mut Context<Self>) {
        self.ajustar_quadro();
        self.distribuir(cx);
        self.atualizar_monitor(cx);
        self.soltar_imagens_antigas(cx);
    }

    fn atualizar_monitor(&mut self, cx: &mut Context<Self>) {
        self.monitor = self.quadro.clone();
        self.monitor_em = Instant::now();
        cx.notify();
    }

    /// `mostrar` pula quadros no monitor contando que venham outros. Quando não
    /// vêm, o último pulado entra por aqui.
    pub(super) fn alcancar_monitor(&mut self, cx: &mut Context<Self>) {
        if monitor_atrasado(&self.monitor, &self.quadro, self.monitor_em.elapsed()) {
            self.atualizar_monitor(cx);
            self.soltar_imagens_antigas(cx);
        }
    }

    /// Sem isto o atlas do GPUI guardaria um quadro novo a cada atualização.
    pub(super) fn soltar_imagens_antigas(&mut self, cx: &mut Context<Self>) {
        let no_monitor = self.monitor.imagem.clone();
        let atual = self.quadro.imagem.clone();
        let mapa = &self.mapa;
        let mut antigas = Vec::new();
        self.imagens.retain(|imagem| {
            let em_uso = [&no_monitor, &atual]
                .into_iter()
                .flatten()
                .chain(mapa.imagens_em_uso())
                .any(|a| a.id == imagem.id);
            if !em_uso {
                antigas.push(imagem.clone());
            }
            em_uso
        });
        for imagem in antigas {
            cx.drop_image(imagem, None);
        }
    }

    /// Entrega um quadro novo que veio do relógio.
    fn mostrar(&mut self, fps: f64, cx: &mut Context<Self>) {
        // Com a saída aberta, o monitor cai para cerca de 10 fps e deixa o
        // desenho para quem o público vê.
        let passo = ((fps / 10.0).round() as u64).max(1);
        self.quadro.opacidade = self.opacidade_final();
        let com_saida = self.distribuir(cx);
        if !com_saida || self.numero >= self.monitor.numero + passo {
            self.atualizar_monitor(cx);
        }
        self.soltar_imagens_antigas(cx);
    }

    fn pedir_mistura(&mut self) {
        let parcelas: Vec<Parcela> = self
            .aparecendo()
            .into_iter()
            .filter_map(|c| {
                Some(Parcela {
                    imagem: self.no_ar[c].as_ref()?.quadro.clone()?,
                    opacidade: self.opacidades[c],
                    mescla: self.mesclas[c],
                })
            })
            .collect();
        let tela = mistura::tela_de(parcelas.iter().map(|p| {
            let t = p.imagem.size(0);
            (t.width.0 as u32, t.height.0 as u32)
        }));
        self.mistura.pedido += 1;
        self.mistura.sujo = false;
        self.mistura.ultimo = Some(Instant::now());
        self.mistura
            .compositor
            .get_or_insert_with(Compositor::novo)
            .pedir(Pedido {
                numero: self.mistura.pedido,
                tela,
                parcelas,
            });
    }

    /// Há uma composição sendo montada.
    pub(super) fn mistura_pendente(&self) -> bool {
        self.mistura.recebido < self.mistura.pedido && self.mistura.pedido >= self.mistura.minimo
    }

    pub(super) fn receber_mistura(&mut self, cx: &mut Context<Self>) {
        let Some(compositor) = &self.mistura.compositor else {
            return;
        };
        let mut ultimo = None;
        for resultado in compositor.resultados.try_iter() {
            anotar_tempo(&mut self.mistura.tempos, resultado.ms, registrar());
            ultimo = Some(resultado);
        }
        let Some(resultado) = ultimo else {
            return;
        };
        self.mistura.recebido = resultado.numero;
        if resultado.numero < self.mistura.minimo || self.aparecendo().len() < 2 {
            return;
        }
        let Some(quadro) = imagem(resultado.tela, resultado.dados) else {
            return;
        };
        self.mistura.base = 1.;
        self.usar(quadro);
        let fps = self.principal().map_or(30., |a| a.reproducao.info.fps);
        self.mostrar(fps, cx);
        self.mistura.disparos.retain(|&(numero, pedido)| {
            let entrou = resultado.numero >= numero;
            if entrou {
                registrar_disparo(pedido.elapsed());
            }
            !entrou
        });
    }

    /// Com `OPENLUME_LOG`, uma linha por segundo com o ritmo da saída.
    fn relatar(&mut self, agora: Instant) {
        let desde = *self.mistura.relatorio.get_or_insert(agora);
        if agora - desde < Duration::from_secs(1) || !registrar() {
            return;
        }
        self.mistura.relatorio = Some(agora);
        let mut tempos = std::mem::take(&mut self.mistura.tempos);
        tempos.sort_by(f64::total_cmp);
        let Some(principal) = self.principal() else {
            return;
        };
        let mapa = self
            .mapa
            .media_ms()
            .map_or_else(String::new, |ms| format!(" mapa_ms={ms:.1}"));
        eprintln!(
            "ritmo camadas={} fps={:.1} compostos={} compor_ms={:.1} compor_p95={:.1}{mapa}",
            self.aparecendo().len(),
            principal.reproducao.fps_exibido,
            tempos.len(),
            tempos.get(tempos.len() / 2).copied().unwrap_or(0.),
            tempos.get(tempos.len() * 95 / 100).copied().unwrap_or(0.),
        );
    }

    /// Avança os vídeos. Devolve quanto esperar até a próxima chamada.
    pub(super) fn tocar_relogio(&mut self, cx: &mut Context<Self>) -> Duration {
        let agora = Instant::now();
        if self.mapa.abrindo() {
            return POUCO;
        }
        self.conferir_medicao(agora, cx);
        self.relatar(agora);

        // Clipes disparados: cada um entra quando o primeiro quadro chega.
        let mut entraram = Vec::new();
        let mut saem = Vec::new();
        for camada in 0..CAMADAS {
            let Some((ativo, pedido)) = &mut self.proximo[camada] else {
                continue;
            };
            let pedido = *pedido;
            match ativo.reproducao.avancar(agora) {
                Passo::Quadro(dados) => {
                    // Medido aqui, como na 0.5.0: antes de encerrar o ffmpeg do
                    // clipe que sai.
                    let espera = pedido.elapsed();
                    let quadro = imagem(ativo.reproducao.tamanho, dados);
                    self.no_ar[camada] = self.proximo[camada].take().map(|(mut a, _)| {
                        a.quadro = quadro;
                        a
                    });
                    entraram.push((camada, pedido, espera));
                    saem.extend(self.troca.entrou(camada));
                }
                Passo::Falhou(erro) => {
                    self.proximo[camada] = None;
                    self.troca.largar(camada);
                    self.parou(erro, cx);
                }
                Passo::Nada => {}
            }
        }

        // Saem na mesma publicação em que o clipe novo da coluna aparece.
        for camada in saem {
            if !self.ignora_coluna[camada] {
                self.no_ar[camada] = None;
            }
        }

        // Quadros novos das camadas que já estavam no ar.
        let mut novas = [false; CAMADAS];
        let mut terminou = false;
        let mut vence: Option<Instant> = None;
        let mut falhas = Vec::new();
        for (camada, ativo) in self.no_ar.iter_mut().enumerate() {
            let Some(ativo) = ativo else {
                continue;
            };
            if entraram.iter().any(|e| e.0 == camada) {
                continue;
            }
            match ativo.reproducao.avancar(agora) {
                Passo::Quadro(dados) => {
                    ativo.quadro = imagem(ativo.reproducao.tamanho, dados);
                    novas[camada] = true;
                    terminou |= ativo.reproducao.terminou();
                }
                Passo::Falhou(erro) => falhas.push((camada, erro)),
                Passo::Nada => {}
            }
            let r = &ativo.reproducao;
            if !r.pausado()
                && !r.terminou()
                && let Some(proximo) = r.proximo()
            {
                vence = Some(vence.map_or(proximo, |v| v.min(proximo)));
            }
        }
        // Só o que falhou sai do ar; os outros continuam.
        for (camada, erro) in falhas {
            self.no_ar[camada] = None;
            self.camadas_mudaram(cx);
            self.parou(erro, cx);
        }

        let aparecendo = self.aparecendo();
        if !entraram.is_empty() {
            self.camadas_mudaram(cx);
            for (camada, pedido, espera) in entraram {
                // Escondida ou com uma camada só, não há composição a esperar.
                if aparecendo.len() > 1 && aparecendo.contains(&camada) {
                    self.mistura.disparos.push((self.mistura.pedido, pedido));
                } else {
                    registrar_disparo(espera);
                }
            }
            // Na medição, a saída abre com o vídeo já pronto.
            if std::mem::take(&mut self.abrir_saida_ao_tocar) {
                self.abrir_saida(None, cx);
            }
        } else if aparecendo.len() == 1 && novas[aparecendo[0]] {
            let fps = self.principal().map_or(30., |a| a.reproducao.info.fps);
            self.ajustar_quadro();
            self.mostrar(fps, cx);
        } else if aparecendo.len() > 1 {
            self.mistura.sujo |= aparecendo.iter().any(|&c| novas[c]);
            // A camada principal dá o ritmo: as outras entram junto com ela. Se
            // ela atrasar, um quadro e meio depois compõe assim mesmo.
            if self.mistura.sujo
                && let Some(principal) = self.camada_principal()
                && let Some(ativo) = &self.no_ar[principal]
            {
                let limite = Duration::from_secs_f64(1.5 / ativo.reproducao.info.fps);
                if novas[principal] || self.mistura.ultimo.is_none_or(|u| agora - u >= limite) {
                    self.pedir_mistura();
                }
            }
        }
        if terminou {
            cx.notify();
        }

        if self.proximo.iter().any(Option::is_some) || self.mistura.sujo {
            return POUCO;
        }
        if let Some(vence) = vence {
            return vence
                .saturating_duration_since(Instant::now())
                .max(POUCO / 2);
        }
        if self.no_ar.iter().all(Option::is_none) {
            Duration::from_millis(30)
        } else if self.tocando() {
            POUCO
        } else {
            Duration::from_millis(15)
        }
    }
}

#[cfg(test)]
mod testes {
    use std::time::Duration;

    use super::{ESPERA_MONITOR, anotar_tempo, monitor_atrasado};
    use crate::tela::saida::Quadro;

    #[test]
    fn monitor_sempre_alcanca_o_ultimo_quadro() {
        let quadro = |numero, opacidade| Quadro {
            numero,
            opacidade,
            ..Quadro::default()
        };
        let saida = quadro(8, 1.);
        // Um quadro atrás (tudo pausado): entra depois da espera, não antes.
        assert!(!monitor_atrasado(&quadro(7, 1.), &saida, Duration::ZERO));
        assert!(monitor_atrasado(&quadro(7, 1.), &saida, ESPERA_MONITOR));
        // Só a opacidade mudou.
        assert!(monitor_atrasado(&quadro(8, 0.5), &saida, ESPERA_MONITOR));
        // Em dia: nada a redesenhar.
        assert!(!monitor_atrasado(&saida, &saida, ESPERA_MONITOR * 10));
    }

    #[test]
    fn tempos_so_sao_guardados_com_relatorio() {
        let mut tempos = Vec::new();
        for _ in 0..1000 {
            anotar_tempo(&mut tempos, 1., false);
        }
        assert!(tempos.is_empty());
        anotar_tempo(&mut tempos, 1., true);
        assert_eq!(tempos, [1.]);
    }
}
