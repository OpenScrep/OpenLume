// Em builds de release no Windows, não abre um console junto da janela.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod motor;
mod tela;

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, point, px,
    size,
};

use tela::saida::Saida;
use tela::{Partida, Principal};

const TITULO: &str = "OpenLume";
/// Versão do pacote, definida pela release.
const VERSAO: &str = env!("CARGO_PKG_VERSION");
const AJUDA: &str = "Uso: openlume [arquivo] [--saida] [--medir <segundos>]
  arquivo     vídeo que começa a tocar ao abrir, ou composição (.olcomp)
  --saida     abre também a saída (tela cheia na segunda tela, ou janela)
  --medir N   toca N segundos, imprime as medidas e sai
  --version   mostra a versão";

#[derive(Default, Clone)]
struct Argumentos {
    arquivo: Option<PathBuf>,
    saida: bool,
    medir: Option<f64>,
}

fn ler_argumentos(args: impl IntoIterator<Item = OsString>) -> Result<Argumentos, String> {
    let mut lidos = Argumentos::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--saida") => lidos.saida = true,
            Some("--medir") => {
                let segundos = args
                    .next()
                    .and_then(|v| v.to_str()?.parse::<f64>().ok())
                    .filter(|s| *s > 0.0 && *s <= 86_400.0)
                    .ok_or("--medir precisa de um número de segundos maior que zero.")?;
                lidos.medir = Some(segundos);
            }
            Some(opcao) if opcao.starts_with("--") => {
                return Err(format!("Opção desconhecida: {opcao}"));
            }
            _ if lidos.arquivo.is_none() => lidos.arquivo = Some(arg.into()),
            _ => return Err("Informe um arquivo só.".into()),
        }
    }
    if lidos.medir.is_some() && lidos.arquivo.is_none() {
        return Err("--medir precisa do arquivo de vídeo.".into());
    }
    Ok(lidos)
}

/// Atalhos: Espaço apaga, Esc encerra a saída, F alterna a tela cheia.
fn atalhos(
    principal: &gpui_kit::Entity<Principal>,
    janela: gpui_kit::AnyWindowHandle,
    cx: &mut gpui_kit::App,
) {
    let principal = principal.downgrade();
    cx.intercept_keystrokes(move |evento, window, cx| {
        let editor = principal
            .update(cx, |p, _| p.editor_de(window.window_handle()))
            .ok()
            .flatten();
        if let Some(editor) = editor {
            if editor.update(cx, |e, cx| e.tecla(&evento.keystroke, window, cx)) {
                cx.stop_propagation();
            }
            return;
        }
        let na_saida = window.root::<Saida>().flatten().is_some();
        if !na_saida && window.window_handle() != janela {
            return;
        }
        let usada = principal
            .update(cx, |p, cx| p.tecla(&evento.keystroke, na_saida, window, cx))
            .unwrap_or(false);
        if usada {
            cx.stop_propagation();
        }
    })
    .detach();
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.iter().any(|arg| arg == "--version") {
        println!("{TITULO} {VERSAO}");
        return;
    }
    if args.iter().any(|arg| arg == "--ajuda" || arg == "--help") {
        println!("{AJUDA}");
        return;
    }
    let args = match ler_argumentos(args) {
        Ok(args) => args,
        Err(erro) => {
            eprintln!("Erro: {erro}\n{AJUDA}");
            std::process::exit(2);
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            tela::tema::aplicar(cx);
            let partida = Partida {
                arquivo: args.arquivo,
                saida: args.saida,
                medir: args.medir,
            };

            // Cabe no monitor principal, sem passar de 1920x1080.
            let monitor = cx.primary_display().map(|d| d.bounds());
            let area = monitor.map_or_else(
                || Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(800.))),
                |m| {
                    let largura = m.size.width.min(px(1920.));
                    let altura = m.size.height.min(px(1080.));
                    Bounds::new(m.origin, size(largura, altura))
                },
            );
            let opcoes = WindowOptions {
                window_bounds: Some(WindowBounds::Maximized(area)),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITULO.into()),
                    ..Default::default()
                }),
                app_id: Some("openlume".into()),
                inactive_frame_interval: None,
                ..Default::default()
            };

            let arquivo = partida.arquivo.clone();
            let abertura = gpui_kit::open_window(opcoes, cx, move |window, cx| {
                window.set_window_title(TITULO);
                cx.new(|cx| Principal::novo(&partida, window, cx))
            });

            cx.spawn(async move |cx| {
                let (janela, principal) = abertura.await?;
                cx.update(|cx| {
                    atalhos(&principal, janela, cx);

                    // Fechar a janela principal encerra o programa; fechar a
                    // saída só atualiza os botões.
                    let principal_id = janela.window_id();
                    let observada = principal.downgrade();
                    cx.on_window_closed(move |cx, fechada| {
                        if fechada == principal_id {
                            observada.update(cx, |p, _| p.parar_tudo()).ok();
                            cx.quit();
                        } else {
                            // A janela pode fechar enquanto `Principal` está
                            // sendo atualizada: só avisa depois.
                            let observada = observada.clone();
                            cx.defer(move |cx| {
                                observada
                                    .update(cx, |p, cx| p.saida_fechada(fechada, cx))
                                    .ok();
                            });
                        }
                    })
                    .detach();

                    let ao_sair = principal.downgrade();
                    cx.on_app_quit(move |cx| {
                        ao_sair.update(cx, |p, _| p.parar_tudo()).ok();
                        async {}
                    })
                    .detach();
                });

                janela.update(cx, |_, window, cx| {
                    let ao_fechar = principal.downgrade();
                    window.on_window_should_close(cx, move |window, cx| {
                        ao_fechar
                            .update(cx, |p, cx| p.pode_fechar(window, cx))
                            .unwrap_or(true)
                    });
                    principal.update(cx, |principal, cx| {
                        principal.atualizar_telas(window, cx);
                        principal.iniciar_saidas(cx);
                        let composicao = arquivo
                            .as_deref()
                            .filter(|a| motor::projeto::e_composicao(a));
                        principal.iniciar_composicao(composicao, window, cx);
                        let video = arquivo.filter(|a| !motor::projeto::e_composicao(a));
                        if let Some(arquivo) = video {
                            principal.abrir(arquivo, window, cx);
                        }
                        // Relê os monitores de vez em quando (conectar/desconectar).
                        cx.spawn_in(window, async move |principal, cx| {
                            loop {
                                cx.background_executor().timer(Duration::from_secs(1)).await;
                                let vivo = principal.update_in(cx, |p, window, cx| {
                                    p.atualizar_telas(window, cx);
                                    cx.notify();
                                });
                                if vivo.is_err() {
                                    break;
                                }
                            }
                        })
                        .detach();
                        // Relógio da reprodução.
                        cx.spawn_in(window, async move |principal, cx| {
                            while let Ok(espera) = principal.update_in(cx, |p, _, cx| p.avancar(cx))
                            {
                                cx.background_executor().timer(espera).await;
                            }
                        })
                        .detach();
                    });
                })?;
                anyhow::Ok(())
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ler(args: &[&str]) -> Result<Argumentos, String> {
        ler_argumentos(args.iter().map(OsString::from))
    }

    #[test]
    fn le_arquivo_e_medicao() {
        let args = ler(&["a b.mp4", "--medir", "5", "--saida"]).unwrap();
        assert_eq!(args.arquivo, Some(PathBuf::from("a b.mp4")));
        assert_eq!(args.medir, Some(5.0));
        assert!(args.saida);
    }

    #[test]
    fn recusa_uso_errado() {
        assert!(ler(&["--medir", "5"]).is_err());
        assert!(ler(&["a.mp4", "--medir", "0"]).is_err());
        assert!(ler(&["--xyz"]).is_err());
    }
}
