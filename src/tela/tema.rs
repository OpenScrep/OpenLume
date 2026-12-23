//! Cores próprias do OpenLume (seção 4 da especificação).

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, rgb};

pub const FUNDO: u32 = 0x100F14;
pub const PAINEL: u32 = 0x1B1A21;
pub const CONTROLE: u32 = 0x282631;
pub const TEXTO: u32 = 0xEDEBF2;
pub const SECUNDARIO: u32 = 0xABA7B8;
pub const BORDA: u32 = 0x7A7589;
pub const AR: u32 = 0xFFB02E;
pub const SELECAO: u32 = 0x4CC9F0;
pub const ERRO: u32 = 0xFF6B6F;
pub const LIGADA: u32 = 0x5FD38D;

/// Aplica a paleta aos componentes do kit (menus, campo de texto, controles).
pub fn aplicar(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let tema = Theme::global_mut(cx);
    tema.background = rgb(FUNDO).into();
    tema.foreground = rgb(TEXTO).into();
    tema.popover = rgb(CONTROLE).into();
    tema.popover_foreground = rgb(TEXTO).into();
    tema.border = rgb(BORDA).into();
    tema.primary = rgb(AR).into();
    tema.slider_bar = rgb(AR).into();
    tema.slider_thumb = rgb(TEXTO).into();
}
