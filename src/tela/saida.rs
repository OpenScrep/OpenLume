//! Janela de saída: só a imagem sobre fundo preto.

use std::sync::Arc;

use gpui_kit::{
    Context, IntoElement, ObjectFit, ParentElement as _, Render, RenderImage, Styled as _,
    StyledImage as _, Window, div, img, px, rgb, size,
};

use crate::motor::avancada::area_da_composicao;
use crate::motor::reproducao::Contador;

/// O que uma janela está mostrando agora.
#[derive(Clone, Default)]
pub struct Quadro {
    pub imagem: Option<Arc<RenderImage>>,
    pub numero: u64,
    pub opacidade: f32,
    /// A imagem é o quadro do vídeo, ainda por enquadrar na composição; a
    /// mapeada já vem do tamanho da screen.
    pub composicao: bool,
}

pub struct Saida {
    pub quadro: Quadro,
    /// Um por camada que aparece no quadro.
    pub contadores: Vec<Contador>,
}

impl Render for Saida {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.quadro.imagem.is_some() {
            for contador in &self.contadores {
                contador.desenhou(self.quadro.numero);
            }
        }
        // O tamanho é calculado aqui: com `size_full` a imagem seguia só a
        // largura e era cortada quando a proporção diferia da tela.
        let mut area = window.viewport_size();
        if self.quadro.composicao {
            let caixa =
                area_da_composicao(f32::from(area.width).into(), f32::from(area.height).into())
                    .caixa();
            area = size(px(caixa.l as f32), px(caixa.a as f32));
        }
        let opacidade = self.quadro.opacidade;
        let imagem = self.quadro.imagem.clone().map(|imagem| {
            let tamanho = imagem.size(0);
            let (largura, altura) = (tamanho.width.0 as f32, tamanho.height.0 as f32);
            let escala = (f32::from(area.width) / largura).min(f32::from(area.height) / altura);
            img(imagem)
                .w(px(largura * escala))
                .h(px(altura * escala))
                .flex_none()
                .object_fit(ObjectFit::Fill)
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(rgb(0x000000))
            .child(div().opacity(opacidade).children(imagem))
    }
}
