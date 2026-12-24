//! Troca de coluna: as camadas com espaço vazio só saem do ar quando o primeiro
//! clipe novo da coluna chega, para a saída não ficar preta enquanto ele abre.

use super::composicao::{CAMADAS, Celula};

/// O último disparo de coluna ainda sem nenhum quadro.
#[derive(Debug, Default)]
pub struct TrocaDeColuna {
    /// Camadas a tirar do ar quando o primeiro clipe chegar.
    limpar: [bool; CAMADAS],
    /// Camadas cujo clipe da coluna ainda está abrindo.
    esperando: [bool; CAMADAS],
}

impl TrocaDeColuna {
    /// Uma coluna foi disparada (`alvos`: célula e se há clipe nela); vale no
    /// lugar da anterior. Devolve as camadas a tirar do ar já: só quando a
    /// coluna não tem clipe nenhum a esperar.
    pub fn disparar(&mut self, alvos: &[(Celula, bool)]) -> Vec<usize> {
        *self = Self::default();
        for &((camada, _), tem_clipe) in alvos {
            self.esperando[camada] = tem_clipe;
            self.limpar[camada] = !tem_clipe;
        }
        if self.esperando.contains(&true) {
            return Vec::new();
        }
        self.executar()
    }

    /// A camada saiu da troca: recebeu outro disparo, foi tirada do ar ou o
    /// clipe dela não abriu. Se nenhum clipe mais vier, nada é limpo.
    pub fn largar(&mut self, camada: usize) {
        self.esperando[camada] = false;
        self.limpar[camada] = false;
    }

    /// O primeiro quadro de um clipe disparado chegou. Devolve as camadas a
    /// tirar do ar junto com a entrada dele.
    pub fn entrou(&mut self, camada: usize) -> Vec<usize> {
        if !self.esperando[camada] {
            return Vec::new();
        }
        self.executar()
    }

    fn executar(&mut self) -> Vec<usize> {
        let troca = std::mem::take(self);
        (0..CAMADAS).filter(|&c| troca.limpar[c]).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Coluna com clipe só nas camadas dadas.
    fn coluna(com_clipe: &[usize]) -> [(Celula, bool); CAMADAS] {
        std::array::from_fn(|c| ((c, 0), com_clipe.contains(&c)))
    }

    #[test]
    fn so_limpa_quando_o_clipe_novo_chega() {
        let mut troca = TrocaDeColuna::default();
        assert!(troca.disparar(&coluna(&[2])).is_empty());
        assert_eq!(troca.entrou(2), [0, 1]);
        assert!(troca.entrou(2).is_empty());
    }

    #[test]
    fn coluna_vazia_limpa_na_hora() {
        let mut troca = TrocaDeColuna::default();
        assert_eq!(troca.disparar(&coluna(&[])), [0, 1, 2]);
    }

    #[test]
    fn disparos_em_sequencia_valem_pelo_ultimo() {
        let mut troca = TrocaDeColuna::default();
        troca.disparar(&coluna(&[0]));
        troca.disparar(&coluna(&[1]));
        // O clipe da primeira coluna não vem mais; se viesse, não limpava.
        assert!(troca.entrou(0).is_empty());
        assert_eq!(troca.entrou(1), [0, 2]);
        troca.disparar(&coluna(&[0]));
        assert_eq!(troca.disparar(&coluna(&[])), [0, 1, 2]);
        assert!(troca.entrou(0).is_empty());
    }

    #[test]
    fn x_da_composicao_antes_do_quadro_cancela_tudo() {
        let mut troca = TrocaDeColuna::default();
        troca.disparar(&coluna(&[2]));
        for camada in 0..CAMADAS {
            troca.largar(camada);
        }
        assert!(troca.entrou(2).is_empty());
    }

    #[test]
    fn camada_mexida_depois_nao_e_limpa_pela_coluna() {
        let mut troca = TrocaDeColuna::default();
        troca.disparar(&coluna(&[2]));
        troca.largar(0);
        assert_eq!(troca.entrou(2), [1]);
    }

    #[test]
    fn sem_clipe_novo_nada_e_limpo() {
        let mut troca = TrocaDeColuna::default();
        // O único clipe não abre.
        troca.disparar(&coluna(&[2]));
        troca.largar(2);
        assert!((0..CAMADAS).all(|c| troca.entrou(c).is_empty()));
        // Um falha e o outro chega: a troca acontece.
        troca.disparar(&coluna(&[1, 2]));
        troca.largar(1);
        assert_eq!(troca.entrou(2), [0]);
    }
}
