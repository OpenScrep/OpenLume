//! A composição salva: a grade (caminho, nome e repetição de cada clipe) e os
//! ajustes das camadas. O preset do Advanced Output é um arquivo à parte.

use std::fmt::Write as _;
use std::path::PathBuf;

use super::avancada::{Marca, escapar, marcas};
use super::composicao::{CAMADAS, COLUNAS, Celula};
use super::mistura::Mescla;

pub const EXTENSAO: &str = "olcomp";

#[derive(Debug, Clone, PartialEq)]
pub struct ClipeSalvo {
    pub caminho: PathBuf,
    pub nome: String,
    pub repetir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camada {
    pub opacidade: f32,
    pub oculta: bool,
    pub mescla: Mescla,
    pub solo: bool,
    /// Ignore Column Trigger.
    pub ignora_coluna: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Projeto {
    pub opacidade: f32,
    pub camadas: [Camada; CAMADAS],
    /// Na ordem das camadas e colunas.
    pub clipes: Vec<(Celula, ClipeSalvo)>,
}

impl Default for Projeto {
    fn default() -> Self {
        Self {
            opacidade: 1.,
            camadas: [Camada {
                opacidade: 1.,
                oculta: false,
                mescla: Mescla::Add,
                solo: false,
                ignora_coluna: false,
            }; CAMADAS],
            clipes: Vec::new(),
        }
    }
}

pub fn e_composicao(caminho: &std::path::Path) -> bool {
    caminho
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSAO))
}

impl Projeto {
    /// Falso se algum caminho não pode ser escrito sem se corromper.
    pub fn gravavel(&self) -> bool {
        self.clipes.iter().all(|(_, c)| {
            c.caminho
                .to_str()
                .is_some_and(|t| !t.chars().any(char::is_control))
        })
    }

    pub fn xml(&self) -> String {
        let mut t = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <OpenLumeComposition version=\"1\" opacity=\"{}\">\n",
            self.opacidade
        );
        for (i, c) in self.camadas.iter().enumerate() {
            let _ = writeln!(
                t,
                "  <Layer index=\"{}\" opacity=\"{}\" hidden=\"{}\" blend=\"{}\" solo=\"{}\" ignore_column=\"{}\"/>",
                i + 1,
                c.opacidade,
                c.oculta,
                c.mescla.nome(),
                c.solo,
                c.ignora_coluna
            );
        }
        for ((camada, coluna), c) in &self.clipes {
            let _ = writeln!(
                t,
                "  <Clip layer=\"{}\" column=\"{}\" name=\"{}\" path=\"{}\" loop=\"{}\"/>",
                camada + 1,
                coluna + 1,
                escapar(&c.nome),
                escapar(&c.caminho.to_string_lossy()),
                c.repetir
            );
        }
        t.push_str("</OpenLumeComposition>\n");
        t
    }

    /// Qualquer coisa fora do esperado recusa o arquivo inteiro.
    pub fn de_xml(texto: &str) -> Option<Self> {
        if texto.len() > 1_000_000 {
            return None;
        }
        let opacidade = |m: &Marca| {
            m.ler("opacity")?
                .parse::<f32>()
                .ok()
                .filter(|v| (0. ..=1.).contains(v))
        };
        let indice = |m: &Marca, nome, total: usize| {
            let n: usize = m.ler(nome)?.parse().ok()?;
            (1..=total).contains(&n).then(|| n - 1)
        };
        let mut projeto = Self::default();
        let (mut raiz, mut fechada) = (false, false);
        for marca in marcas(texto)? {
            if fechada {
                return None;
            }
            match (marca.nome.as_str(), marca.fecha) {
                ("OpenLumeComposition", false) if !raiz && marca.ler("version") == Some("1") => {
                    raiz = true;
                    projeto.opacidade = opacidade(&marca)?;
                }
                ("OpenLumeComposition", true) if raiz => fechada = true,
                ("Layer", false) if raiz => {
                    projeto.camadas[indice(&marca, "index", CAMADAS)?] = Camada {
                        opacidade: opacidade(&marca)?,
                        oculta: marca.logico("hidden")?,
                        // Arquivos da 0.5.0 não têm estes três: valem os padrões.
                        mescla: match marca.ler("blend") {
                            Some(nome) => Mescla::de_nome(nome)?,
                            None => Mescla::Add,
                        },
                        solo: match marca.ler("solo") {
                            Some(_) => marca.logico("solo")?,
                            None => false,
                        },
                        ignora_coluna: match marca.ler("ignore_column") {
                            Some(_) => marca.logico("ignore_column")?,
                            None => false,
                        },
                    };
                }
                ("Clip", false) if raiz => {
                    let celula = (
                        indice(&marca, "layer", CAMADAS)?,
                        indice(&marca, "column", COLUNAS)?,
                    );
                    let caminho = marca.ler("path").filter(|p| !p.is_empty())?;
                    if projeto.clipes.iter().any(|(c, _)| *c == celula) {
                        return None;
                    }
                    projeto.clipes.push((
                        celula,
                        ClipeSalvo {
                            caminho: caminho.into(),
                            nome: marca.ler("name")?.to_string(),
                            repetir: marca.logico("loop")?,
                        },
                    ));
                }
                _ => return None,
            }
        }
        projeto.clipes.sort_by_key(|(c, _)| *c);
        fechada.then_some(projeto)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> Projeto {
        let mut p = Projeto {
            opacidade: 0.75,
            ..Projeto::default()
        };
        p.camadas[2] = Camada {
            opacidade: 0.33,
            oculta: true,
            mescla: Mescla::Multiply,
            solo: true,
            ignora_coluna: true,
        };
        p.clipes = vec![
            (
                (0, 0),
                ClipeSalvo {
                    caminho: "/v/a b & \"c\" <d>.mp4".into(),
                    nome: "Abertura &lt; 2".into(),
                    repetir: false,
                },
            ),
            (
                (2, 7),
                ClipeSalvo {
                    caminho: "C:\\vídeos\\ç.mov".into(),
                    nome: "fim".into(),
                    repetir: true,
                },
            ),
        ];
        p
    }

    #[test]
    fn salva_e_abre_igual() {
        let p = exemplo();
        assert!(p.gravavel());
        assert_eq!(Projeto::de_xml(&p.xml()), Some(p));
        assert_eq!(
            Projeto::de_xml(&Projeto::default().xml()),
            Some(Projeto::default())
        );
    }

    #[test]
    fn abre_arquivo_da_0_5_0() {
        let antigo = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
            <OpenLumeComposition version=\"1\" opacity=\"0.5\">\n\
            <Layer index=\"1\" opacity=\"0.8\" hidden=\"true\"/>\n\
            <Clip layer=\"1\" column=\"2\" name=\"a\" path=\"/v/a.mp4\" loop=\"true\"/>\n\
            </OpenLumeComposition>\n";
        let p = Projeto::de_xml(antigo).unwrap();
        assert_eq!(p.camadas[0].mescla, Mescla::Add);
        assert!(p.camadas[0].oculta && !p.camadas[0].solo);
        assert!(!p.camadas[0].ignora_coluna);
        assert_eq!(p.clipes.len(), 1);
    }

    #[test]
    fn recusa_arquivo_invalido() {
        let bom = exemplo().xml();
        let cortado = &bom[..bom.len() - 30];
        let celula_repetida = bom.replace("layer=\"3\" column=\"8\"", "layer=\"1\" column=\"1\"");
        let fora_da_grade = bom.replace("column=\"8\"", "column=\"9\"");
        let opacidade = bom.replace("opacity=\"0.75\"", "opacity=\"NaN\"");
        let versao = bom.replace("version=\"1\" opacity", "version=\"2\" opacity");
        let mescla = bom.replace("blend=\"Multiply\"", "blend=\"Outro\"");
        for ruim in [
            &mescla,
            "",
            "lixo",
            "<OpenLumeScreenSetup version=\"1\">",
            cortado,
            &celula_repetida,
            &fora_da_grade,
            &opacidade,
            &versao,
        ] {
            assert_eq!(Projeto::de_xml(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn caminho_com_quebra_de_linha_nao_e_gravavel() {
        let mut p = exemplo();
        p.clipes[0].1.caminho = "a\nb.mp4".into();
        assert!(!p.gravavel());
    }
}
