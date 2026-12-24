//! Configuração do Advanced Output: screens, slices, máscaras e o XML próprio.

use std::fmt::Write as _;

use super::geometria::{Forma, Ponto, ponto};
use super::warp::{Alcas, MAX_GRADE, MIN_GRADE, ModoWarp, Warp};

/// Tamanho da composição em que o Input Selection é medido.
pub const COMPOSICAO: (u32, u32) = (1920, 1080);
const LADO: std::ops::RangeInclusive<u32> = 16..=4096;
pub const MAX_SCREENS: usize = 16;
pub const MAX_SLICES: usize = 64;
pub const MAX_MASCARAS: usize = 32;
pub const MAX_PONTOS: usize = 256;

/// Onde a composição (16:9) cai numa tela `l` x `a`, sem deformar. É o mesmo
/// enquadramento da saída sem ajustes, da mapeada e do Test Card.
pub fn area_da_composicao(l: f64, a: f64) -> Forma {
    let (cl, ca) = (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1));
    let (lc, ac) = if l * ca <= a * cl {
        (l, l * ca / cl)
    } else {
        (a * cl / ca, a)
    };
    Forma::retangulo((l - lc) / 2., (a - ac) / 2., lc, ac)
}

/// Brilho, contraste e cores, todos de -100 a 100 (0 não muda nada).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cor {
    pub brilho: f64,
    pub contraste: f64,
    pub vermelho: f64,
    pub verde: f64,
    pub azul: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Slice {
    pub nome: String,
    /// Em pixels da composição.
    pub entrada: Forma,
    /// Em pixels da screen.
    pub saida: Forma,
    pub flip_h: bool,
    pub flip_v: bool,
    pub cor: Cor,
    pub chave: bool,
    pub fundo_preto: bool,
    pub warp: Warp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mascara {
    pub nome: String,
    /// Em pixels da screen.
    pub pontos: Vec<Ponto>,
    pub giro: f64,
    /// Ligado, a máscara abre um buraco em vez de recortar por fora.
    pub invertida: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FormaPronta {
    Retangulo,
    Triangulo,
    Circulo,
}

impl FormaPronta {
    /// Pontos da forma no meio de um palco `l` x `a`, com metade do tamanho.
    pub fn pontos(self, l: f64, a: f64) -> Vec<Ponto> {
        let (cx, cy, r) = (l / 2., a / 2., a / 4.);
        match self {
            Self::Retangulo => Forma::retangulo(l / 4., a / 4., l / 2., a / 2.)
                .cantos
                .to_vec(),
            Self::Triangulo => vec![
                ponto(cx, cy - r),
                ponto(cx + r, cy + r),
                ponto(cx - r, cy + r),
            ],
            Self::Circulo => (0..32)
                .map(|i| {
                    let g = f64::from(i) / 32. * std::f64::consts::TAU;
                    ponto(cx + r * g.cos(), cy + r * g.sin())
                })
                .collect(),
        }
    }
}

/// Monitor físico, identificado pela posição e tamanho em pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub largura: u32,
    pub altura: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub nome: String,
    pub ligada: bool,
    pub recolhida: bool,
    /// `None` é uma Virtual Screen.
    pub monitor: Option<Monitor>,
    pub largura: u32,
    pub altura: u32,
    /// De 0 a 100.
    pub opacidade: f64,
    pub cor: Cor,
    /// A última da lista fica na frente.
    pub slices: Vec<Slice>,
    pub mascaras: Vec<Mascara>,
}

/// Ações do clique direito na slice que mexem só na forma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modificador {
    CentroX,
    CentroY,
    EspelhoX,
    EspelhoY,
    MetadeEsquerda,
    MetadeDireita,
    MetadeDeBaixo,
    MetadeDeCima,
    AreaToda,
}

pub fn modificar(forma: &mut Forma, acao: Modificador, (l, a): (f64, f64)) {
    let centro = forma.caixa().centro();
    let inteira = |x, y, l, a| Forma::retangulo(x, y, l, a);
    match acao {
        Modificador::CentroX => forma.mover(ponto(l / 2. - centro.x, 0.)),
        Modificador::CentroY => forma.mover(ponto(0., a / 2. - centro.y)),
        Modificador::EspelhoX => forma.mover(ponto(l - 2. * centro.x, 0.)),
        Modificador::EspelhoY => forma.mover(ponto(0., a - 2. * centro.y)),
        Modificador::MetadeEsquerda => *forma = inteira(0., 0., l / 2., a),
        Modificador::MetadeDireita => *forma = inteira(l / 2., 0., l / 2., a),
        Modificador::MetadeDeBaixo => *forma = inteira(0., a / 2., l, a / 2.),
        Modificador::MetadeDeCima => *forma = inteira(0., 0., l, a / 2.),
        Modificador::AreaToda => *forma = inteira(0., 0., l, a),
    }
}

impl Screen {
    pub fn nova(nome: String) -> Screen {
        let (largura, altura) = COMPOSICAO;
        let mut screen = Screen {
            nome,
            ligada: true,
            recolhida: false,
            monitor: None,
            largura,
            altura,
            opacidade: 100.,
            cor: Cor::default(),
            slices: Vec::new(),
            mascaras: Vec::new(),
        };
        screen.nova_slice();
        screen
    }

    pub fn tamanho(&self) -> (f64, f64) {
        (f64::from(self.largura), f64::from(self.altura))
    }

    pub fn nova_slice(&mut self) -> Option<usize> {
        if self.slices.len() >= MAX_SLICES {
            return None;
        }
        let (l, a) = self.tamanho();
        let (cl, ca) = (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1));
        self.slices.push(Slice {
            nome: proximo_nome("Slice", self.slices.iter().map(|s| s.nome.as_str())),
            entrada: Forma::retangulo(0., 0., cl, ca),
            saida: area_da_composicao(l, a),
            flip_h: false,
            flip_v: false,
            cor: Cor::default(),
            chave: false,
            fundo_preto: false,
            warp: Warp::default(),
        });
        Some(self.slices.len() - 1)
    }

    /// Muda a resolução levando slices e máscaras na mesma proporção.
    pub fn redimensionar(&mut self, largura: u32, altura: u32) {
        let largura = largura.clamp(*LADO.start(), *LADO.end());
        let altura = altura.clamp(*LADO.start(), *LADO.end());
        let (fx, fy) = (
            f64::from(largura) / f64::from(self.largura),
            f64::from(altura) / f64::from(self.altura),
        );
        let antiga = area_da_composicao(f64::from(self.largura), f64::from(self.altura));
        let nova = area_da_composicao(f64::from(largura), f64::from(altura));
        for s in &mut self.slices {
            // A que ainda segue o enquadramento padrão continua sem deformar.
            if s.saida == antiga {
                s.saida = nova;
            } else {
                s.saida.escalar(fx, fy);
            }
        }
        for p in self.mascaras.iter_mut().flat_map(|m| &mut m.pontos) {
            *p = ponto(p.x * fx, p.y * fy);
        }
        (self.largura, self.altura) = (largura, altura);
    }

    /// Sem ajuste nenhum: o quadro original pode ir direto para a saída.
    pub fn neutra(&self) -> bool {
        let (l, a) = self.tamanho();
        let (cl, ca) = (f64::from(COMPOSICAO.0), f64::from(COMPOSICAO.1));
        self.ligada
            && self.opacidade == 100.
            && self.cor == Cor::default()
            && self.mascaras.is_empty()
            && matches!(self.slices.as_slice(), [s]
                if s.entrada.cantos == Forma::retangulo(0., 0., cl, ca).cantos
                    && s.saida.cantos == area_da_composicao(l, a).cantos
                    && s.warp.neutro() && !s.flip_h && !s.flip_v && !s.chave && s.cor == Cor::default())
    }
}

/// "Base N" com o primeiro número ainda livre.
pub fn proximo_nome<'a>(base: &str, usados: impl Iterator<Item = &'a str>) -> String {
    let usados: Vec<&str> = usados.collect();
    (1..)
        .map(|n| format!("{base} {n}"))
        .find(|nome| !usados.contains(&nome.as_str()))
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Avancada {
    pub screens: Vec<Screen>,
}

impl Default for Avancada {
    fn default() -> Self {
        Self {
            screens: vec![Screen::nova("Screen 1".into())],
        }
    }
}

impl Avancada {
    pub fn nova_screen(&mut self) -> Option<usize> {
        if self.screens.len() >= MAX_SCREENS {
            return None;
        }
        let nome = proximo_nome("Screen", self.screens.iter().map(|s| s.nome.as_str()));
        self.screens.push(Screen::nova(nome));
        Some(self.screens.len() - 1)
    }

    /// Um monitor tem uma screen só: a anterior volta a ser Virtual.
    pub fn escolher_monitor(&mut self, screen: usize, monitor: Option<Monitor>) {
        if screen >= self.screens.len() {
            return;
        }
        if monitor.is_some() {
            for s in &mut self.screens {
                if s.monitor == monitor {
                    s.monitor = None;
                }
            }
        }
        let s = &mut self.screens[screen];
        s.monitor = monitor;
        if let Some(m) = monitor {
            s.redimensionar(m.largura, m.altura);
        }
    }

    /// Nomes das screens cujo monitor não está ligado. A escolha é mantida.
    pub fn ausentes(&self, presentes: &[Monitor]) -> Vec<String> {
        self.screens
            .iter()
            .filter(|s| s.monitor.is_some_and(|m| !presentes.contains(&m)))
            .map(|s| s.nome.clone())
            .collect()
    }

    /// Leva uma slice para outra screen ou posição. Uma screen nunca fica sem
    /// slice.
    pub fn mover_slice(&mut self, de: (usize, usize), para: (usize, usize)) -> bool {
        let valida = self
            .screens
            .get(de.0)
            .is_some_and(|s| de.1 < s.slices.len())
            && para.0 < self.screens.len();
        if !valida
            || (de.0 != para.0
                && (self.screens[de.0].slices.len() == 1
                    || self.screens[para.0].slices.len() >= MAX_SLICES))
        {
            return false;
        }
        let mut slice = self.screens[de.0].slices.remove(de.1);
        if de.0 != para.0 {
            let (l0, a0) = self.screens[de.0].tamanho();
            let (l1, a1) = self.screens[para.0].tamanho();
            slice.saida.escalar(l1 / l0, a1 / a0);
        }
        let destino = &mut self.screens[para.0].slices;
        let posicao = para.1.min(destino.len());
        destino.insert(posicao, slice);
        true
    }

    pub fn xml(&self) -> String {
        let mut t = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<OpenLumeScreenSetup version=\"1\">\n",
        );
        let cor = |c: &Cor| {
            format!(
                "brightness=\"{}\" contrast=\"{}\" red=\"{}\" green=\"{}\" blue=\"{}\"",
                c.brilho, c.contraste, c.vermelho, c.verde, c.azul
            )
        };
        let lista = |p: &[Ponto]| {
            p.iter()
                .map(|p| format!("{},{}", p.x, p.y))
                .collect::<Vec<_>>()
                .join(" ")
        };
        for s in &self.screens {
            let _ = write!(
                t,
                "  <Screen name=\"{}\" enabled=\"{}\" folded=\"{}\" width=\"{}\" height=\"{}\" \
                 opacity=\"{}\" {}",
                escapar(&s.nome),
                s.ligada,
                s.recolhida,
                s.largura,
                s.altura,
                s.opacidade,
                cor(&s.cor)
            );
            if let Some(m) = s.monitor {
                let _ = write!(t, " monitor=\"{},{},{},{}\"", m.x, m.y, m.largura, m.altura);
            }
            t.push_str(">\n");
            for f in &s.slices {
                let _ = writeln!(
                    t,
                    "    <Slice name=\"{}\" flipX=\"{}\" flipY=\"{}\" isKey=\"{}\" blackBg=\"{}\" {}>",
                    escapar(&f.nome),
                    f.flip_h,
                    f.flip_v,
                    f.chave,
                    f.fundo_preto,
                    cor(&f.cor)
                );
                for (marca, forma) in [("Input", &f.entrada), ("Output", &f.saida)] {
                    let _ = writeln!(
                        t,
                        "      <{marca} rotation=\"{}\" points=\"{}\"/>",
                        forma.giro,
                        lista(&forma.cantos)
                    );
                }
                // Sem warp nada é gravado: o arquivo continua como o da 0.7.0.
                let w = &f.warp;
                if *w != Warp::default() {
                    let modo = match w.modo {
                        ModoWarp::Linear => "linear",
                        ModoWarp::Bezier => "bezier",
                    };
                    let alcas: Vec<Ponto> = w.alcas.iter().flat_map(|a| [a.h, a.v]).collect();
                    let _ = writeln!(
                        t,
                        "      <Warp mode=\"{modo}\" columns=\"{}\" rows=\"{}\" points=\"{}\" handles=\"{}\"/>",
                        w.colunas,
                        w.linhas,
                        lista(&w.pontos),
                        lista(&alcas)
                    );
                }
                t.push_str("    </Slice>\n");
            }
            for m in &s.mascaras {
                let _ = writeln!(
                    t,
                    "    <Mask name=\"{}\" invert=\"{}\" rotation=\"{}\" points=\"{}\"/>",
                    escapar(&m.nome),
                    m.invertida,
                    m.giro,
                    lista(&m.pontos)
                );
            }
            t.push_str("  </Screen>\n");
        }
        t.push_str("</OpenLumeScreenSetup>\n");
        t
    }

    /// Lê o XML gravado por [`Avancada::xml`]. Qualquer coisa fora do esperado
    /// recusa o arquivo inteiro.
    pub fn de_xml(texto: &str) -> Option<Avancada> {
        if texto.len() > 4_000_000 {
            return None;
        }
        let mut screens: Vec<Screen> = Vec::new();
        let mut slice: Option<(Slice, [bool; 2])> = None;
        let (mut aberta, mut raiz, mut fechada) = (false, false, false);
        for marca in marcas(texto)? {
            match (marca.nome.as_str(), marca.fecha) {
                ("OpenLumeScreenSetup", false) if !raiz => raiz = true,
                ("OpenLumeScreenSetup", true) if raiz && !aberta => fechada = true,
                ("Screen", false) if raiz && !aberta && screens.len() < MAX_SCREENS => {
                    aberta = true;
                    let monitor = match marca.ler("monitor") {
                        None => None,
                        Some(v) => {
                            let n: Vec<i64> = v
                                .split(',')
                                .map(|n| n.parse().ok())
                                .collect::<Option<_>>()?;
                            let [x, y, l, a] = n.try_into().ok()?;
                            Some(Monitor {
                                x: x.try_into().ok()?,
                                y: y.try_into().ok()?,
                                largura: l.try_into().ok()?,
                                altura: a.try_into().ok()?,
                            })
                        }
                    };
                    let lado = |nome| marca.ler(nome)?.parse().ok().filter(|v| LADO.contains(v));
                    screens.push(Screen {
                        nome: marca.ler("name")?.to_string(),
                        ligada: marca.logico("enabled")?,
                        recolhida: marca.logico("folded")?,
                        monitor,
                        largura: lado("width")?,
                        altura: lado("height")?,
                        opacidade: marca.numero("opacity")?.clamp(0., 100.),
                        cor: marca.cor()?,
                        slices: Vec::new(),
                        mascaras: Vec::new(),
                    });
                }
                ("Screen", true) if aberta && slice.is_none() => {
                    aberta = false;
                    if screens.last()?.slices.is_empty() {
                        return None;
                    }
                }
                ("Slice", false) if aberta && slice.is_none() => {
                    let vazia = Forma::retangulo(0., 0., 1., 1.);
                    let nova = Slice {
                        nome: marca.ler("name")?.to_string(),
                        entrada: vazia,
                        saida: vazia,
                        flip_h: marca.logico("flipX")?,
                        flip_v: marca.logico("flipY")?,
                        cor: marca.cor()?,
                        chave: marca.logico("isKey")?,
                        fundo_preto: marca.logico("blackBg")?,
                        warp: Warp::default(),
                    };
                    slice = Some((nova, [false; 2]));
                }
                ("Input" | "Output", false) => {
                    let (s, lidas) = slice.as_mut()?;
                    let forma = Forma {
                        cantos: marca.pontos()?.try_into().ok()?,
                        giro: marca.numero("rotation")?,
                    };
                    if marca.nome == "Input" {
                        (s.entrada, lidas[0]) = (forma, true);
                    } else {
                        (s.saida, lidas[1]) = (forma, true);
                    }
                }
                ("Warp", false) => {
                    let (s, _) = slice.as_mut()?;
                    s.warp = marca.warp()?;
                }
                ("Slice", true) => {
                    let (s, lidas) = slice.take()?;
                    let screen = screens.last_mut()?;
                    if lidas != [true; 2] || screen.slices.len() >= MAX_SLICES {
                        return None;
                    }
                    screen.slices.push(s);
                }
                ("Mask", false) if aberta && slice.is_none() => {
                    let pontos = marca.pontos()?;
                    let screen = screens.last_mut()?;
                    if pontos.len() < 3 || screen.mascaras.len() >= MAX_MASCARAS {
                        return None;
                    }
                    screen.mascaras.push(Mascara {
                        nome: marca.ler("name")?.to_string(),
                        pontos,
                        giro: marca.numero("rotation")?,
                        invertida: marca.logico("invert")?,
                    });
                }
                _ => return None,
            }
        }
        (fechada && !screens.is_empty()).then_some(Avancada { screens })
    }
}

pub(super) fn escapar(texto: &str) -> String {
    texto
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn desescapar(texto: &str) -> String {
    texto
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

pub(super) struct Marca {
    pub(super) nome: String,
    pub(super) fecha: bool,
    atributos: Vec<(String, String)>,
}

impl Marca {
    pub(super) fn ler(&self, nome: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|(n, _)| n == nome)
            .map(|(_, v)| v.as_str())
    }

    pub(super) fn logico(&self, nome: &str) -> Option<bool> {
        self.ler(nome)?.parse().ok()
    }

    fn numero(&self, nome: &str) -> Option<f64> {
        coordenada(self.ler(nome)?)
    }

    fn cor(&self) -> Option<Cor> {
        let valor = |n| Some(self.numero(n)?.clamp(-100., 100.));
        Some(Cor {
            brilho: valor("brightness")?,
            contraste: valor("contrast")?,
            vermelho: valor("red")?,
            verde: valor("green")?,
            azul: valor("blue")?,
        })
    }

    fn warp(&self) -> Option<Warp> {
        let lado = |nome| {
            let n: usize = self.ler(nome)?.parse().ok()?;
            (MIN_GRADE..=MAX_GRADE).contains(&n).then_some(n)
        };
        let modo = match self.ler("mode")? {
            "linear" => ModoWarp::Linear,
            "bezier" => ModoWarp::Bezier,
            _ => return None,
        };
        let (colunas, linhas) = (lado("columns")?, lado("rows")?);
        let pontos = self.pontos()?;
        let alcas = self.lista("handles")?;
        let total = colunas * linhas;
        (pontos.len() == total && alcas.len() == 2 * total).then(|| Warp {
            modo,
            colunas,
            linhas,
            pontos,
            alcas: alcas
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[h, v]| Alcas { h, v })
                .collect(),
        })
    }

    fn pontos(&self) -> Option<Vec<Ponto>> {
        self.lista("points")
    }

    fn lista(&self, nome: &str) -> Option<Vec<Ponto>> {
        let pontos: Vec<Ponto> = self
            .ler(nome)?
            .split_whitespace()
            .take(MAX_PONTOS + 1)
            .map(|p| {
                let (x, y) = p.split_once(',')?;
                Some(ponto(coordenada(x)?, coordenada(y)?))
            })
            .collect::<Option<_>>()?;
        (pontos.len() <= MAX_PONTOS).then_some(pontos)
    }
}

fn coordenada(texto: &str) -> Option<f64> {
    texto.parse::<f64>().ok().filter(|v| v.abs() <= 1e6)
}

/// Separa as marcas. Só entende o que o OpenLume grava: elementos com
/// atributos entre aspas, sem texto solto.
pub(super) fn marcas(texto: &str) -> Option<Vec<Marca>> {
    let mut resto = texto.trim_start_matches('\u{feff}').trim();
    let mut lidas = Vec::new();
    while !resto.is_empty() {
        resto = resto.strip_prefix('<')?;
        if resto.starts_with('?') {
            resto = resto.split_once("?>")?.1.trim_start();
            continue;
        }
        let fecha = resto.starts_with('/');
        resto = resto.strip_prefix('/').unwrap_or(resto);
        let fim = resto.find(|c: char| !c.is_ascii_alphanumeric())?;
        let nome = resto[..fim].to_string();
        resto = resto[fim..].trim_start();
        let mut atributos = Vec::new();
        let sozinha = loop {
            if let Some(depois) = resto.strip_prefix("/>") {
                resto = depois;
                break true;
            }
            if let Some(depois) = resto.strip_prefix('>') {
                resto = depois;
                break false;
            }
            let (chave, depois) = resto.split_once("=\"")?;
            let (valor, depois) = depois.split_once('"')?;
            atributos.push((chave.trim().to_string(), desescapar(valor)));
            resto = depois.trim_start();
        };
        resto = resto.trim_start();
        let abre_e_fecha = sozinha && matches!(nome.as_str(), "Slice" | "Screen");
        if abre_e_fecha {
            return None;
        }
        lidas.push(Marca {
            nome,
            fecha,
            atributos,
        });
        if lidas.len() > 10_000 {
            return None;
        }
    }
    Some(lidas)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn padrao_e_neutro_e_ajustes_deixam_de_ser() {
        let base = Screen::nova("S".into());
        assert!(base.neutra());
        let mut outra = base.clone();
        outra.redimensionar(1280, 720);
        assert!(outra.neutra(), "trocar de resolução continua neutro");
        let mudancas: [fn(&mut Screen); 6] = [
            |s| s.opacidade = 99.,
            |s| s.cor.azul = 1.,
            |s| s.slices[0].flip_h = true,
            |s| s.slices[0].saida.cantos[0].x = 5.,
            |s| s.slices[0].entrada.mover(ponto(1., 0.)),
            |s| {
                s.nova_slice();
            },
        ];
        for mudar in mudancas {
            let mut s = base.clone();
            mudar(&mut s);
            assert!(!s.neutra());
        }
    }

    #[test]
    fn salva_e_carrega() {
        let mut config = Avancada::default();
        config.nova_screen();
        config.escolher_monitor(
            1,
            Some(Monitor {
                x: 1920,
                y: 0,
                largura: 1280,
                altura: 720,
            }),
        );
        let s = &mut config.screens[0];
        s.nome = "Telão <\"A&B\">".into();
        s.nova_slice();
        s.slices[1].saida.cantos[2] = ponto(1500.5, 900.25);
        s.slices[1].entrada.girar_para(0.3);
        s.slices[1].flip_v = true;
        s.slices[1].cor.brilho = -20.;
        s.opacidade = 80.;
        s.mascaras.push(Mascara {
            nome: "Mask 1".into(),
            pontos: FormaPronta::Circulo.pontos(1920., 1080.),
            giro: 0.,
            invertida: true,
        });
        assert_eq!(Avancada::de_xml(&config.xml()), Some(config));
    }

    #[test]
    fn recusa_arquivo_invalido() {
        let bom = Avancada::default().xml();
        for ruim in [
            "",
            "lixo",
            "<OpenLumeScreenSetup version=\"1\"></OpenLumeScreenSetup>",
            &bom[..bom.len() / 2],
            &bom.replace("width=\"1920\"", "width=\"999999\""),
            &bom.replace("points=\"0,0", "points=\"NaN,0"),
        ] {
            assert_eq!(Avancada::de_xml(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn um_monitor_so_tem_uma_screen_e_ausente_mantem_a_escolha() {
        let m = Monitor {
            x: 0,
            y: 0,
            largura: 800,
            altura: 600,
        };
        let mut config = Avancada::default();
        config.nova_screen();
        config.escolher_monitor(0, Some(m));
        config.escolher_monitor(1, Some(m));
        assert_eq!(config.screens[0].monitor, None);
        assert_eq!(config.screens[1].largura, 800);
        assert!(config.screens[1].neutra());
        assert_eq!(config.ausentes(&[]), ["Screen 2"]);
        assert!(config.ausentes(&[m]).is_empty());
        assert_eq!(
            Avancada::de_xml(&config.xml()).unwrap().screens[1].monitor,
            Some(m)
        );
    }

    #[test]
    fn mover_slice_nunca_esvazia_a_screen() {
        let mut config = Avancada::default();
        config.nova_screen();
        assert!(!config.mover_slice((0, 0), (1, 0)));
        config.screens[0].nova_slice();
        assert!(config.mover_slice((0, 1), (1, 0)));
        assert_eq!(config.screens[1].slices.len(), 2);
        assert_eq!(config.screens[1].slices[0].nome, "Slice 2");
    }

    #[test]
    fn modificadores() {
        let mut f = Forma::retangulo(100., 50., 200., 100.);
        modificar(&mut f, Modificador::EspelhoX, (1000., 500.));
        assert_eq!(f.caixa().x, 700.);
        modificar(&mut f, Modificador::CentroY, (1000., 500.));
        assert_eq!(f.caixa().y, 200.);
        modificar(&mut f, Modificador::MetadeDireita, (1000., 500.));
        assert_eq!((f.caixa().x, f.caixa().l, f.caixa().a), (500., 500., 500.));
    }

    #[test]
    fn warp_salva_carrega_e_preset_antigo_abre_sem_warp() {
        let mut config = Avancada::default();
        let antigo = config.xml();
        assert!(!antigo.contains("Warp"));
        let w = &mut config.screens[0].slices[0].warp;
        *w = Warp::reto(ModoWarp::Bezier, 4, 3);
        w.pontos[5] = ponto(0.4, 0.61);
        w.alcas[0].h.y = -0.125;
        assert!(!config.screens[0].neutra());
        let novo = config.xml();
        assert_eq!(Avancada::de_xml(&novo), Some(config));
        assert_eq!(Avancada::de_xml(&antigo), Some(Avancada::default()));
        for ruim in [
            novo.replace("columns=\"4\"", "columns=\"5\""),
            novo.replace("mode=\"bezier\"", "mode=\"x\""),
        ] {
            assert_eq!(Avancada::de_xml(&ruim), None);
        }
    }
}
