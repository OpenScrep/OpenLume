//! Decks: páginas de clipes. Cada um tem a sua grade; o `id` não se repete, e é
//! por ele que o que está no ar ou sendo examinado continua achando o deck.

use super::composicao::Grade;

/// Limite de decks de uma composição.
pub const MAXIMO: usize = 32;
/// Quantos decks uma composição nova tem.
pub const PADRAO: usize = 3;

pub fn nome_padrao(numero: usize) -> String {
    format!("Deck {numero}")
}

#[derive(Debug)]
pub struct Deck<T> {
    pub id: u64,
    pub nome: String,
    pub grade: Grade<T>,
}

#[derive(Debug)]
pub struct Decks<T> {
    /// Nunca vazia.
    lista: Vec<Deck<T>>,
    atual: usize,
    ultimo_id: u64,
}

impl<T> Default for Decks<T> {
    fn default() -> Self {
        let mut decks = Self {
            lista: Vec::new(),
            atual: 0,
            ultimo_id: 0,
        };
        decks.substituir((1..=PADRAO).map(|n| (nome_padrao(n), Grade::default())));
        decks
    }
}

impl<T> Decks<T> {
    /// Troca todos os decks e mostra o primeiro. Os `id` antigos não voltam.
    pub fn substituir(
        &mut self,
        novos: impl IntoIterator<Item = (String, Grade<T>)>,
    ) -> Vec<Deck<T>> {
        let antigos = std::mem::take(&mut self.lista);
        for (nome, grade) in novos {
            self.ultimo_id += 1;
            self.lista.push(Deck {
                id: self.ultimo_id,
                nome,
                grade,
            });
        }
        if self.lista.is_empty() {
            self.ultimo_id += 1;
            self.lista.push(Deck {
                id: self.ultimo_id,
                nome: nome_padrao(1),
                grade: Grade::default(),
            });
        }
        self.atual = 0;
        antigos
    }

    pub fn lista(&self) -> &[Deck<T>] {
        &self.lista
    }

    pub fn atual(&self) -> &Deck<T> {
        &self.lista[self.atual]
    }

    pub fn grade(&self) -> &Grade<T> {
        &self.lista[self.atual].grade
    }

    pub fn grade_mut(&mut self) -> &mut Grade<T> {
        &mut self.lista[self.atual].grade
    }

    pub fn ver(&self, id: u64) -> Option<&Deck<T>> {
        self.lista.iter().find(|d| d.id == id)
    }

    pub fn ver_mut(&mut self, id: u64) -> Option<&mut Deck<T>> {
        self.lista.iter_mut().find(|d| d.id == id)
    }

    fn posicao(&self, id: u64) -> Option<usize> {
        self.lista.iter().position(|d| d.id == id)
    }

    /// Falso se o deck não existe.
    pub fn mostrar(&mut self, id: u64) -> bool {
        let posicao = self.posicao(id);
        self.atual = posicao.unwrap_or(self.atual);
        posicao.is_some()
    }

    pub fn cheio(&self) -> bool {
        self.lista.len() >= MAXIMO
    }

    /// Deck vazio no fim da lista, já mostrado.
    pub fn novo(&mut self) -> Option<u64> {
        if self.cheio() {
            return None;
        }
        let mut numero = 1;
        while self.lista.iter().any(|d| d.nome == nome_padrao(numero)) {
            numero += 1;
        }
        self.ultimo_id += 1;
        self.lista.push(Deck {
            id: self.ultimo_id,
            nome: nome_padrao(numero),
            grade: Grade::default(),
        });
        self.atual = self.lista.len() - 1;
        Some(self.ultimo_id)
    }

    /// Cópia do deck atual, logo depois dele, já mostrada.
    pub fn duplicar(&mut self, nome: String) -> Option<u64>
    where
        T: Clone,
    {
        if self.cheio() {
            return None;
        }
        let grade = self.grade().clone();
        self.ultimo_id += 1;
        self.atual += 1;
        self.lista.insert(
            self.atual,
            Deck {
                id: self.ultimo_id,
                nome,
                grade,
            },
        );
        Some(self.ultimo_id)
    }

    /// O último deck não sai. Se era o mostrado, entra o que ficou no lugar.
    pub fn remover(&mut self, id: u64) -> Option<Deck<T>> {
        if self.lista.len() == 1 {
            return None;
        }
        let posicao = self.posicao(id)?;
        let removido = self.lista.remove(posicao);
        if self.atual > posicao || self.atual == self.lista.len() {
            self.atual -= 1;
        }
        Some(removido)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(d: &Decks<u8>) -> Vec<&str> {
        d.lista().iter().map(|d| d.nome.as_str()).collect()
    }

    #[test]
    fn novo_duplicar_e_remover() {
        let mut d = Decks::<u8>::default();
        assert_eq!(nomes(&d), ["Deck 1", "Deck 2", "Deck 3"]);
        d.grade_mut().trocar((0, 0), Some(7));
        let copia = d.duplicar("Deck 1 (cópia)".into()).unwrap();
        assert_eq!(d.atual().id, copia);
        assert_eq!(nomes(&d), ["Deck 1", "Deck 1 (cópia)", "Deck 2", "Deck 3"]);
        // A cópia é independente.
        d.grade_mut().trocar((0, 0), Some(9));
        assert_eq!(d.lista()[0].grade.ver((0, 0)), Some(&7));

        d.novo().unwrap();
        assert_eq!(d.atual().nome, "Deck 4");
        // Remover o último mostra o anterior.
        d.remover(d.atual().id).unwrap();
        assert_eq!(d.atual().nome, "Deck 3");
        // Remover um anterior não muda o que se vê.
        d.remover(copia).unwrap();
        assert_eq!(d.atual().nome, "Deck 3");
    }

    #[test]
    fn o_ultimo_deck_nao_sai_e_ha_um_limite() {
        let mut d = Decks::<u8>::default();
        while d.lista().len() > 1 {
            assert!(d.remover(d.atual().id).is_some());
        }
        assert!(d.remover(d.atual().id).is_none());
        while d.novo().is_some() {}
        assert_eq!(d.lista().len(), MAXIMO);
        assert!(d.duplicar("x".into()).is_none());
    }

    #[test]
    fn id_de_deck_removido_nao_volta() {
        let mut d = Decks::<u8>::default();
        let id = d.novo().unwrap();
        d.remover(id).unwrap();
        assert_ne!(d.novo().unwrap(), id);
        assert!(!d.mostrar(id));
        d.substituir([("a".to_string(), Grade::default())]);
        assert!(d.ver(id).is_none() && d.atual().id > id);
    }
}
