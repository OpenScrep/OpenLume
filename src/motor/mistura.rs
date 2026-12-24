//! Soma das camadas no processador: os quadros BGRA de cada uma são compostos
//! de baixo para cima, sobre preto, num quadro do formato da composição. Roda
//! fora da thread da interface, em faixas paralelas.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Instant;

use gpui_kit::RenderImage;

use super::avancada::COMPOSICAO;

/// Como a camada se junta com o que está embaixo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mescla {
    /// Soma os pixels: o preto fica transparente. Padrão, como no Resolume.
    #[default]
    Add,
    /// Cobre o que está embaixo conforme a transparência.
    Alpha,
    /// Clareia: o inverso de multiplicar os inversos.
    Screen,
    /// Escurece: multiplica as cores.
    Multiply,
}

impl Mescla {
    pub const TODAS: [Mescla; 4] = [Self::Add, Self::Alpha, Self::Screen, Self::Multiply];

    pub fn nome(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Alpha => "Alpha",
            Self::Screen => "Screen",
            Self::Multiply => "Multiply",
        }
    }

    pub fn de_nome(nome: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|m| m.nome() == nome)
    }
}

/// O quadro de uma camada.
pub struct Fonte<'a> {
    /// BGRA, sem preenchimento entre as linhas.
    pub dados: &'a [u8],
    pub tamanho: (u32, u32),
    /// De 0 a 1.
    pub opacidade: f32,
    pub mescla: Mescla,
}

/// Menor quadro no formato da composição em que todos os tamanhos cabem, sem
/// passar do tamanho dela.
pub fn tela_de(tamanhos: impl IntoIterator<Item = (u32, u32)>) -> (u32, u32) {
    let (cl, ca) = COMPOSICAO;
    let largura = tamanhos
        .into_iter()
        .map(|(l, a)| l.max((a * cl).div_ceil(ca)))
        .max()
        .unwrap_or(cl)
        .clamp(1, cl);
    (largura, (largura * ca / cl).max(1))
}

/// Onde a fonte fica no quadro composto: inteira, centralizada, sem deformar.
/// Quem é menor é ampliado, como a janela de saída faria com o clipe sozinho.
fn caixa((l, a): (u32, u32), tela: (u32, u32)) -> (usize, usize, usize, usize) {
    let (tl, ta) = (u64::from(tela.0), u64::from(tela.1));
    let (l, a) = (u64::from(l.max(1)), u64::from(a.max(1)));
    let (dl, da) = if l * ta >= a * tl {
        (tl, (a * tl + l / 2) / l)
    } else {
        ((l * ta + a / 2) / a, ta)
    };
    let (dl, da) = (dl.clamp(1, tl), da.clamp(1, ta));
    (
        ((tl - dl) / 2) as usize,
        ((ta - da) / 2) as usize,
        dl as usize,
        da as usize,
    )
}

/// `x / 255` arredondado, para `x` até 255 * 255.
#[inline]
fn por_255(x: u16) -> u8 {
    let x = x + 128;
    ((x + (x >> 8)) >> 8) as u8
}

#[inline]
fn vezes(a: u8, b: u8) -> u8 {
    por_255(u16::from(a) * u16::from(b))
}

/// Um canal: `a` é quanto da fonte entra (transparência vezes opacidade).
#[inline]
fn canal(d: u8, s: u8, a: u8, mescla: Mescla) -> u8 {
    match mescla {
        Mescla::Add => d.saturating_add(vezes(s, a)),
        Mescla::Alpha => por_255(u16::from(s) * u16::from(a) + u16::from(d) * u16::from(255 - a)),
        Mescla::Screen => {
            let s = vezes(s, a);
            d.saturating_add(s - vezes(d, s))
        }
        Mescla::Multiply => vezes(d, (255 - a).saturating_add(vezes(s, a))),
    }
}

/// Junta uma linha da fonte na linha de baixo. O quarto byte do destino é
/// sempre 255.
fn juntar(destino: &mut [u8], fonte: &[u8], opacidade: u8, mescla: Mescla) {
    let opaca = fonte.as_chunks::<4>().0.iter().fold(255, |a, p| a & p[3]) == 255;
    if opaca {
        // Todos os bytes iguais (o quarto continua 255): o compilador vetoriza.
        // Cada modo num laço, para a escolha não ficar dentro dele.
        macro_rules! laco {
            ($modo:expr) => {
                for (d, &s) in destino.iter_mut().zip(fonte) {
                    *d = canal(*d, s, opacidade, $modo);
                }
            };
        }
        match (mescla, opacidade) {
            (Mescla::Alpha, 255) => destino.copy_from_slice(fonte),
            (Mescla::Add, 255) => {
                for (d, &s) in destino.iter_mut().zip(fonte) {
                    *d = d.saturating_add(s);
                }
            }
            (Mescla::Add, _) => laco!(Mescla::Add),
            (Mescla::Alpha, _) => laco!(Mescla::Alpha),
            (Mescla::Screen, _) => laco!(Mescla::Screen),
            (Mescla::Multiply, _) => laco!(Mescla::Multiply),
        }
    } else {
        for (d, s) in destino
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(fonte.as_chunks::<4>().0)
        {
            let a = vezes(s[3], opacidade);
            for c in 0..3 {
                d[c] = canal(d[c], s[c], a, mescla);
            }
        }
    }
}

/// Coluna da fonte à esquerda e à direita de cada coluna do destino, com o peso
/// da direita (0 a 256).
fn amostras(origem: usize, destino: usize) -> Vec<(u32, u32, u16)> {
    (0..destino).map(|i| amostra(i, origem, destino)).collect()
}

fn amostra(i: usize, origem: usize, destino: usize) -> (u32, u32, u16) {
    let posicao = (((i as f64 + 0.5) * origem as f64 / destino as f64) - 0.5).max(0.);
    let antes = (posicao as usize).min(origem - 1);
    let depois = (antes + 1).min(origem - 1);
    (
        antes as u32,
        depois as u32,
        ((posicao - antes as f64) * 256.) as u16,
    )
}

/// Uma linha ampliada ou reduzida (bilinear).
fn redimensionar(
    linha: &mut [u8],
    acima: &[u8],
    abaixo: &[u8],
    peso_y: u16,
    x: &[(u32, u32, u16)],
) {
    let mistura = |a: u8, b: u8, p: u16| ((u16::from(a) * (256 - p) + u16::from(b) * p) >> 8) as u8;
    for (d, &(e, f, p)) in linha.as_chunks_mut::<4>().0.iter_mut().zip(x) {
        let (e, f) = (e as usize * 4, f as usize * 4);
        for c in 0..4 {
            let cima = mistura(acima[e + c], acima[f + c], p);
            let baixo = mistura(abaixo[e + c], abaixo[f + c], p);
            d[c] = mistura(cima, baixo, peso_y);
        }
    }
}

struct Preparada<'a> {
    fonte: &'a Fonte<'a>,
    x: usize,
    y: usize,
    largura: usize,
    altura: usize,
    opacidade: u8,
    /// Vazia quando a fonte entra no tamanho original.
    amostras: Vec<(u32, u32, u16)>,
}

fn compor_faixa(destino: &mut [u8], primeira: usize, passo: usize, fontes: &[Preparada]) {
    let mut ampliada = vec![0; passo];
    for (i, linha) in destino.chunks_exact_mut(passo).enumerate() {
        let y = primeira + i;
        for p in linha.as_chunks_mut::<4>().0 {
            *p = [0, 0, 0, 255];
        }
        for f in fontes {
            if y < f.y || y >= f.y + f.altura || f.opacidade == 0 {
                continue;
            }
            let (origem_l, origem_a) = (f.fonte.tamanho.0 as usize, f.fonte.tamanho.1 as usize);
            let da_fonte = |y: usize| &f.fonte.dados[y * origem_l * 4..(y + 1) * origem_l * 4];
            let bytes = f.largura * 4;
            let pronta = if f.amostras.is_empty() {
                da_fonte(y - f.y)
            } else {
                let (antes, depois, peso) = amostra(y - f.y, origem_a, f.altura);
                let ampliada = &mut ampliada[..bytes];
                redimensionar(
                    ampliada,
                    da_fonte(antes as usize),
                    da_fonte(depois as usize),
                    peso,
                    &f.amostras,
                );
                &*ampliada
            };
            juntar(
                &mut linha[f.x * 4..f.x * 4 + bytes],
                pronta,
                f.opacidade,
                f.fonte.mescla,
            );
        }
    }
}

/// Compõe as fontes, da primeira (embaixo) para a última, sobre preto. Fonte
/// com dados de tamanho errado é ignorada.
pub fn compor(tela: (u32, u32), fontes: &[Fonte]) -> Vec<u8> {
    let (largura, altura) = (tela.0 as usize, tela.1 as usize);
    let passo = largura * 4;
    let mut saida = vec![0; passo * altura];
    if saida.is_empty() {
        return saida;
    }
    let preparadas: Vec<Preparada> = fontes
        .iter()
        .filter(|f| {
            f.tamanho.0 > 0
                && f.tamanho.1 > 0
                && f.dados.len() == f.tamanho.0 as usize * f.tamanho.1 as usize * 4
        })
        .map(|fonte| {
            let (x, y, l, a) = caixa(fonte.tamanho, tela);
            let original = (l, a) == (fonte.tamanho.0 as usize, fonte.tamanho.1 as usize);
            Preparada {
                fonte,
                x,
                y,
                largura: l,
                altura: a,
                opacidade: (fonte.opacidade.clamp(0., 1.) * 255.).round() as u8,
                amostras: if original {
                    Vec::new()
                } else {
                    amostras(fonte.tamanho.0 as usize, l)
                },
            }
        })
        .collect();
    let partes = thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let linhas = altura.div_ceil(partes).max(1);
    thread::scope(|escopo| {
        for (i, destino) in saida.chunks_mut(linhas * passo).enumerate() {
            let preparadas = &preparadas;
            escopo.spawn(move || compor_faixa(destino, i * linhas, passo, preparadas));
        }
    });
    saida
}

/// Cópia reduzida (vizinho mais próximo) para a prévia.
pub fn reduzir(dados: &[u8], de: (u32, u32), para: (u32, u32)) -> Vec<u8> {
    let (dl, da) = (de.0 as usize, de.1 as usize);
    let (pl, pa) = (para.0 as usize, para.1 as usize);
    let mut saida = vec![0; pl * pa * 4];
    if dados.len() != dl * da * 4 || saida.is_empty() {
        return saida;
    }
    for (y, linha) in saida.chunks_exact_mut(pl * 4).enumerate() {
        let origem = y * da / pa * dl;
        for (x, p) in linha.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let i = (origem + x * dl / pl) * 4;
            p.copy_from_slice(&dados[i..i + 4]);
        }
    }
    saida
}

/// Uma camada do pedido; a imagem é o quadro que ela decodificou.
pub struct Parcela {
    pub imagem: Arc<RenderImage>,
    pub opacidade: f32,
    pub mescla: Mescla,
}

pub struct Pedido {
    pub numero: u64,
    pub tela: (u32, u32),
    /// De baixo para cima.
    pub parcelas: Vec<Parcela>,
}

pub struct Resultado {
    pub numero: u64,
    pub tela: (u32, u32),
    pub dados: Vec<u8>,
    /// Tempo gasto compondo, em milissegundos.
    pub ms: f64,
}

fn atender(pedido: Pedido) -> Resultado {
    let inicio = Instant::now();
    let fontes: Vec<Fonte> = pedido
        .parcelas
        .iter()
        .filter_map(|p| {
            let tamanho = p.imagem.size(0);
            Some(Fonte {
                dados: p.imagem.as_bytes(0)?,
                tamanho: (tamanho.width.0 as u32, tamanho.height.0 as u32),
                opacidade: p.opacidade,
                mescla: p.mescla,
            })
        })
        .collect();
    let dados = compor(pedido.tela, &fontes);
    Resultado {
        numero: pedido.numero,
        tela: pedido.tela,
        dados,
        ms: inicio.elapsed().as_secs_f64() * 1000.,
    }
}

type Caixote = Arc<(Mutex<(Option<Pedido>, bool)>, Condvar)>;

/// Thread que compõe o pedido mais recente; os que ficaram para trás são
/// descartados.
pub struct Compositor {
    caixote: Caixote,
    pub resultados: Receiver<Resultado>,
}

impl Compositor {
    pub fn novo() -> Compositor {
        let caixote: Caixote = Arc::default();
        let (envio, resultados) = channel();
        let meu = caixote.clone();
        thread::spawn(move || {
            loop {
                let pedido = {
                    let (trava, aviso) = &*meu;
                    let Ok(mut guarda) = trava.lock() else {
                        return;
                    };
                    loop {
                        if guarda.1 {
                            return;
                        }
                        if let Some(pedido) = guarda.0.take() {
                            break pedido;
                        }
                        let Ok(nova) = aviso.wait(guarda) else {
                            return;
                        };
                        guarda = nova;
                    }
                };
                if envio.send(atender(pedido)).is_err() {
                    return;
                }
            }
        });
        Compositor {
            caixote,
            resultados,
        }
    }

    pub fn pedir(&self, pedido: Pedido) {
        if let Ok(mut guarda) = self.caixote.0.lock() {
            guarda.0 = Some(pedido);
            self.caixote.1.notify_one();
        }
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        if let Ok(mut guarda) = self.caixote.0.lock() {
            guarda.1 = true;
            self.caixote.1.notify_one();
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn lisa(cor: [u8; 4], (l, a): (u32, u32)) -> Vec<u8> {
        cor.repeat((l * a) as usize)
    }

    fn fonte(dados: &[u8], tamanho: (u32, u32), opacidade: f32, mescla: Mescla) -> Fonte<'_> {
        Fonte {
            dados,
            tamanho,
            opacidade,
            mescla,
        }
    }

    const T: (u32, u32) = (16, 9);

    fn duas(baixo: [u8; 4], cima: [u8; 4], opacidade: f32, mescla: Mescla) -> [u8; 4] {
        let (b, c) = (lisa(baixo, T), lisa(cima, T));
        let q = compor(
            T,
            &[
                fonte(&b, T, 1., Mescla::Add),
                fonte(&c, T, opacidade, mescla),
            ],
        );
        q[..4].try_into().unwrap()
    }

    #[test]
    fn cada_modo_faz_a_conta_certa() {
        let (b, c) = ([100, 200, 0, 255], [100, 100, 255, 255]);
        assert_eq!(duas(b, c, 1., Mescla::Add), [200, 255, 255, 255]);
        assert_eq!(duas(b, c, 1., Mescla::Alpha), c);
        assert_eq!(duas(b, c, 1., Mescla::Screen), [161, 222, 255, 255]);
        assert_eq!(duas(b, c, 1., Mescla::Multiply), [39, 78, 0, 255]);
        // Opacidade zero não muda nada; a meia, fica no meio do caminho.
        for modo in Mescla::TODAS {
            assert_eq!(duas(b, c, 0., modo), b, "{modo:?}");
        }
        assert_eq!(duas(b, c, 0.5, Mescla::Alpha), [100, 150, 128, 255]);
        assert_eq!(duas(b, c, 0.5, Mescla::Add), [150, 250, 128, 255]);
    }

    #[test]
    fn transparencia_do_quadro_e_respeitada() {
        let b = [10, 20, 30, 255];
        for modo in Mescla::TODAS {
            assert_eq!(duas(b, [200, 200, 200, 0], 1., modo), b, "{modo:?}");
        }
        assert_eq!(
            duas(b, [210, 220, 230, 128], 1., Mescla::Alpha),
            [110, 120, 130, 255]
        );
    }

    #[test]
    fn preto_e_transparente_no_add_e_tapa_no_alpha() {
        let b = [10, 20, 30, 255];
        assert_eq!(duas(b, [0, 0, 0, 255], 1., Mescla::Add), b);
        assert_eq!(duas(b, [0, 0, 0, 255], 1., Mescla::Alpha), [0, 0, 0, 255]);
    }

    #[test]
    fn outro_formato_fica_centralizado_com_faixas() {
        // 4:3 num quadro 16:9: faixas pretas dos lados.
        let c = lisa([9, 9, 9, 255], (12, 9));
        let q = compor(T, &[fonte(&c, (12, 9), 1., Mescla::Add)]);
        let pixel = |x: usize| q[x * 4];
        assert_eq!([pixel(1), pixel(2), pixel(13), pixel(14)], [0, 9, 9, 0]);
    }

    #[test]
    fn menor_e_ampliado_ate_encher() {
        let c = lisa([9, 8, 7, 255], (8, 4));
        let q = compor((32, 18), &[fonte(&c, (8, 4), 1., Mescla::Add)]);
        let meio = (9 * 32 + 16) * 4;
        assert_eq!(q[meio..meio + 4], [9, 8, 7, 255]);
        assert_eq!(q[..4], [0, 0, 0, 255]);
    }

    #[test]
    fn tela_cobre_o_maior_sem_passar_da_composicao() {
        assert_eq!(tela_de([(1280, 720), (640, 360)]), (1280, 720));
        assert_eq!(tela_de([(1280, 720), (1920, 1080)]), (1920, 1080));
        assert_eq!(tela_de([(608, 1080)]), (1920, 1080));
        assert_eq!(tela_de([(3840, 2160)]), (1920, 1080));
    }

    #[test]
    fn dados_do_tamanho_errado_sao_ignorados() {
        let q = compor(T, &[fonte(&[1, 2, 3], T, 1., Mescla::Add)]);
        assert_eq!(q[..4], [0, 0, 0, 255]);
    }

    /// `cargo test --release tempo_da_mistura -- --ignored --nocapture`
    #[test]
    #[ignore = "medição: depende da máquina"]
    fn tempo_da_mistura() {
        for tamanho in [(1280u32, 720u32), (1920, 1080)] {
            let quadros: Vec<Vec<u8>> = (0..3u32)
                .map(|n| {
                    (0..tamanho.0 * tamanho.1)
                        .flat_map(|i| [(i + n * 80) as u8, (i >> 3) as u8, (i >> 9) as u8, 255])
                        .collect()
                })
                .collect();
            for camadas in [2, 3] {
                for (nome, opacidade, mescla) in [
                    ("Add", 1., Mescla::Add),
                    ("Add 70%", 0.7, Mescla::Add),
                    ("Alpha 70%", 0.7, Mescla::Alpha),
                    ("Screen", 1., Mescla::Screen),
                    ("Multiply", 1., Mescla::Multiply),
                ] {
                    let fontes: Vec<Fonte> = quadros[..camadas]
                        .iter()
                        .map(|q| fonte(q, tamanho, opacidade, mescla))
                        .collect();
                    let mut tempos: Vec<f64> = (0..60)
                        .map(|_| {
                            let inicio = Instant::now();
                            std::hint::black_box(compor(tamanho, &fontes));
                            inicio.elapsed().as_secs_f64() * 1000.
                        })
                        .collect();
                    tempos.sort_by(f64::total_cmp);
                    println!(
                        "{}x{} {camadas} camadas {nome}: mediana {:.1} ms, p95 {:.1} ms",
                        tamanho.0, tamanho.1, tempos[30], tempos[57]
                    );
                }
            }
            // Pior caso: duas camadas menores, ampliadas.
            let pequeno = (tamanho.0 / 2, tamanho.1 / 2);
            let q = &quadros[0][..(pequeno.0 * pequeno.1 * 4) as usize];
            let fontes = [
                fonte(&quadros[1], tamanho, 1., Mescla::Add),
                fonte(q, pequeno, 1., Mescla::Add),
            ];
            let inicio = Instant::now();
            for _ in 0..30 {
                std::hint::black_box(compor(tamanho, &fontes));
            }
            println!(
                "{}x{} com 1 camada ampliada: média {:.1} ms",
                tamanho.0,
                tamanho.1,
                inicio.elapsed().as_secs_f64() * 1000. / 30.
            );
        }
    }
}
