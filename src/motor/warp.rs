//! Warp de uma slice na saída: grade de pontos, Linear ou Bezier, por dentro
//! dos quatro cantos de perspectiva.
//!
//! Os pontos ficam no quadrado unitário da slice (0 a 1); a perspectiva dos
//! cantos vem depois. Assim o warp acompanha a slice quando ela é movida,
//! redimensionada ou a screen troca de resolução.

use super::geometria::{Ponto, Projecao, ponto};

/// Pontos por linha ou coluna da grade.
pub const MIN_GRADE: usize = 2;
pub const MAX_GRADE: usize = 9;
/// Passos em que a grade inteira é quebrada, por eixo, para desenhar e mapear.
const PASSOS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoWarp {
    Linear,
    Bezier,
}

/// Alças Bezier de um ponto: deslocamento até o controle no sentido das colunas
/// (`h`) e das linhas (`v`). O lado oposto é o espelho, então a curva é lisa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alcas {
    pub h: Ponto,
    pub v: Ponto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Warp {
    pub modo: ModoWarp,
    pub colunas: usize,
    pub linhas: usize,
    /// Linha a linha, de cima para baixo.
    pub pontos: Vec<Ponto>,
    pub alcas: Vec<Alcas>,
}

impl Default for Warp {
    fn default() -> Self {
        Self::reto(ModoWarp::Linear, 2, 2)
    }
}

fn bezier(p: [Ponto; 4], t: f64) -> Ponto {
    let u = 1. - t;
    let k = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
    ponto(
        (0..4).map(|i| k[i] * p[i].x).sum(),
        (0..4).map(|i| k[i] * p[i].y).sum(),
    )
}

fn entre(a: Ponto, b: Ponto, t: f64) -> Ponto {
    ponto(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

impl Warp {
    /// Grade uniforme, que não deforma nada.
    pub fn reto(modo: ModoWarp, colunas: usize, linhas: usize) -> Warp {
        let colunas = colunas.clamp(MIN_GRADE, MAX_GRADE);
        let linhas = linhas.clamp(MIN_GRADE, MAX_GRADE);
        let (dx, dy) = (1. / (colunas - 1) as f64, 1. / (linhas - 1) as f64);
        let pontos = (0..linhas)
            .flat_map(|j| (0..colunas).map(move |i| ponto(i as f64 * dx, j as f64 * dy)))
            .collect();
        let alca = Alcas {
            h: ponto(dx / 3., 0.),
            v: ponto(0., dy / 3.),
        };
        Warp {
            modo,
            colunas,
            linhas,
            pontos,
            alcas: vec![alca; colunas * linhas],
        }
    }

    /// Sem deformação (em Linear as alças não contam).
    pub fn neutro(&self) -> bool {
        let reto = Warp::reto(self.modo, self.colunas, self.linhas);
        let perto = |a: Ponto, b: Ponto| a.distancia(b) < 1e-9;
        self.pontos
            .iter()
            .zip(&reto.pontos)
            .all(|(&a, &b)| perto(a, b))
            && (self.modo == ModoWarp::Linear
                || self
                    .alcas
                    .iter()
                    .zip(&reto.alcas)
                    .all(|(a, b)| perto(a.h, b.h) && perto(a.v, b.v)))
    }

    /// Para onde vai o ponto `(s, t)` da slice.
    pub fn em(&self, s: f64, t: f64) -> Ponto {
        let celula = |v: f64, n: usize| {
            let v = v.clamp(0., 1.) * (n - 1) as f64;
            let i = (v.floor() as usize).min(n - 2);
            (i, v - i as f64)
        };
        let (i, a) = celula(s, self.colunas);
        let (j, b) = celula(t, self.linhas);
        let k00 = j * self.colunas + i;
        let (k10, k01) = (k00 + 1, k00 + self.colunas);
        let k11 = k01 + 1;
        let p = |k: usize| self.pontos[k];
        let cima = entre(p(k00), p(k10), a);
        let baixo = entre(p(k01), p(k11), a);
        let reto = entre(cima, baixo, b);
        if self.modo == ModoWarp::Linear {
            return reto;
        }
        let h = |de: usize, ate: usize| {
            [
                p(de),
                p(de).mais(self.alcas[de].h),
                p(ate).menos(self.alcas[ate].h),
                p(ate),
            ]
        };
        let v = |de: usize, ate: usize| {
            [
                p(de),
                p(de).mais(self.alcas[de].v),
                p(ate).menos(self.alcas[ate].v),
                p(ate),
            ]
        };
        // Superfície de Coons sobre as quatro bordas curvas da célula.
        let horizontais = entre(bezier(h(k00, k10), a), bezier(h(k01, k11), a), b);
        let verticais = entre(bezier(v(k00, k01), b), bezier(v(k10, k11), b), a);
        horizontais.mais(verticais).menos(reto)
    }

    /// Passos por célula em cada eixo.
    pub fn passos(&self) -> (usize, usize) {
        let por = |n: usize| (PASSOS / (n - 1)).max(8);
        (por(self.colunas), por(self.linhas))
    }

    /// Muda a quantidade de pontos, mantendo o formato o mais perto possível.
    pub fn dividir(&mut self, colunas: usize, linhas: usize) {
        let mut nova = Warp::reto(self.modo, colunas, linhas);
        if (nova.colunas, nova.linhas) == (self.colunas, self.linhas) {
            return;
        }
        if !self.neutro() {
            let (dx, dy) = (
                1. / (nova.colunas - 1) as f64,
                1. / (nova.linhas - 1) as f64,
            );
            let e = 1e-5;
            for j in 0..nova.linhas {
                for i in 0..nova.colunas {
                    let (s, t) = (i as f64 * dx, j as f64 * dy);
                    let k = j * nova.colunas + i;
                    nova.pontos[k] = self.em(s, t);
                    // Alça: um terço do passo na direção da curva naquele ponto.
                    let derivada = |a: Ponto, b: Ponto, intervalo: f64, passo: f64| {
                        let d = b.menos(a);
                        let f = passo / 3. / intervalo;
                        ponto(d.x * f, d.y * f)
                    };
                    let (s0, s1) = ((s - e).max(0.), (s + e).min(1.));
                    let (t0, t1) = ((t - e).max(0.), (t + e).min(1.));
                    nova.alcas[k] = Alcas {
                        h: derivada(self.em(s0, t), self.em(s1, t), s1 - s0, dx),
                        v: derivada(self.em(s, t0), self.em(s, t1), t1 - t0, dy),
                    };
                }
            }
        }
        *self = nova;
    }

    /// Linhas da grade (horizontais e verticais), já com a perspectiva.
    pub fn grade(&self, p: &Projecao) -> Vec<Vec<Ponto>> {
        let (px, py) = self.passos();
        let (nx, ny) = (px * (self.colunas - 1), py * (self.linhas - 1));
        let linha = |f: &dyn Fn(f64) -> Ponto, n: usize| {
            (0..=n)
                .map(|k| {
                    let q = f(k as f64 / n as f64);
                    p.aplicar(q).unwrap_or_default()
                })
                .collect()
        };
        let mut linhas: Vec<Vec<Ponto>> = Vec::new();
        for j in 0..self.linhas {
            let t = j as f64 / (self.linhas - 1) as f64;
            linhas.push(linha(&|s| self.em(s, t), nx));
        }
        for i in 0..self.colunas {
            let s = i as f64 / (self.colunas - 1) as f64;
            linhas.push(linha(&|t| self.em(s, t), ny));
        }
        linhas
    }

    /// O lado em que a alça aparece: para dentro na última coluna ou linha.
    fn lados(&self, k: usize) -> (f64, f64) {
        let h = if k % self.colunas == self.colunas - 1 {
            -1.
        } else {
            1.
        };
        let v = if k / self.colunas == self.linhas - 1 {
            -1.
        } else {
            1.
        };
        (h, v)
    }

    fn controles(&self, k: usize) -> (Ponto, Ponto) {
        let (lh, lv) = self.lados(k);
        let (p, a) = (self.pontos[k], self.alcas[k]);
        (
            p.mais(ponto(a.h.x * lh, a.h.y * lh)),
            p.mais(ponto(a.v.x * lv, a.v.y * lv)),
        )
    }
}

/// Os pontos que o modo Edit Points oferece, em pixels da screen, nesta ordem:
/// os 4 cantos de perspectiva, os pontos da grade e, em Bezier, as duas alças
/// de cada ponto.
pub fn pontos_de_edicao(cantos: &[Ponto; 4], warp: &Warp) -> Vec<Ponto> {
    let p = Projecao::do_quadrado(cantos);
    let tela = |q: Ponto| p.aplicar(q).unwrap_or_default();
    let mut pontos = cantos.to_vec();
    pontos.extend(warp.pontos.iter().map(|&q| tela(q)));
    if warp.modo == ModoWarp::Bezier {
        for k in 0..warp.pontos.len() {
            let (h, v) = warp.controles(k);
            pontos.extend([tela(h), tela(v)]);
        }
    }
    pontos
}

/// Desloca, em pixels da screen, os pontos escolhidos (índices de
/// [`pontos_de_edicao`]). Cada escolhido anda exatamente `d`; o que não foi
/// escolhido acompanha os cantos.
pub fn mover_pontos(cantos: &mut [Ponto; 4], warp: &mut Warp, escolhidos: &[usize], d: Ponto) {
    let antes = pontos_de_edicao(cantos, warp);
    for &i in escolhidos {
        if let Some(c) = cantos.get_mut(i) {
            *c = c.mais(d);
        }
    }
    let Some(volta) = Projecao::do_quadrado(cantos).inversa() else {
        return;
    };
    // Perto do horizonte a volta explode; o limite mantém o arquivo legível.
    let para_slice = |q: Ponto| {
        let q = volta.aplicar(q).unwrap_or_default();
        ponto(q.x.clamp(-100., 100.), q.y.clamp(-100., 100.))
    };
    let n = warp.pontos.len();
    for &i in escolhidos {
        if (4..4 + n).contains(&i) {
            warp.pontos[i - 4] = para_slice(antes[i].mais(d));
        }
    }
    for &i in escolhidos {
        if i >= 4 + n && i < antes.len() {
            let (k, vertical) = ((i - 4 - n) / 2, (i - 4 - n) % 2 == 1);
            let (lh, lv) = warp.lados(k);
            let lado = if vertical { lv } else { lh };
            // Alça escolhida junto com o ponto dela já andou com ele.
            let alvo = para_slice(antes[i].mais(d)).menos(warp.pontos[k]);
            let alvo = ponto(alvo.x * lado, alvo.y * lado);
            if vertical {
                warp.alcas[k].v = alvo;
            } else {
                warp.alcas[k].h = alvo;
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cantos() -> [Ponto; 4] {
        [
            ponto(0., 0.),
            ponto(1000., 0.),
            ponto(1000., 500.),
            ponto(0., 500.),
        ]
    }

    fn perto(a: Ponto, b: Ponto) {
        assert!(a.distancia(b) < 1e-6, "{a:?} != {b:?}");
    }

    #[test]
    fn grade_reta_nao_deforma() {
        for modo in [ModoWarp::Linear, ModoWarp::Bezier] {
            for (c, l) in [(2, 2), (4, 3), (9, 9)] {
                let w = Warp::reto(modo, c, l);
                assert!(w.neutro());
                for (s, t) in [(0., 0.), (0.13, 0.77), (0.5, 0.5), (1., 1.)] {
                    perto(w.em(s, t), ponto(s, t));
                }
            }
        }
    }

    #[test]
    fn linear_e_bilinear_e_bezier_curva_a_borda() {
        let mut w = Warp::reto(ModoWarp::Linear, 3, 2);
        w.pontos[1] = ponto(0.5, 0.2);
        assert!(!w.neutro());
        perto(w.em(0.25, 0.), ponto(0.25, 0.1));
        perto(w.em(0.5, 0.5), ponto(0.5, 0.6));

        let mut w = Warp::reto(ModoWarp::Linear, 2, 2);
        w.alcas[0].h.y = 0.3;
        assert!(w.neutro(), "em Linear a alça não conta");
        w.modo = ModoWarp::Bezier;
        assert!(!w.neutro());
        // Cubica com um controle deslocado 0.3: 3/8 dele no meio.
        perto(w.em(0.5, 0.), ponto(0.5, 0.3 * 3. / 8.));
        perto(w.em(0.5, 1.), ponto(0.5, 1.));
    }

    #[test]
    fn dividir_mantem_o_formato() {
        for modo in [ModoWarp::Linear, ModoWarp::Bezier] {
            let mut w = Warp::reto(modo, 3, 3);
            w.pontos[4] = ponto(0.6, 0.55);
            let antes = w.clone();
            w.dividir(5, 5);
            assert_eq!(w.pontos.len(), 25);
            perto(w.em(0.5, 0.5), antes.em(0.5, 0.5));
            perto(w.em(0.25, 0.5), antes.em(0.25, 0.5));
            w.dividir(1, 99);
            assert_eq!((w.colunas, w.linhas), (2, 9));
        }
    }

    #[test]
    fn mover_pontos_anda_exatamente_o_pedido() {
        let mut cantos = self::cantos();
        let mut w = Warp::reto(ModoWarp::Bezier, 2, 2);
        let n = w.pontos.len();
        let antes = pontos_de_edicao(&cantos, &w);
        assert_eq!(antes.len(), 4 + 3 * n);
        let d = ponto(10., 5.);
        // Canto, o ponto da grade no mesmo canto, outro ponto e uma alça dele.
        let escolhidos = [0, 4, 5, 4 + n + 2];
        mover_pontos(&mut cantos, &mut w, &escolhidos, d);
        let depois = pontos_de_edicao(&cantos, &w);
        for i in escolhidos {
            perto(depois[i], antes[i].mais(d));
        }
        // Só o canto: a grade acompanha.
        let mut w = Warp::reto(ModoWarp::Linear, 2, 2);
        let mut cantos = self::cantos();
        mover_pontos(&mut cantos, &mut w, &[1], d);
        perto(pontos_de_edicao(&cantos, &w)[5], cantos[1]);
        assert!(w.neutro());
    }
}
