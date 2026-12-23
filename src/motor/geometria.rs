//! Formas de quatro cantos, perspectiva, encaixe e contas dos campos numéricos.

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ponto {
    pub x: f64,
    pub y: f64,
}

pub fn ponto(x: f64, y: f64) -> Ponto {
    Ponto { x, y }
}

impl Ponto {
    pub fn mais(self, o: Ponto) -> Ponto {
        ponto(self.x + o.x, self.y + o.y)
    }

    pub fn menos(self, o: Ponto) -> Ponto {
        ponto(self.x - o.x, self.y - o.y)
    }

    pub fn distancia(self, o: Ponto) -> f64 {
        (self.x - o.x).hypot(self.y - o.y)
    }

    /// Gira em torno da origem (radianos, horário na tela).
    pub fn girado(self, angulo: f64) -> Ponto {
        let (s, c) = angulo.sin_cos();
        ponto(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    pub fn girado_em(self, centro: Ponto, angulo: f64) -> Ponto {
        self.menos(centro).girado(angulo).mais(centro)
    }
}

/// Retângulo alinhado aos eixos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caixa {
    pub x: f64,
    pub y: f64,
    pub l: f64,
    pub a: f64,
}

impl Caixa {
    pub fn de(pontos: &[Ponto]) -> Caixa {
        let mut min = ponto(f64::MAX, f64::MAX);
        let mut max = ponto(f64::MIN, f64::MIN);
        for p in pontos {
            min = ponto(min.x.min(p.x), min.y.min(p.y));
            max = ponto(max.x.max(p.x), max.y.max(p.y));
        }
        if pontos.is_empty() {
            (min, max) = (Ponto::default(), Ponto::default());
        }
        Caixa {
            x: min.x,
            y: min.y,
            l: max.x - min.x,
            a: max.y - min.y,
        }
    }

    pub fn centro(&self) -> Ponto {
        ponto(self.x + self.l / 2., self.y + self.a / 2.)
    }
}

/// Caixa dos pontos vista num referencial girado de `giro`: a posição é a do
/// centro no mundo e o tamanho é o medido no referencial girado.
pub fn caixa_girada(pontos: &[Ponto], giro: f64) -> Caixa {
    let retos: Vec<Ponto> = pontos.iter().map(|p| p.girado(-giro)).collect();
    let caixa = Caixa::de(&retos);
    let centro = caixa.centro().girado(giro);
    Caixa {
        x: centro.x - caixa.l / 2.,
        y: centro.y - caixa.a / 2.,
        ..caixa
    }
}

/// Estica os pontos para que a caixa girada passe a ser `nova`.
pub fn ajustar_caixa(pontos: &mut [Ponto], giro: f64, nova: Caixa) {
    let atual = caixa_girada(pontos, giro);
    let (de, para) = (atual.centro(), nova.centro());
    let fator = |novo: f64, velho: f64| {
        if velho.abs() < 1e-9 { 1. } else { novo / velho }
    };
    let (fx, fy) = (fator(nova.l, atual.l), fator(nova.a, atual.a));
    for p in pontos {
        let local = p.menos(de).girado(-giro);
        *p = ponto(local.x * fx, local.y * fy).girado(giro).mais(para);
    }
}

/// Cantos na ordem superior esquerdo, superior direito, inferior direito e
/// inferior esquerdo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forma {
    pub cantos: [Ponto; 4],
    /// Em radianos.
    pub giro: f64,
}

impl Forma {
    pub fn retangulo(x: f64, y: f64, l: f64, a: f64) -> Forma {
        Forma {
            cantos: [
                ponto(x, y),
                ponto(x + l, y),
                ponto(x + l, y + a),
                ponto(x, y + a),
            ],
            giro: 0.,
        }
    }

    pub fn caixa(&self) -> Caixa {
        caixa_girada(&self.cantos, self.giro)
    }

    /// Caixa alinhada aos eixos que cobre a forma.
    pub fn limites(&self) -> Caixa {
        Caixa::de(&self.cantos)
    }

    #[cfg(test)]
    pub fn definir_caixa(&mut self, caixa: Caixa) {
        let caixa = Caixa {
            l: caixa.l.max(1.),
            a: caixa.a.max(1.),
            ..caixa
        };
        ajustar_caixa(&mut self.cantos, self.giro, caixa);
    }

    pub fn mover(&mut self, d: Ponto) {
        for c in &mut self.cantos {
            *c = c.mais(d);
        }
    }

    #[cfg(test)]
    pub fn girar_para(&mut self, giro: f64) {
        let centro = self.caixa().centro();
        for c in &mut self.cantos {
            *c = c.girado_em(centro, giro - self.giro);
        }
        self.giro = giro;
    }

    /// Estica a forma na proporção em que o palco mudou de tamanho.
    pub fn escalar(&mut self, fx: f64, fy: f64) {
        for c in &mut self.cantos {
            *c = ponto(c.x * fx, c.y * fy);
        }
    }
}

/// Ponto dentro do polígono (regra par-ímpar).
pub fn dentro(poligono: &[Ponto], p: Ponto) -> bool {
    let mut dentro = false;
    let mut anterior = match poligono.last() {
        Some(&u) => u,
        None => return false,
    };
    for &atual in poligono {
        if (atual.y > p.y) != (anterior.y > p.y)
            && p.x < (anterior.x - atual.x) * (p.y - atual.y) / (anterior.y - atual.y) + atual.x
        {
            dentro = !dentro;
        }
        anterior = atual;
    }
    dentro
}

/// Aresta mais próxima de `p`: (índice do ponto inicial, distância, projeção).
pub fn aresta_proxima(poligono: &[Ponto], p: Ponto) -> Option<(usize, f64, Ponto)> {
    (0..poligono.len())
        .map(|i| {
            let (a, b) = (poligono[i], poligono[(i + 1) % poligono.len()]);
            let ab = b.menos(a);
            let ap = p.menos(a);
            let tamanho = ab.x * ab.x + ab.y * ab.y;
            let t = if tamanho < 1e-12 {
                0.
            } else {
                ((ap.x * ab.x + ap.y * ab.y) / tamanho).clamp(0., 1.)
            };
            let q = ponto(a.x + ab.x * t, a.y + ab.y * t);
            (i, p.distancia(q), q)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Transformação projetiva 3x3.
#[derive(Debug, Clone, Copy)]
pub struct Projecao(pub [f64; 9]);

impl Projecao {
    /// Do quadrado unitário (u, v) para os quatro cantos.
    pub fn do_quadrado(c: &[Ponto; 4]) -> Projecao {
        let [p0, p1, p2, p3] = *c;
        let sx = p0.x - p1.x + p2.x - p3.x;
        let sy = p0.y - p1.y + p2.y - p3.y;
        let (dx1, dx2) = (p1.x - p2.x, p3.x - p2.x);
        let (dy1, dy2) = (p1.y - p2.y, p3.y - p2.y);
        let det = dx1 * dy2 - dx2 * dy1;
        let (g, h) = if (sx.abs() < 1e-9 && sy.abs() < 1e-9) || det.abs() < 1e-12 {
            (0., 0.)
        } else {
            ((sx * dy2 - dx2 * sy) / det, (dx1 * sy - sx * dy1) / det)
        };
        Projecao([
            p1.x - p0.x + g * p1.x,
            p3.x - p0.x + h * p3.x,
            p0.x,
            p1.y - p0.y + g * p1.y,
            p3.y - p0.y + h * p3.y,
            p0.y,
            g,
            h,
            1.,
        ])
    }

    pub fn inversa(&self) -> Option<Projecao> {
        let [a, b, c, d, e, f, g, h, i] = self.0;
        let m = [
            e * i - f * h,
            c * h - b * i,
            b * f - c * e,
            f * g - d * i,
            a * i - c * g,
            c * d - a * f,
            d * h - e * g,
            b * g - a * h,
            a * e - b * d,
        ];
        let det = a * m[0] + b * m[3] + c * m[6];
        (det.abs() > 1e-9).then(|| Projecao(m.map(|v| v / det)))
    }

    #[cfg(test)]
    /// `None` atrás do horizonte.
    pub fn aplicar(&self, p: Ponto) -> Option<Ponto> {
        let m = &self.0;
        let w = m[6] * p.x + m[7] * p.y + m[8];
        (w.abs() > 1e-12).then(|| {
            ponto(
                (m[0] * p.x + m[1] * p.y + m[2]) / w,
                (m[3] * p.x + m[4] * p.y + m[5]) / w,
            )
        })
    }
}

/// Ajuste que leva um dos valores de `meus` ao alvo mais próximo, se houver um
/// a menos de `limite`.
pub fn encaixe(meus: &[f64], alvos: &[f64], limite: f64) -> f64 {
    meus.iter()
        .flat_map(|m| alvos.iter().map(move |a| a - m))
        .filter(|d| d.abs() <= limite)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.)
}

/// Conta digitada num campo: números, + - * / e parênteses.
pub fn calcular(texto: &str) -> Option<f64> {
    let letras: Vec<char> = texto
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    if letras.is_empty() || letras.len() > 80 {
        return None;
    }
    let mut i = 0;
    let valor = soma(&letras, &mut i)?;
    (i == letras.len() && valor.is_finite()).then_some(valor)
}

fn soma(t: &[char], i: &mut usize) -> Option<f64> {
    let mut valor = produto(t, i)?;
    while let Some(&op @ ('+' | '-')) = t.get(*i) {
        *i += 1;
        let outro = produto(t, i)?;
        valor = if op == '+' {
            valor + outro
        } else {
            valor - outro
        };
    }
    Some(valor)
}

fn produto(t: &[char], i: &mut usize) -> Option<f64> {
    let mut valor = fator(t, i)?;
    while let Some(&op @ ('*' | '/')) = t.get(*i) {
        *i += 1;
        let outro = fator(t, i)?;
        valor = if op == '*' {
            valor * outro
        } else {
            valor / outro
        };
    }
    Some(valor)
}

fn fator(t: &[char], i: &mut usize) -> Option<f64> {
    match t.get(*i)? {
        '-' => {
            *i += 1;
            fator(t, i).map(|v| -v)
        }
        '(' => {
            *i += 1;
            let valor = soma(t, i)?;
            (t.get(*i) == Some(&')')).then(|| {
                *i += 1;
                valor
            })
        }
        _ => {
            let inicio = *i;
            while t.get(*i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                *i += 1;
            }
            t[inicio..*i].iter().collect::<String>().parse().ok()
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perto(a: Ponto, b: Ponto) -> bool {
        a.distancia(b) < 1e-6
    }

    #[test]
    fn caixa_de_forma_girada_volta_igual() {
        let mut forma = Forma::retangulo(100., 100., 200., 100.);
        forma.girar_para(std::f64::consts::FRAC_PI_2);
        let c = forma.caixa();
        assert!((c.x - 100.).abs() < 1e-6 && (c.l - 200.).abs() < 1e-6);
        forma.definir_caixa(Caixa {
            x: 10.,
            y: 20.,
            l: 40.,
            a: 80.,
        });
        let c = forma.caixa();
        assert!((c.x - 10.).abs() < 1e-6 && (c.y - 20.).abs() < 1e-6);
        assert!((c.l - 40.).abs() < 1e-6 && (c.a - 80.).abs() < 1e-6);
    }

    #[test]
    fn projecao_leva_os_cantos_e_volta() {
        let cantos = [
            ponto(10., 20.),
            ponto(300., 0.),
            ponto(280., 250.),
            ponto(0., 200.),
        ];
        let ida = Projecao::do_quadrado(&cantos);
        let volta = ida.inversa().unwrap();
        for (uv, canto) in [
            (ponto(0., 0.), cantos[0]),
            (ponto(1., 0.), cantos[1]),
            (ponto(1., 1.), cantos[2]),
            (ponto(0., 1.), cantos[3]),
        ] {
            assert!(perto(ida.aplicar(uv).unwrap(), canto));
            assert!(perto(volta.aplicar(canto).unwrap(), uv));
        }
    }

    #[test]
    fn perspectiva_nao_e_linear() {
        // Trapézio: o meio da altura não cai no meio da tela.
        let trapezio = [
            ponto(40., 0.),
            ponto(60., 0.),
            ponto(100., 100.),
            ponto(0., 100.),
        ];
        let meio = Projecao::do_quadrado(&trapezio)
            .aplicar(ponto(0.5, 0.5))
            .unwrap();
        assert!((meio.x - 50.).abs() < 1e-6 && meio.y < 25.);
    }

    #[test]
    fn ponto_no_poligono_e_aresta() {
        let t = [ponto(0., 0.), ponto(10., 0.), ponto(5., 10.)];
        assert!(dentro(&t, ponto(5., 2.)));
        assert!(!dentro(&t, ponto(0., 9.)));
        let (i, d, _) = aresta_proxima(&t, ponto(5., -1.)).unwrap();
        assert_eq!(i, 0);
        assert!((d - 1.).abs() < 1e-9);
    }

    #[test]
    fn encaixa_no_alvo_mais_perto() {
        assert_eq!(encaixe(&[3., 103.], &[0., 100.], 5.), -3.);
        assert_eq!(encaixe(&[30.], &[0., 100.], 5.), 0.);
    }

    #[test]
    fn faz_contas() {
        assert_eq!(calcular("1920/3"), Some(640.));
        assert_eq!(calcular("(100+20)*2 - 40"), Some(200.));
        assert_eq!(calcular("-1,5"), Some(-1.5));
        assert_eq!(calcular("1/0"), None);
        assert_eq!(calcular("2+"), None);
        assert_eq!(calcular("abc"), None);
    }
}
