//! A grade de clipes: 3 camadas por 8 colunas. A camada 0 é a de baixo.

use std::path::PathBuf;

pub const CAMADAS: usize = 3;
pub const COLUNAS: usize = 8;

/// Posição na grade: (camada, coluna).
pub type Celula = (usize, usize);

#[derive(Debug, Clone)]
pub struct Grade<T> {
    celulas: [[Option<T>; COLUNAS]; CAMADAS],
}

impl<T> Default for Grade<T> {
    fn default() -> Self {
        Self {
            celulas: std::array::from_fn(|_| std::array::from_fn(|_| None)),
        }
    }
}

impl<T> Grade<T> {
    pub fn ver(&self, (camada, coluna): Celula) -> Option<&T> {
        self.celulas[camada][coluna].as_ref()
    }

    pub fn ver_mut(&mut self, (camada, coluna): Celula) -> Option<&mut T> {
        self.celulas[camada][coluna].as_mut()
    }

    pub fn trocar(&mut self, (camada, coluna): Celula, clipe: Option<T>) -> Option<T> {
        std::mem::replace(&mut self.celulas[camada][coluna], clipe)
    }

    /// Primeira célula vazia, começando pela camada de baixo.
    pub fn vazia(&self) -> Option<Celula> {
        (0..CAMADAS)
            .flat_map(|l| (0..COLUNAS).map(move |c| (l, c)))
            .find(|&c| self.ver(c).is_none())
    }

    /// Clipe que uma coluna põe no ar: com um vídeo ativo, o da camada mais alta.
    pub fn da_coluna(&self, coluna: usize) -> Option<Celula> {
        (0..CAMADAS)
            .rev()
            .map(|camada| (camada, coluna))
            .find(|&c| self.ver(c).is_some())
    }
}

/// Extensões que o painel Files mostra.
pub fn parece_video(caminho: &std::path::Path) -> bool {
    const EXTENSOES: [&str; 10] = [
        "mp4", "mov", "m4v", "webm", "mkv", "avi", "mpg", "mpeg", "wmv", "ts",
    ];
    caminho
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSOES.iter().any(|v| e.eq_ignore_ascii_case(v)))
}

/// Pastas e vídeos de uma pasta, pastas primeiro, sem arquivos ocultos.
pub fn listar_pasta(pasta: &std::path::Path) -> Vec<(PathBuf, bool)> {
    let Ok(itens) = std::fs::read_dir(pasta) else {
        return Vec::new();
    };
    let mut lista: Vec<(PathBuf, bool)> = itens
        .flatten()
        .filter(|i| !i.file_name().to_string_lossy().starts_with('.'))
        .map(|i| {
            let caminho = i.path();
            let pasta = caminho.is_dir();
            (caminho, pasta)
        })
        .filter(|(c, pasta)| *pasta || parece_video(c))
        .collect();
    lista.sort_by_cached_key(|(c, pasta)| (!pasta, c.to_string_lossy().to_lowercase()));
    lista
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn coluna_dispara_a_camada_mais_alta() {
        let mut grade = Grade::default();
        assert_eq!(grade.da_coluna(1), None);
        grade.trocar((0, 1), Some('a'));
        grade.trocar((2, 1), Some('b'));
        assert_eq!(grade.da_coluna(1), Some((2, 1)));
    }

    #[test]
    fn preenche_a_camada_de_baixo_primeiro() {
        let mut grade = Grade::default();
        assert_eq!(grade.vazia(), Some((0, 0)));
        grade.trocar((0, 0), Some('a'));
        assert_eq!(grade.vazia(), Some((0, 1)));
    }

    #[test]
    fn reconhece_videos() {
        assert!(parece_video(std::path::Path::new("a.MP4")));
        assert!(!parece_video(std::path::Path::new("a.txt")));
    }
}
