//! Mapeamento na CPU: para cada pixel da screen, uma tabela diz qual pixel do
//! vídeo mostrar. A tabela só é refeita quando a configuração ou o tamanho do
//! vídeo mudam, e tudo roda fora da thread da interface.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Instant;

use gpui_kit::RenderImage;

use super::avancada::{Avancada, COMPOSICAO, Cor, Mascara, Screen, Slice};
use super::geometria::{Caixa, Projecao, ponto};
use super::warp::Warp;

/// Índice de um pixel que fica preto.
const PRETO: u32 = u32::MAX;

type Curva = [[u8; 256]; 3];

pub struct Tabela {
    pub largura: u32,
    pub altura: u32,
    indices: Vec<u32>,
    /// Qual curva de cor vale em cada pixel.
    camadas: Vec<u8>,
    /// Canais na ordem B, G, R.
    curvas: Vec<Curva>,
    identidade: bool,
}

fn ajustar(v: f64, cor: &Cor, canal: f64) -> f64 {
    let v = (v - 127.5) * (1. + cor.contraste / 100.) + 127.5 + cor.brilho * 2.55;
    (v * (1. + canal / 100.)).clamp(0., 255.)
}

fn curva(screen: &Screen, slice: &Slice) -> Curva {
    let canais = [
        (slice.cor.azul, screen.cor.azul),
        (slice.cor.verde, screen.cor.verde),
        (slice.cor.vermelho, screen.cor.vermelho),
    ];
    canais.map(|(da_slice, da_screen)| {
        std::array::from_fn(|v| {
            // Is Key: onde há imagem sai branco.
            let v = if slice.chave { 255. } else { v as f64 };
            let v = ajustar(ajustar(v, &slice.cor, da_slice), &screen.cor, da_screen);
            (v * screen.opacidade / 100.).round() as u8
        })
    })
}

/// Linhas e colunas inteiras cujo centro pode cair na caixa.
fn faixas(caixa: Caixa, l: u32, a: u32) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
    let faixa = |de: f64, ate: f64, max: u32| {
        let de = (de - 0.5).ceil().clamp(0., f64::from(max)) as u32;
        let ate = ((ate - 0.5).floor() + 1.).clamp(0., f64::from(max)) as u32;
        de..ate.max(de)
    };
    (
        faixa(caixa.x, caixa.x + caixa.l, l),
        faixa(caixa.y, caixa.y + caixa.a, a),
    )
}

impl Tabela {
    pub fn nova(screen: &Screen, video: (u32, u32)) -> Tabela {
        let (l, a) = (screen.largura, screen.altura);
        let pixels = l as usize * a as usize;
        let mut tabela = Tabela {
            largura: l,
            altura: a,
            indices: vec![PRETO; pixels],
            camadas: vec![0; pixels],
            curvas: Vec::new(),
            identidade: false,
        };
        if !screen.ligada {
            tabela.curvas.push([[0; 256]; 3]);
            return tabela;
        }
        // O vídeo entra na composição inteiro, sem deformar.
        let (cl, ca) = (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1));
        let (vl, va) = (f64::from(video.0), f64::from(video.1));
        let escala = (cl / vl).min(ca / va);
        let sobra = ponto((cl - vl * escala) / 2., (ca - va * escala) / 2.);

        for (camada, slice) in screen.slices.iter().enumerate() {
            tabela.curvas.push(curva(screen, slice));
            let ida = Projecao::do_quadrado(&slice.saida.cantos);
            let Some(volta) = ida.inversa() else {
                continue;
            };
            let [e0, e1, _, e3] = slice.entrada.cantos;
            let (eu, ev) = (e1.menos(e0), e3.menos(e0));
            // Pixel `i` mostra o ponto `(u, v)` do recorte de entrada.
            let mut amostrar = |i: usize, mut u: f64, mut v: f64| {
                if slice.flip_h {
                    u = 1. - u;
                }
                if slice.flip_v {
                    v = 1. - v;
                }
                let cx = e0.x + eu.x * u + ev.x * v;
                let cy = e0.y + eu.y * u + ev.y * v;
                let vx = (cx - sobra.x) / escala;
                let vy = (cy - sobra.y) / escala;
                if vx >= 0. && vy >= 0. && vx < vl && vy < va {
                    tabela.indices[i] = vy as u32 * video.0 + vx as u32;
                    tabela.camadas[i] = camada as u8;
                } else if slice.fundo_preto {
                    tabela.indices[i] = PRETO;
                }
            };
            // O sinal de w separa o lado visível do horizonte.
            let m = volta.0;
            let centro = slice.saida.limites().centro();
            let w_do_centro = m[6] * centro.x + m[7] * centro.y + m[8];
            if !slice.warp.neutro() {
                let w = [m[6], m[7], m[8], w_do_centro];
                deformar(&slice.warp, &ida, &volta, w, (l, a), &mut amostrar);
                continue;
            }
            let (colunas, linhas) = faixas(slice.saida.limites(), l, a);
            for y in linhas {
                let py = f64::from(y) + 0.5;
                for x in colunas.clone() {
                    let px = f64::from(x) + 0.5;
                    let w = m[6] * px + m[7] * py + m[8];
                    if w * w_do_centro <= 0. {
                        continue;
                    }
                    let u = (m[0] * px + m[1] * py + m[2]) / w;
                    let v = (m[3] * px + m[4] * py + m[5]) / w;
                    if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) {
                        continue;
                    }
                    amostrar(y as usize * l as usize + x as usize, u, v);
                }
            }
        }
        tabela.mascarar(&screen.mascaras);
        tabela.identidade = tabela.curvas.iter().all(|c| {
            c.iter()
                .all(|c| c.iter().enumerate().all(|(i, v)| i == *v as usize))
        });
        tabela
    }

    /// Fica o que está em alguma máscara comum (se houver) e fora de todas as
    /// invertidas.
    fn mascarar(&mut self, mascaras: &[Mascara]) {
        if mascaras.is_empty() {
            return;
        }
        let recorta = mascaras.iter().any(|m| !m.invertida);
        let mut visivel = vec![!recorta; self.indices.len()];
        for invertida in [false, true] {
            for m in mascaras.iter().filter(|m| m.invertida == invertida) {
                preencher(m, self.largura, self.altura, &mut visivel, !invertida);
            }
        }
        for (indice, visivel) in self.indices.iter_mut().zip(visivel) {
            if !visivel {
                *indice = PRETO;
            }
        }
    }

    /// Monta o quadro da screen a partir do quadro BGRA do vídeo.
    pub fn aplicar(&self, video: &[u8]) -> Vec<u8> {
        let mut saida = vec![0; self.indices.len() * 4];
        if saida.is_empty() {
            return saida;
        }
        let partes = thread::available_parallelism().map_or(1, |n| n.get().min(4));
        let por_parte = self.indices.len().div_ceil(partes).max(1);
        thread::scope(|escopo| {
            for ((destino, indices), camadas) in saida
                .chunks_mut(por_parte * 4)
                .zip(self.indices.chunks(por_parte))
                .zip(self.camadas.chunks(por_parte))
            {
                escopo.spawn(move || self.aplicar_parte(video, destino, indices, camadas));
            }
        });
        saida
    }

    fn aplicar_parte(&self, video: &[u8], destino: &mut [u8], indices: &[u32], camadas: &[u8]) {
        let (destino, _) = destino.as_chunks_mut::<4>();
        let (video, _) = video.as_chunks::<4>();
        for ((d, &i), &camada) in destino.iter_mut().zip(indices).zip(camadas) {
            *d = match video.get(i as usize) {
                None => [0, 0, 0, 255],
                Some(&p) if self.identidade => p,
                Some(&[b, g, r, _]) => {
                    let c = &self.curvas[usize::from(camada)];
                    [
                        c[0][usize::from(b)],
                        c[1][usize::from(g)],
                        c[2][usize::from(r)],
                        255,
                    ]
                }
            };
        }
    }
}

/// Slice com warp: a grade vira triângulos e cada pixel dentro de um deles
/// descobre de que ponto `(s, t)` da slice ele veio. `w` é a terceira linha da
/// volta da perspectiva e o valor dela no centro da slice.
fn deformar(
    warp: &Warp,
    ida: &Projecao,
    volta: &Projecao,
    w: [f64; 4],
    (l, a): (u32, u32),
    amostrar: &mut impl FnMut(usize, f64, f64),
) {
    let (px, py) = warp.passos();
    let (nx, ny) = (px * (warp.colunas - 1), py * (warp.linhas - 1));
    // Cada vértice: origem na slice, destino no quadrado e destino na screen.
    let mut vertices = Vec::with_capacity((nx + 1) * (ny + 1));
    for j in 0..=ny {
        let t = j as f64 / ny as f64;
        for i in 0..=nx {
            let s = i as f64 / nx as f64;
            let q = warp.em(s, t);
            vertices.push((ponto(s, t), q, ida.aplicar(q).unwrap_or_default()));
        }
    }
    for j in 0..ny {
        for i in 0..nx {
            let k = j * (nx + 1) + i;
            for tri in [[k, k + 1, k + nx + 2], [k, k + nx + 2, k + nx + 1]] {
                let [a0, b0, c0] = tri.map(|k| vertices[k]);
                let (eb, ec) = (b0.1.menos(a0.1), c0.1.menos(a0.1));
                let area = eb.x * ec.y - eb.y * ec.x;
                if area.abs() < 1e-14 {
                    continue;
                }
                let caixa = Caixa::de(&[a0.2, b0.2, c0.2]);
                let (colunas, linhas) = faixas(caixa, l, a);
                for y in linhas {
                    let cy = f64::from(y) + 0.5;
                    for x in colunas.clone() {
                        let cx = f64::from(x) + 0.5;
                        if (w[0] * cx + w[1] * cy + w[2]) * w[3] <= 0. {
                            continue;
                        }
                        let Some(q) = volta.aplicar(ponto(cx, cy)) else {
                            continue;
                        };
                        let d = q.menos(a0.1);
                        let beta = (d.x * ec.y - d.y * ec.x) / area;
                        let gama = (eb.x * d.y - eb.y * d.x) / area;
                        // Folga para não abrir frestas entre triângulos vizinhos.
                        if beta < -1e-9 || gama < -1e-9 || beta + gama > 1. + 1e-9 {
                            continue;
                        }
                        let (sb, sc) = (b0.0.menos(a0.0), c0.0.menos(a0.0));
                        let s = a0.0.x + sb.x * beta + sc.x * gama;
                        let t = a0.0.y + sb.y * beta + sc.y * gama;
                        // A borda direita e a de baixo ficam um nada para dentro.
                        let dentro = 1. - 1e-9;
                        let i = y as usize * l as usize + x as usize;
                        amostrar(i, s.clamp(0., dentro), t.clamp(0., dentro));
                    }
                }
            }
        }
    }
}

/// Pinta o polígono linha a linha.
fn preencher(mascara: &Mascara, l: u32, a: u32, destino: &mut [bool], valor: bool) {
    let pontos = &mascara.pontos;
    let (_, linhas) = faixas(Caixa::de(pontos), l, a);
    let mut cortes = Vec::new();
    for y in linhas {
        let py = f64::from(y) + 0.5;
        cortes.clear();
        for i in 0..pontos.len() {
            let (p, q) = (pontos[i], pontos[(i + 1) % pontos.len()]);
            if (p.y > py) != (q.y > py) {
                cortes.push(p.x + (py - p.y) / (q.y - p.y) * (q.x - p.x));
            }
        }
        cortes.sort_by(f64::total_cmp);
        let linha = y as usize * l as usize;
        for par in cortes.as_chunks::<2>().0 {
            let caixa = Caixa {
                x: par[0],
                y: 0.,
                l: par[1] - par[0],
                a: 0.,
            };
            let (colunas, _) = faixas(caixa, l, a);
            destino[linha + colunas.start as usize..linha + colunas.end as usize].fill(valor);
        }
    }
}

/// Letras 5x7 do padrão de teste, uma linha por byte.
fn letra(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' | 'Á' | 'À' | 'Â' | 'Ã' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' | 'Ç' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' | 'É' | 'Ê' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' | 'Í' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' | 'Ó' | 'Ô' | 'Õ' | '0' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' | 'Ú' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        ' ' => [0; 7],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        _ => [31, 17, 17, 17, 17, 17, 31],
    }
}

/// Grade, diagonais, círculo, nome e tamanho da screen (BGRA, do tamanho da
/// composição).
pub fn padrao_de_teste(nome: &str, (largura, altura): (u32, u32)) -> Vec<u8> {
    let (l, a) = (COMPOSICAO.0 as i32, COMPOSICAO.1 as i32);
    let mut q = vec![0u8; (l * a * 4) as usize];
    let mut pintar = |x: i32, y: i32, cor: [u8; 3]| {
        if (0..l).contains(&x) && (0..a).contains(&y) {
            let i = ((y * l + x) * 4) as usize;
            q[i..i + 4].copy_from_slice(&[cor[0], cor[1], cor[2], 255]);
        }
    };
    const LINHA: [u8; 3] = [150, 140, 140];
    const BRANCO: [u8; 3] = [255, 255, 255];
    const AMBAR: [u8; 3] = [46, 176, 255];
    for y in 0..a {
        for x in 0..l {
            let borda = x < 4 || y < 4 || x >= l - 4 || y >= a - 4;
            let grade = x % 120 < 2 || y % 120 < 2;
            let fundo = if (x / 120 + y / 120) % 2 == 0 {
                [34, 30, 30]
            } else {
                [20, 16, 16]
            };
            let cor = if borda {
                AMBAR
            } else if grade {
                LINHA
            } else {
                fundo
            };
            pintar(x, y, cor);
        }
    }
    for x in 0..l {
        let y = x * a / l;
        for d in -1..=1 {
            pintar(x, y + d, BRANCO);
            pintar(x, a - 1 - y + d, BRANCO);
        }
    }
    for passo in 0..4000 {
        let g = f64::from(passo) / 4000. * std::f64::consts::TAU;
        for r in 448..452 {
            pintar(
                l / 2 + (g.cos() * f64::from(r)) as i32,
                a / 2 + (g.sin() * f64::from(r)) as i32,
                BRANCO,
            );
        }
    }
    let tamanho = format!("{largura} X {altura}");
    for (texto, centro) in [(nome, a / 2 - 80), (tamanho.as_str(), a / 2 + 80)] {
        let letras: Vec<char> = texto.chars().take(32).collect();
        let n = letras.len() as i32;
        let e = (1600 / (n.max(1) * 6)).clamp(2, 14);
        let (inicio, topo) = (l / 2 - n * 6 * e / 2, centro - 7 * e / 2);
        for y in topo - e..topo + 8 * e {
            for x in inicio - e..inicio + n * 6 * e {
                pintar(x, y, [0, 0, 0]);
            }
        }
        for (i, c) in letras.into_iter().enumerate() {
            for (linha, bits) in letra(c).into_iter().enumerate() {
                for coluna in 0..5 {
                    if bits & (16 >> coluna) != 0 {
                        for dy in 0..e {
                            for dx in 0..e {
                                pintar(
                                    inicio + (i as i32 * 6 + coluna) * e + dx,
                                    topo + linha as i32 * e + dy,
                                    BRANCO,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    q
}

pub fn imagem(largura: u32, altura: u32, dados: Vec<u8>) -> Option<Arc<RenderImage>> {
    image::RgbaImage::from_raw(largura, altura, dados)
        .map(|pixels| Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// O que a thread de mapeamento deve montar.
pub struct Pedido {
    pub config: Arc<Avancada>,
    /// Muda junto com a configuração.
    pub geracao: u64,
    pub video: Option<Arc<RenderImage>>,
    pub numero: u64,
    /// Screens a montar.
    pub screens: Vec<usize>,
    pub teste: bool,
}

pub struct Resultado {
    pub geracao: u64,
    pub numero: u64,
    pub screens: Vec<(usize, Arc<RenderImage>)>,
    /// Tempo gasto montando os quadros, em milissegundos.
    pub ms: f64,
}

type Caixote = Arc<(Mutex<(Option<Pedido>, bool)>, Condvar)>;

/// Thread que mapeia o pedido mais recente; os que ficaram para trás são
/// descartados.
pub struct Mapeador {
    caixote: Caixote,
    pub resultados: Receiver<Resultado>,
}

impl Mapeador {
    pub fn novo() -> Mapeador {
        let caixote: Caixote = Arc::default();
        let (envio, resultados) = channel();
        let meu = caixote.clone();
        thread::spawn(move || {
            let mut oficina = Oficina::default();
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
                if envio.send(oficina.montar(pedido)).is_err() {
                    return;
                }
            }
        });
        Mapeador {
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

impl Drop for Mapeador {
    fn drop(&mut self) {
        if let Ok(mut guarda) = self.caixote.0.lock() {
            guarda.1 = true;
            self.caixote.1.notify_one();
        }
    }
}

/// Tabelas e padrões guardados entre quadros.
#[derive(Default)]
struct Oficina {
    geracao: u64,
    tabelas: Vec<(usize, (u32, u32), Tabela)>,
    padroes: Vec<(usize, Vec<u8>)>,
}

impl Oficina {
    fn montar(&mut self, pedido: Pedido) -> Resultado {
        if pedido.geracao != self.geracao {
            self.geracao = pedido.geracao;
            self.tabelas.clear();
            self.padroes.clear();
        }
        let inicio = Instant::now();
        let mut screens = Vec::new();
        for &i in &pedido.screens {
            let Some(screen) = pedido.config.screens.get(i) else {
                continue;
            };
            let tamanho = if pedido.teste {
                COMPOSICAO
            } else {
                let Some(video) = &pedido.video else {
                    continue;
                };
                let t = video.size(0);
                (t.width.0 as u32, t.height.0 as u32)
            };
            let posicao = self
                .tabelas
                .iter()
                .position(|(s, t, _)| *s == i && *t == tamanho)
                .unwrap_or_else(|| {
                    self.tabelas.retain(|(s, _, _)| *s != i);
                    self.tabelas
                        .push((i, tamanho, Tabela::nova(screen, tamanho)));
                    self.tabelas.len() - 1
                });
            let tabela = &self.tabelas[posicao].2;
            let dados = if pedido.teste {
                if !self.padroes.iter().any(|(s, _)| *s == i) {
                    let dimensao = (screen.largura, screen.altura);
                    self.padroes
                        .push((i, padrao_de_teste(&screen.nome, dimensao)));
                }
                self.padroes
                    .iter()
                    .find(|(s, _)| *s == i)
                    .map(|(_, p)| tabela.aplicar(p))
            } else {
                pedido
                    .video
                    .as_ref()
                    .and_then(|v| v.as_bytes(0))
                    .map(|v| tabela.aplicar(v))
            };
            if let Some(quadro) = dados.and_then(|d| imagem(tabela.largura, tabela.altura, d)) {
                screens.push((i, quadro));
            }
        }
        Resultado {
            geracao: pedido.geracao,
            numero: pedido.numero,
            screens,
            ms: inicio.elapsed().as_secs_f64() * 1000.,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::motor::avancada::{FormaPronta, Modificador, modificar};
    use crate::motor::geometria::Forma;
    use crate::motor::warp::ModoWarp;

    /// Vídeo 4x2 em que cada pixel tem o próprio número no azul.
    fn video() -> Vec<u8> {
        (0..8u8).flat_map(|n| [n * 10, 100, 200, 255]).collect()
    }

    fn pequena() -> Screen {
        let mut s = Screen::nova("S".into());
        s.redimensionar(16, 16);
        // A tela quadrada nasce com faixas; aqui os testes usam ela inteira.
        s.slices[0].saida = Forma::retangulo(0., 0., 16., 16.);
        s
    }

    fn azul(q: &[u8], l: u32, x: u32, y: u32) -> u8 {
        q[((y * l + x) * 4) as usize]
    }

    #[test]
    fn slice_total_mantem_a_imagem_com_faixas() {
        // 4x2 numa composição 16:9 sobra faixa em cima e embaixo.
        let mut s = pequena();
        s.redimensionar(32, 18);
        let q = Tabela::nova(&s, (4, 2)).aplicar(&video());
        assert_eq!(azul(&q, 32, 0, 2), 0);
        assert_eq!(azul(&q, 32, 31, 2), 30);
        assert_eq!(azul(&q, 32, 31, 15), 70);
        assert_eq!(&q[0..4], [0, 0, 0, 255]);
    }

    #[test]
    fn entrada_flip_e_metade() {
        let mut s = pequena();
        // Metade direita da composição na metade esquerda da screen.
        modificar(
            &mut s.slices[0].entrada,
            Modificador::MetadeDireita,
            (1920., 1080.),
        );
        modificar(
            &mut s.slices[0].saida,
            Modificador::MetadeEsquerda,
            (16., 16.),
        );
        let q = Tabela::nova(&s, (1920, 1080));
        assert_eq!(q.indices[0] % 1920, 1020);
        assert_eq!(q.indices[15], PRETO);
        s.slices[0].flip_h = true;
        let q = Tabela::nova(&s, (1920, 1080));
        assert_eq!(q.indices[0] % 1920, 1860);
    }

    #[test]
    fn warp_deixa_preto_fora_dos_cantos() {
        let mut s = pequena();
        s.slices[0].saida.cantos[0] = ponto(8., 0.);
        let t = Tabela::nova(&s, (1920, 1080));
        assert_eq!(t.indices[0], PRETO);
        assert_ne!(t.indices[12], PRETO);
    }

    #[test]
    fn warp_neutro_usa_o_caminho_antigo_e_grade_deforma() {
        let mut s = pequena();
        s.redimensionar(64, 64);
        let base = Tabela::nova(&s, (1920, 1080));
        s.slices[0].warp = Warp::reto(ModoWarp::Bezier, 3, 3);
        assert!(Tabela::nova(&s, (1920, 1080)).indices == base.indices);
        // Um nada fora da grade reta já passa pelos triângulos: mesma imagem,
        // sem frestas.
        s.slices[0].warp.pontos[4].x += 2e-9;
        let quase = Tabela::nova(&s, (1920, 1080));
        // Nos limites exatos entre dois pixels o arredondamento pode trocar o
        // vizinho; mais que isso seria erro.
        for (&a, &b) in quase.indices.iter().zip(&base.indices) {
            assert!(a != PRETO && b != PRETO);
            assert!((a % 1920).abs_diff(b % 1920) <= 1 && (a / 1920).abs_diff(b / 1920) <= 1);
        }
        // O meio da grade vai para a direita: o pixel do meio mostra um ponto
        // mais à esquerda do vídeo.
        s.slices[0].warp.pontos[4].x = 0.75;
        let t = Tabela::nova(&s, (1920, 1080));
        let x = |t: &Tabela| t.indices[32 * 64 + 32] % 1920;
        assert!(x(&t) + 300 < x(&base), "{} {}", x(&t), x(&base));
        assert!(t.indices.iter().all(|&i| i != PRETO));
        // Borda puxada para dentro fica preta.
        s.slices[0].warp.pontos[0] = ponto(0.3, 0.3);
        assert_eq!(Tabela::nova(&s, (1920, 1080)).indices[65], PRETO);
    }

    #[test]
    fn mascara_recorta_e_invertida_fura() {
        let mut s = pequena();
        let mut mascara = Mascara {
            nome: "m".into(),
            pontos: FormaPronta::Retangulo.pontos(16., 16.),
            giro: 0.,
            invertida: false,
        };
        s.mascaras.push(mascara.clone());
        let t = Tabela::nova(&s, (16, 9));
        assert_eq!(t.indices[5 * 16], PRETO);
        assert_ne!(t.indices[8 * 16 + 8], PRETO);
        mascara.invertida = true;
        s.mascaras = vec![mascara];
        let t = Tabela::nova(&s, (16, 9));
        assert_ne!(t.indices[5 * 16], PRETO);
        assert_eq!(t.indices[8 * 16 + 8], PRETO);
    }

    #[test]
    fn cor_chave_opacidade_e_screen_desligada() {
        let mut s = pequena();
        s.slices[0].cor.vermelho = -100.;
        s.opacidade = 50.;
        let q = Tabela::nova(&s, (4, 2)).aplicar(&video());
        // Azul 40 e verde 100 pela metade, sem vermelho.
        assert_eq!(&q[8 * 16 * 4..][..4], [20, 50, 0, 255]);
        s.slices[0].chave = true;
        s.slices[0].cor = Cor::default();
        s.opacidade = 100.;
        let q = Tabela::nova(&s, (4, 2)).aplicar(&video());
        assert_eq!(&q[8 * 16 * 4..][..4], [255, 255, 255, 255]);
        s.ligada = false;
        let q = Tabela::nova(&s, (4, 2)).aplicar(&video());
        assert!(q.chunks(4).all(|p| p == [0, 0, 0, 255]));
    }

    #[test]
    fn black_bg_cobre_a_slice_de_baixo() {
        let mut s = pequena();
        s.redimensionar(32, 32);
        s.nova_slice();
        // Entrada fora da imagem (a faixa preta do 4x2): transparente.
        s.slices[1].entrada = Forma::retangulo(0., 0., 1920., 40.);
        let t = Tabela::nova(&s, (4, 2));
        assert_ne!(t.indices[16 * 32], PRETO);
        s.slices[1].fundo_preto = true;
        let t = Tabela::nova(&s, (4, 2));
        assert_eq!(t.indices[16 * 32], PRETO);
    }

    /// `cargo test --release tempo_do_mapa -- --ignored --nocapture`
    #[test]
    #[ignore = "medição"]
    fn tempo_do_mapa() {
        let mut s = Screen::nova("S".into());
        s.slices[0].saida.cantos[0] = ponto(200., 100.);
        s.slices[0].saida.cantos[2] = ponto(1700., 1000.);
        let video = vec![128; 1920 * 1080 * 4];
        let medir = |s: &Screen, rotulo: &str| {
            let t0 = Instant::now();
            let t = Tabela::nova(s, (1920, 1080));
            let tabela = t0.elapsed();
            let t0 = Instant::now();
            for _ in 0..50 {
                std::hint::black_box(t.aplicar(&video));
            }
            println!(
                "{rotulo}: tabela {:.1} ms, quadro {:.1} ms",
                tabela.as_secs_f64() * 1000.,
                t0.elapsed().as_secs_f64() * 1000. / 50.
            );
        };
        medir(&s, "warp 1080p");
        s.cor.brilho = 10.;
        medir(&s, "warp 1080p + cor");
        s.cor.brilho = 0.;
        s.slices[0].warp = Warp::reto(ModoWarp::Bezier, 5, 5);
        s.slices[0].warp.pontos[12] = ponto(0.6, 0.55);
        medir(&s, "bezier 5x5 1080p");
    }

    #[test]
    fn neutro_e_ajustado_tem_o_mesmo_enquadramento_fora_de_16_9() {
        for (l, a, x, y, lc, ac) in [
            (1920, 1200, 0, 60, 1920, 1080),
            (1024, 768, 0, 96, 1024, 576),
            (2560, 1080, 320, 0, 1920, 1080),
        ] {
            let mut screen = Screen::nova("S".into());
            screen.redimensionar(l, a);
            assert!(screen.neutra());
            screen.cor.brilho = 1.;
            let tabela = Tabela::nova(&screen, (1920, 1080));
            let preto = |x: u32, y: u32| tabela.indices[(y * l + x) as usize] == PRETO;
            assert!(!preto(x, y) && !preto(x + lc - 1, y + ac - 1), "{l}x{a}");
            let fora = tabela.indices.iter().filter(|&&i| i == PRETO).count();
            assert_eq!(fora as u32, l * a - lc * ac, "{l}x{a}");
        }
    }
}
