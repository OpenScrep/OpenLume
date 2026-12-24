//! Idioma e tamanho dos painéis, lembrados entre execuções.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Última composição aberta ou salva, reaberta ao iniciar.
    pub composicao: Option<PathBuf>,
    pub ingles: bool,
    /// Larguras de H, I, J e K em fração da janela.
    pub larguras: [f32; 4],
    /// Altura da grade em fração da área redimensionável.
    pub grade: f32,
}

impl Default for Config {
    fn default() -> Self {
        let ingles = std::env::var("LANG").is_ok_and(|l| l.starts_with("en"));
        Self {
            ingles,
            larguras: [0.25, 0.25, 0.33, 0.17],
            grade: 0.36,
            composicao: None,
        }
    }
}

fn arquivo() -> Option<PathBuf> {
    Some(pasta_do_programa()?.join("config.txt"))
}

/// Onde ficam as preferências e a última configuração do Advanced Output.
pub fn pasta_do_programa() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    Some(base?.join("openlume"))
}

/// `Documentos/OpenLume`.
fn pasta_de_documentos() -> Option<PathBuf> {
    let casa = PathBuf::from(std::env::var_os(if cfg!(windows) {
        "USERPROFILE"
    } else {
        "HOME"
    })?);
    let documentos = documentos_do_sistema(&casa).unwrap_or_else(|| {
        let em_portugues = casa.join("Documentos");
        if em_portugues.is_dir() {
            em_portugues
        } else {
            casa.join("Documents")
        }
    });
    Some(documentos.join("OpenLume"))
}

/// `Documentos/OpenLume/presets/screensetup`, como no Resolume.
pub fn pasta_de_presets() -> Option<PathBuf> {
    Some(pasta_de_documentos()?.join("presets/screensetup"))
}

pub fn pasta_de_composicoes() -> Option<PathBuf> {
    Some(pasta_de_documentos()?.join("compositions"))
}

/// No Linux, a pasta de documentos que o ambiente de trabalho configurou.
fn documentos_do_sistema(casa: &std::path::Path) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| casa.join(".config"));
    let texto = std::fs::read_to_string(base.join("user-dirs.dirs")).ok()?;
    let valor = texto
        .lines()
        .find_map(|l| l.trim().strip_prefix("XDG_DOCUMENTS_DIR="))?
        .trim_matches('"');
    let caminho = match valor.strip_prefix("$HOME/") {
        Some(resto) if !resto.is_empty() => casa.join(resto),
        _ => PathBuf::from(valor),
    };
    (caminho.is_absolute() && caminho != casa).then_some(caminho)
}

impl Config {
    fn interpretar(texto: &str) -> Self {
        let mut config = Self::default();
        let fracao = |v: &str| v.parse::<f32>().ok().filter(|f| (0.05..=0.9).contains(f));
        for (chave, valor) in texto.lines().filter_map(|l| l.split_once('=')) {
            match chave {
                "composicao" if !valor.is_empty() => config.composicao = Some(valor.into()),
                "idioma" => config.ingles = valor == "en",
                "grade" => config.grade = fracao(valor).unwrap_or(config.grade),
                "larguras" => {
                    let lidas: Vec<f32> = valor.split(',').filter_map(fracao).collect();
                    if let Ok(lidas) = lidas.try_into() {
                        config.larguras = lidas;
                    }
                }
                _ => {}
            }
        }
        config
    }

    fn texto(&self) -> String {
        let [h, i, j, k] = self.larguras;
        let composicao = self
            .composicao
            .as_deref()
            .and_then(std::path::Path::to_str)
            .filter(|c| !c.contains(['\n', '\r']))
            .unwrap_or_default();
        format!(
            "idioma={}\ngrade={:.4}\nlarguras={h:.4},{i:.4},{j:.4},{k:.4}\ncomposicao={composicao}\n",
            if self.ingles { "en" } else { "pt" },
            self.grade
        )
    }

    pub fn ler() -> Self {
        arquivo()
            .and_then(|a| std::fs::read_to_string(a).ok())
            .map_or_else(Self::default, |t| Self::interpretar(&t))
    }

    /// Falha ao gravar não interrompe o show: só se perde a preferência.
    pub fn gravar(&self) {
        let Some(arquivo) = arquivo() else {
            return;
        };
        if let Some(pasta) = arquivo.parent() {
            let _ = std::fs::create_dir_all(pasta);
        }
        let _ = gravar(&arquivo, &self.texto());
    }
}

/// Grava num arquivo ao lado e troca de nome: uma queda no meio deixa o
/// anterior inteiro.
pub fn gravar(destino: &std::path::Path, texto: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut nome = destino.as_os_str().to_owned();
    nome.push(".tmp");
    let provisorio = std::path::PathBuf::from(nome);
    let mut arquivo = std::fs::File::create(&provisorio)?;
    arquivo.write_all(texto.as_bytes())?;
    arquivo.sync_all()?;
    drop(arquivo);
    std::fs::rename(&provisorio, destino)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn grava_e_le() {
        let config = Config {
            ingles: true,
            larguras: [0.2, 0.3, 0.3, 0.2],
            grade: 0.4,
            composicao: Some("/a/b=c d.olcomp".into()),
        };
        assert_eq!(Config::interpretar(&config.texto()), config);
    }
}
