// Em builds de release no Windows, não abre um console junto da janela.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::v_flex;
use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _,
    TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
};

const TITULO: &str = "OpenLume";
/// Versão do pacote, definida pela release.
const VERSAO: &str = env!("CARGO_PKG_VERSION");

/// Tela inicial do aplicativo.
struct TelaInicial {
    cliques: u32,
}

impl Render for TelaInicial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .child(Label::new(TITULO).text_2xl())
            .child(Label::new(format!("Cliques: {}", self.cliques)))
            .child(
                Button::new("contar")
                    .primary()
                    .label("Clique aqui")
                    .on_click(cx.listener(|tela, _, _, cx| {
                        tela.cliques += 1;
                        cx.notify();
                    })),
            )
    }
}

fn main() {
    if std::env::args().any(|arg| arg == "--version") {
        println!("{TITULO} {VERSAO}");
        return;
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);

            // Encerra o programa quando a última janela fecha (inclusive no macOS).
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let opcoes = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(640.), px(400.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITULO.into()),
                    ..Default::default()
                }),
                app_id: Some("openlume".into()),
                ..Default::default()
            };

            gpui_kit::open_window(opcoes, cx, |window, cx| {
                window.set_window_title(TITULO);
                cx.new(|_| TelaInicial { cliques: 0 })
            })
            .detach_and_log_err(cx);
        });
}
