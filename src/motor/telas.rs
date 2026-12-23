//! Lista os monitores e posiciona a janela de saída.
//!
//! No Linux com X11 o GPUI informa uma única "tela" que cobre todos os
//! monitores, por isso eles são consultados pela extensão RandR. No Windows e no
//! macOS vale `cx.displays()`. No Wayland o programa não pode escolher o monitor.

use gpui_kit::{App, DisplayId, Window};

/// Um monitor, em pixels lógicos do GPUI.
#[derive(Debug, Clone, Copy)]
pub struct Tela {
    pub id: Option<DisplayId>,
    pub x: f32,
    pub y: f32,
    /// Canto do monitor em pixels reais; com `pixels`, identifica o monitor.
    pub origem: (i32, i32),
    pub largura: f32,
    pub altura: f32,
    /// Tamanho em pixels reais, usado para limitar a decodificação.
    pub pixels: (u32, u32),
    /// É o monitor onde está a janela principal.
    pub da_janela: bool,
}

/// `false` quando o sistema não deixa o programa escolher o monitor (Wayland).
pub fn posicionamento_possivel(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    return x11::identificador(window).is_some();
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        true
    }
}

pub fn listar(window: &Window, cx: &App) -> Vec<Tela> {
    #[cfg(target_os = "linux")]
    if let Some(telas) = x11::listar(window) {
        return telas;
    }
    let atual = window.display(cx).map(|tela| tela.id());
    let escala = window.scale_factor();
    cx.displays()
        .iter()
        .map(|tela| {
            let area = tela.bounds();
            let (largura, altura) = (f32::from(area.size.width), f32::from(area.size.height));
            let x = f32::from(area.origin.x);
            let y = f32::from(area.origin.y);
            let (origem, pixels) = fisico(tela.id()).unwrap_or((
                ((x * escala).round() as i32, (y * escala).round() as i32),
                ((largura * escala) as u32, (altura * escala) as u32),
            ));
            Tela {
                id: Some(tela.id()),
                x,
                y,
                origem,
                largura,
                altura,
                pixels,
                da_janela: Some(tela.id()) == atual,
            }
        })
        .collect()
}

/// Canto e tamanho em pixels reais de um retângulo (esquerda, topo, direita,
/// base) do Windows.
#[cfg(any(windows, test))]
fn do_retangulo([esquerda, topo, direita, base]: [i32; 4]) -> ((i32, i32), (u32, u32)) {
    (
        (esquerda, topo),
        (
            (direita - esquerda).unsigned_abs(),
            (base - topo).unsigned_abs(),
        ),
    )
}

/// No Windows cada monitor tem a própria escala, e as medidas do GPUI vêm
/// divididas por ela: os pixels reais são perguntados ao sistema.
#[cfg(windows)]
fn fisico(id: DisplayId) -> Option<((i32, i32), (u32, u32))> {
    /// `MONITORINFO`.
    #[repr(C)]
    struct Info {
        tamanho: u32,
        monitor: [i32; 4],
        trabalho: [i32; 4],
        marcas: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetMonitorInfoW(monitor: isize, info: *mut Info) -> i32;
    }
    let mut info = Info {
        tamanho: std::mem::size_of::<Info>() as u32,
        monitor: [0; 4],
        trabalho: [0; 4],
        marcas: 0,
    };
    // O identificador do GPUI no Windows é o próprio HMONITOR.
    let monitor = u64::from(id) as isize;
    // SAFETY: `info` tem o formato e o tamanho que a função espera.
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then(|| do_retangulo(info.monitor))
}

#[cfg(not(windows))]
fn fisico(_: DisplayId) -> Option<((i32, i32), (u32, u32))> {
    None
}

/// Leva a janela recém-aberta para o monitor (necessário no X11).
pub fn mover_para(window: &Window, tela: &Tela) {
    #[cfg(target_os = "linux")]
    x11::mover(window, tela);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, tela);
}

/// Esconde o ponteiro sobre a janela de saída. Só no Linux com X11: o GPUI não
/// oferece ponteiro invisível nos outros sistemas.
pub fn esconder_ponteiro(window: &Window) {
    #[cfg(target_os = "linux")]
    x11::esconder_ponteiro(window);
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}

#[cfg(target_os = "linux")]
mod x11 {
    use super::Tela;
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::{
        ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, CreateGCAux, Rectangle,
    };

    pub fn identificador(window: &Window) -> Option<u32> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Xcb(janela) => Some(janela.window.get()),
            RawWindowHandle::Xlib(janela) => u32::try_from(janela.window).ok(),
            _ => None,
        }
    }

    pub fn listar(window: &Window) -> Option<Vec<Tela>> {
        let janela = identificador(window)?;
        let (conexao, numero) = x11rb::connect(None).ok()?;
        let raiz = conexao.setup().roots.get(numero)?.root;
        let monitores = conexao
            .randr_get_monitors(raiz, true)
            .ok()?
            .reply()
            .ok()?
            .monitors;
        let tamanho = conexao.get_geometry(janela).ok()?.reply().ok()?;
        let centro = conexao
            .translate_coordinates(
                janela,
                raiz,
                (tamanho.width / 2) as i16,
                (tamanho.height / 2) as i16,
            )
            .ok()?
            .reply()
            .ok()?;
        let escala = window.scale_factor();
        let dentro = |ponto: i16, inicio: i16, tamanho: u16| {
            let ponto = i32::from(ponto);
            ponto >= i32::from(inicio) && ponto < i32::from(inicio) + i32::from(tamanho)
        };
        let mut atual_marcada = false;
        Some(
            monitores
                .iter()
                .map(|m| {
                    let da_janela = !atual_marcada
                        && dentro(centro.dst_x, m.x, m.width)
                        && dentro(centro.dst_y, m.y, m.height);
                    atual_marcada |= da_janela;
                    Tela {
                        id: None,
                        x: f32::from(m.x) / escala,
                        y: f32::from(m.y) / escala,
                        origem: (i32::from(m.x), i32::from(m.y)),
                        largura: f32::from(m.width) / escala,
                        altura: f32::from(m.height) / escala,
                        pixels: (u32::from(m.width), u32::from(m.height)),
                        da_janela,
                    }
                })
                .collect(),
        )
    }

    pub fn esconder_ponteiro(window: &Window) {
        let Some(janela) = identificador(window) else {
            return;
        };
        let Ok((conexao, _)) = x11rb::connect(None) else {
            return;
        };
        let criar = || -> Option<()> {
            let pixmap = conexao.generate_id().ok()?;
            conexao.create_pixmap(1, pixmap, janela, 1, 1).ok()?;
            let gc = conexao.generate_id().ok()?;
            conexao
                .create_gc(gc, pixmap, &CreateGCAux::new().foreground(0))
                .ok()?;
            let area = Rectangle {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            };
            conexao.poly_fill_rectangle(pixmap, gc, &[area]).ok()?;
            let cursor = conexao.generate_id().ok()?;
            conexao
                .create_cursor(cursor, pixmap, pixmap, 0, 0, 0, 0, 0, 0, 0, 0)
                .ok()?;
            let atributos = ChangeWindowAttributesAux::new().cursor(cursor);
            conexao.change_window_attributes(janela, &atributos).ok()?;
            // A janela mantém o cursor mesmo depois de liberado.
            conexao.free_cursor(cursor).ok()?;
            conexao.free_gc(gc).ok()?;
            conexao.free_pixmap(pixmap).ok()?;
            conexao.flush().ok()?;
            conexao.get_input_focus().ok()?.reply().ok()?;
            Some(())
        };
        let _ = criar();
    }

    pub fn mover(window: &Window, tela: &Tela) {
        let Some(janela) = identificador(window) else {
            return;
        };
        let Ok((conexao, _)) = x11rb::connect(None) else {
            return;
        };
        let escala = window.scale_factor();
        let posicao = ConfigureWindowAux::new()
            .x((tela.x * escala) as i32 + 40)
            .y((tela.y * escala) as i32 + 40);
        if conexao.configure_window(janela, &posicao).is_ok() {
            let _ = conexao.flush();
            // Ida e volta: garante que o servidor recebeu antes da tela cheia.
            let _ = conexao.get_input_focus().map(|r| r.reply());
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn projetor_ao_lado_de_notebook_a_150_por_cento() {
        // Notebook 2880x1800 a 150% e, à direita, projetor 1080p a 100%.
        assert_eq!(do_retangulo([0, 0, 2880, 1800]), ((0, 0), (2880, 1800)));
        assert_eq!(
            do_retangulo([2880, 0, 4800, 1080]),
            ((2880, 0), (1920, 1080))
        );
        assert_eq!(
            do_retangulo([-1920, -100, 0, 980]),
            ((-1920, -100), (1920, 1080))
        );
    }
}
