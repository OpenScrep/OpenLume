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

    /// Células ocupadas, na ordem das camadas e colunas.
    pub fn ocupadas(&self) -> impl Iterator<Item = (Celula, &T)> {
        (0..CAMADAS)
            .flat_map(|l| (0..COLUNAS).map(move |c| (l, c)))
            .filter_map(|c| Some((c, self.ver(c)?)))
    }

    /// Arrastar o nome de um clipe: move para a célula vazia, troca de lugar
    /// com o clipe da ocupada ou, com `copiar`, deixa uma cópia na vazia.
    pub fn arrastar(&mut self, de: Celula, para: Celula, copiar: bool) -> Arraste
    where
        T: Clone,
    {
        if de == para || self.ver(de).is_none() {
            return Arraste::Nada;
        }
        let ocupada = self.ver(para).is_some();
        if copiar {
            if ocupada {
                return Arraste::Recusado;
            }
            let copia = self.ver(de).cloned();
            self.trocar(para, copia);
            return Arraste::Copiado;
        }
        let origem = self.trocar(de, None);
        let destino = self.trocar(para, origem);
        self.trocar(de, destino);
        if ocupada {
            Arraste::Trocados
        } else {
            Arraste::Movido
        }
    }

    /// Primeira célula vazia, começando pela camada de baixo.
    pub fn vazia(&self) -> Option<Celula> {
        (0..CAMADAS)
            .flat_map(|l| (0..COLUNAS).map(move |c| (l, c)))
            .find(|&c| self.ver(c).is_none())
    }

    /// O que o disparo de uma coluna alcança, de baixo para cima: a célula de
    /// cada camada e se há clipe nela (sem clipe, a camada sai do ar). Camada
    /// que ignora colunas fica de fora.
    pub fn coluna(&self, coluna: usize, ignoram: &[bool; CAMADAS]) -> Vec<(Celula, bool)> {
        (0..CAMADAS)
            .filter(|&camada| !ignoram[camada])
            .map(|camada| ((camada, coluna), self.ver((camada, coluna)).is_some()))
            .collect()
    }
}

/// O que o arraste de um clipe fez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arraste {
    Nada,
    Movido,
    Trocados,
    Copiado,
    /// Cópia sobre uma célula ocupada: nada muda.
    Recusado,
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
    // No Windows, o caminho vazio é a lista de unidades.
    #[cfg(windows)]
    if pasta.as_os_str().is_empty() {
        return unidades(unsafe { GetLogicalDrives() })
            .into_iter()
            .map(|u| (u, true))
            .collect();
    }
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

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    /// Um bit por unidade presente (A = 0). Não acessa os discos.
    fn GetLogicalDrives() -> u32;
}

#[cfg(any(windows, test))]
fn unidades(mascara: u32) -> Vec<PathBuf> {
    (b'A'..=b'Z')
        .enumerate()
        .filter(|(i, _)| mascara & (1 << i) != 0)
        .map(|(_, letra)| PathBuf::from(format!("{}:\\", letra as char)))
        .collect()
}

/// Para onde o botão "subir pasta" leva. No Windows, acima da raiz de uma
/// unidade fica a lista de unidades (caminho vazio).
pub fn pasta_acima(pasta: &std::path::Path) -> Option<PathBuf> {
    match pasta.parent() {
        Some(acima) => Some(acima.to_path_buf()),
        None => (cfg!(windows) && !pasta.as_os_str().is_empty()).then(PathBuf::new),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arrastar_move_troca_ou_copia() {
        let mut g = Grade::<u8>::default();
        g.trocar((0, 0), Some(1));
        g.trocar((1, 2), Some(2));
        assert_eq!(g.arrastar((0, 0), (0, 0), false), Arraste::Nada);
        assert_eq!(g.arrastar((2, 0), (0, 1), false), Arraste::Nada);
        assert_eq!(g.arrastar((0, 0), (0, 5), false), Arraste::Movido);
        assert_eq!(g.arrastar((0, 5), (1, 2), false), Arraste::Trocados);
        assert_eq!((g.ver((0, 5)), g.ver((1, 2))), (Some(&2), Some(&1)));
        assert_eq!(g.arrastar((0, 5), (1, 2), true), Arraste::Recusado);
        assert_eq!(g.arrastar((0, 5), (2, 7), true), Arraste::Copiado);
        assert_eq!((g.ver((0, 5)), g.ver((2, 7))), (Some(&2), Some(&2)));
        assert_eq!(g.ocupadas().count(), 3);
    }

    #[test]
    fn lista_as_unidades_presentes() {
        assert_eq!(
            unidades(0b1100),
            [PathBuf::from("C:\\"), PathBuf::from("D:\\")]
        );
    }

    #[test]
    fn coluna_dispara_os_clipes_e_limpa_os_vazios() {
        let mut grade = Grade::default();
        grade.trocar((2, 1), Some('b'));
        grade.trocar((0, 1), Some('a'));
        assert_eq!(
            grade.coluna(1, &[false; CAMADAS]),
            [((0, 1), true), ((1, 1), false), ((2, 1), true)]
        );
    }

    #[test]
    fn camada_que_ignora_coluna_fica_de_fora() {
        let mut grade = Grade::default();
        grade.trocar((0, 1), Some('a'));
        assert_eq!(grade.coluna(1, &[true, false, true]), [((1, 1), false)]);
        assert!(grade.coluna(1, &[true; CAMADAS]).is_empty());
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
