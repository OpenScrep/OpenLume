//! Idioma e tamanho dos painéis, lembrados entre execuções.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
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
        }
    }
}

fn arquivo() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    Some(base?.join("openlume").join("config.txt"))
}

impl Config {
    fn interpretar(texto: &str) -> Self {
        let mut config = Self::default();
        let fracao = |v: &str| v.parse::<f32>().ok().filter(|f| (0.05..=0.9).contains(f));
        for (chave, valor) in texto.lines().filter_map(|l| l.split_once('=')) {
            match chave {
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
        format!(
            "idioma={}\ngrade={:.4}\nlarguras={h:.4},{i:.4},{j:.4},{k:.4}\n",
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
        let _ = std::fs::write(arquivo, self.texto());
    }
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
        };
        assert_eq!(Config::interpretar(&config.texto()), config);
    }
}
