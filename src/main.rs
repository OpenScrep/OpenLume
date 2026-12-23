// Em builds de release no Windows, não abre um console junto da janela.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod telas;
mod video;

use std::cell::Cell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, ExternalPaths, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, PathPromptOptions, Render, RenderImage, Styled as _,
    StyledImage as _, TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions, div, img, point, px, rgb, size,
};

use video::{Decodificador, Info, Mensagem};

const TITULO: &str = "OpenLume";
/// Versão do pacote, definida pela release.
const VERSAO: &str = env!("CARGO_PKG_VERSION");
const AJUDA: &str = "Uso: openlume [arquivo] [--saida] [--medir <segundos>]
  arquivo     vídeo que começa a tocar ao abrir
  --saida     abre também a saída (tela cheia na segunda tela, ou janela)
  --medir N   toca N segundos, imprime as medidas e sai
  --version   mostra a versão";

/// Tempo máximo para o primeiro quadro aparecer no modo de medição.
const ESPERA_PRIMEIRO_QUADRO: Duration = Duration::from_secs(20);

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

/// Quadros realmente desenhados na janela que está sendo medida.
#[derive(Clone, Default)]
struct Contador(Rc<Cell<(u64, u64)>>);

impl Contador {
    /// Chamado no desenho: conta cada quadro do vídeo uma vez só.
    fn desenhou(&self, numero: u64) {
        let (ultimo, total) = self.0.get();
        if numero != ultimo {
            self.0.set((numero, total + 1));
        }
    }

    fn total(&self) -> u64 {
        self.0.get().1
    }
}

/// O que uma janela está mostrando agora.
#[derive(Clone, Default)]
struct Quadro {
    imagem: Option<Arc<RenderImage>>,
    numero: u64,
}

impl Quadro {
    fn elemento(&self) -> Option<impl IntoElement + use<>> {
        self.imagem
            .clone()
            .map(|imagem| img(imagem).size_full().object_fit(ObjectFit::Contain))
    }
}

/// Janela de saída: só a imagem sobre fundo preto.
struct Saida {
    quadro: Quadro,
    contador: Contador,
}

impl Render for Saida {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.quadro.imagem.is_some() {
            self.contador.desenhou(self.quadro.numero);
        }
        // O tamanho é calculado aqui: com `size_full` a imagem seguia só a
        // largura e era cortada quando a proporção diferia da tela.
        let area = window.viewport_size();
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
            .children(imagem)
    }
}

/// O vídeo em reprodução.
struct Reproducao {
    nome: String,
    info: Info,
    tamanho: (u32, u32),
    decodificador: Decodificador,
    /// Instante do primeiro quadro.
    inicio: Option<Instant>,
    /// Quadros já retirados da fila.
    consumidos: u64,
    contador: Contador,
    /// Amostra usada para o fps exibido do último segundo.
    amostra: (Instant, u64),
    fps_exibido: f64,
}

impl Reproducao {
    /// Quadros que já deveriam ter aparecido.
    fn devidos(&self, agora: Instant) -> u64 {
        self.inicio.map_or(0, |inicio| {
            ((agora - inicio).as_secs_f64() * self.info.fps) as u64 + 1
        })
    }

    fn perdidos(&self, agora: Instant) -> u64 {
        // O quadro da vez pode ainda não ter sido desenhado.
        self.devidos(agora)
            .saturating_sub(self.contador.total() + 1)
    }
}

/// Janela principal: controles, pré-visualização e medidas.
struct Principal {
    reproducao: Option<Reproducao>,
    quadro: Quadro,
    saida: Option<WindowHandle<Saida>>,
    abrindo_saida: bool,
    /// Imagens que podem estar no atlas do GPUI.
    imagens: Vec<Arc<RenderImage>>,
    telas: Vec<telas::Tela>,
    aviso: Option<String>,
    numero: u64,
    carga: u64,
    /// Modo `--medir`: duração pedida, momento em que abriu e se usa a saída.
    medicao: Option<(f64, Instant)>,
    abrir_saida_ao_carregar: bool,
}

impl Principal {
    fn atualizar_telas(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.telas = telas::listar(window, cx);
        cx.notify();
    }

    fn escolher_arquivo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let resposta = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Abrir".into()),
        });
        cx.spawn_in(window, async move |principal, cx| {
            let resposta = resposta.await;
            principal
                .update_in(cx, |principal, window, cx| match resposta {
                    Ok(Ok(Some(caminhos))) => {
                        if let Some(caminho) = caminhos.into_iter().next() {
                            principal.carregar(caminho, window, cx);
                        }
                    }
                    Ok(Ok(None)) | Err(_) => {}
                    Ok(Err(erro)) => {
                        principal.aviso = Some(format!(
                            "Não foi possível abrir a janela de arquivos. Arraste o vídeo para \
                             cá ou rode: openlume <arquivo>. Detalhe: {erro}"
                        ));
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }

    /// Examina o arquivo em segundo plano e troca o vídeo atual.
    fn carregar(&mut self, caminho: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.atualizar_telas(window, cx);
        // Limite de decodificação: o maior monitor.
        let limite = self
            .telas
            .iter()
            .map(|t| t.pixels)
            .max_by_key(|(l, a)| u64::from(*l) * u64::from(*a))
            .unwrap_or((1920, 1080));
        self.carga += 1;
        let carga = self.carga;
        cx.spawn_in(window, async move |principal, cx| {
            let tarefa = cx.background_spawn(async move {
                let info = video::examinar(&caminho)?;
                let tamanho = video::caber(info.largura, info.altura, limite);
                let decodificador = Decodificador::iniciar(&caminho, &info, tamanho)?;
                let nome = caminho
                    .file_name()
                    .unwrap_or(caminho.as_os_str())
                    .to_string_lossy()
                    .into_owned();
                Ok::<_, String>((nome, info, tamanho, decodificador))
            });
            let resultado = tarefa.await;
            principal
                .update_in(cx, |principal, window, cx| {
                    // Outro arquivo foi pedido nesse meio tempo.
                    if principal.carga != carga {
                        return;
                    }
                    match resultado {
                        Ok((nome, info, tamanho, decodificador)) => {
                            principal.aviso = None;
                            principal.reproducao = Some(Reproducao {
                                nome,
                                info,
                                tamanho,
                                decodificador,
                                inicio: None,
                                consumidos: 0,
                                contador: Contador::default(),
                                amostra: (Instant::now(), 0),
                                fps_exibido: 0.0,
                            });
                            principal.ligar_contador(cx);
                            if std::mem::take(&mut principal.abrir_saida_ao_carregar) {
                                principal.abrir_saida(window, cx);
                            }
                        }
                        // O vídeo que já estava tocando continua: só avisa.
                        Err(erro) if principal.medicao.is_none() => {
                            principal.aviso = Some(erro);
                        }
                        Err(erro) => principal.falhar(erro, cx),
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn falhar(&mut self, erro: String, cx: &mut Context<Self>) {
        if self.medicao.is_some() {
            eprintln!("Erro: {erro}");
            self.encerrar(1, cx);
        }
        self.reproducao = None;
        self.aviso = Some(erro);
        cx.notify();
    }

    /// Encerra o `ffmpeg` antes de sair com o código pedido.
    fn encerrar(&mut self, codigo: i32, _: &mut Context<Self>) {
        self.reproducao = None;
        std::process::exit(codigo);
    }

    /// Entrega o contador à janela medida: a saída, se aberta.
    fn ligar_contador(&mut self, cx: &mut Context<Self>) {
        let Some(reproducao) = &self.reproducao else {
            return;
        };
        if let Some(saida) = self.saida {
            let contador = reproducao.contador.clone();
            saida
                .update(cx, |saida, _, _| saida.contador = contador)
                .ok();
        }
    }

    fn segunda_tela(&self) -> Option<telas::Tela> {
        if self.telas.iter().any(|t| t.da_janela) {
            self.telas.iter().find(|t| !t.da_janela).copied()
        } else {
            self.telas.get(1).copied()
        }
    }

    fn abrir_saida(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saida.is_some() || self.abrindo_saida {
            return;
        }
        self.abrindo_saida = true;
        self.atualizar_telas(window, cx);
        let destino = telas::posicionamento_possivel(window)
            .then(|| self.segunda_tela())
            .flatten();
        let area = match destino {
            Some(tela) => Bounds::new(
                point(px(tela.x + 40.), px(tela.y + 40.)),
                size(px(tela.largura / 2.), px(tela.altura / 2.)),
            ),
            None => Bounds::centered(None, size(px(640.), px(360.)), cx),
        };
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(area)),
            display_id: destino.and_then(|t| t.id),
            titlebar: Some(TitlebarOptions {
                title: Some("OpenLume: saída".into()),
                ..Default::default()
            }),
            app_id: Some("openlume".into()),
            inactive_frame_interval: None,
            ..Default::default()
        };
        let quadro = self.quadro.clone();
        let contador = self
            .reproducao
            .as_ref()
            .map(|r| r.contador.clone())
            .unwrap_or_default();
        let aberta = cx.open_window(opcoes, move |window, cx| {
            window.set_window_title("OpenLume: saída");
            if let Some(tela) = destino {
                window.on_next_frame(move |window, _| {
                    telas::mover_para(window, &tela);
                    window.toggle_fullscreen();
                });
            }
            cx.new(|_| Saida { quadro, contador })
        });
        cx.spawn(async move |principal, cx| {
            let aberta = aberta.await;
            principal
                .update(cx, |principal, cx| {
                    principal.abrindo_saida = false;
                    match aberta {
                        Ok(saida) => principal.saida = Some(saida),
                        Err(erro) => {
                            principal.aviso =
                                Some(format!("Não foi possível abrir a saída: {erro}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    fn fechar_saida(&mut self, cx: &mut Context<Self>) {
        if let Some(saida) = self.saida.take() {
            saida.update(cx, |_, window, _| window.remove_window()).ok();
            cx.notify();
        }
    }

    /// Avança o vídeo. Devolve quanto esperar até a próxima chamada.
    fn avancar(&mut self, cx: &mut Context<Self>) -> Duration {
        const POUCO: Duration = Duration::from_millis(2);
        let agora = Instant::now();
        let medicao = self.medicao;
        if self.abrindo_saida {
            return POUCO;
        }
        let Some(reproducao) = &mut self.reproducao else {
            return Duration::from_millis(30);
        };

        if let Some((segundos, aberto_em)) = medicao {
            match reproducao.inicio {
                Some(inicio) if (agora - inicio).as_secs_f64() >= segundos => {
                    self.concluir_medicao(cx);
                }
                None if agora - aberto_em > ESPERA_PRIMEIRO_QUADRO => {
                    self.falhar("Nenhum quadro foi exibido.".into(), cx);
                }
                _ => {}
            }
        }
        let Some(reproducao) = &mut self.reproducao else {
            return POUCO;
        };

        // Atrasado? Retira os quadros vencidos e mostra só o mais novo.
        let devidos = reproducao.devidos(agora).max(1);
        let mut novo = None;
        let mut fim = None;
        while reproducao.consumidos < devidos {
            match reproducao.decodificador.quadros.try_recv() {
                Ok(Mensagem::Quadro(dados)) => {
                    reproducao.consumidos += 1;
                    novo = Some(dados);
                }
                Ok(Mensagem::Fim(erro)) => {
                    fim = Some(erro);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    fim = Some(String::new());
                    break;
                }
            }
        }

        if agora - reproducao.amostra.0 >= Duration::from_secs(1) {
            let total = reproducao.contador.total();
            reproducao.fps_exibido = (total - reproducao.amostra.1) as f64
                / (agora - reproducao.amostra.0).as_secs_f64();
            reproducao.amostra = (agora, total);
        }

        if let Some(erro) = fim {
            self.falhar(format!("A decodificação do vídeo parou. {erro}"), cx);
            return POUCO;
        }

        let Some(dados) = novo else {
            // Fila vazia e quadro vencido, ou ainda é cedo.
            return POUCO;
        };
        reproducao.inicio.get_or_insert(agora);
        let (largura, altura) = reproducao.tamanho;
        let proximo = reproducao.inicio.map_or(agora, |inicio| {
            inicio + Duration::from_secs_f64(reproducao.consumidos as f64 / reproducao.info.fps)
        });
        // O ffmpeg entrega BGRA, a ordem que o GPUI espera.
        let Some(pixels) = image::RgbaImage::from_raw(largura, altura, dados) else {
            return POUCO;
        };
        let imagem = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
        self.numero += 1;
        let quadro = Quadro {
            imagem: Some(imagem.clone()),
            numero: self.numero,
        };
        self.imagens.push(imagem);

        let mut com_saida = false;
        if let Some(saida) = self.saida {
            let copia = quadro.clone();
            com_saida = saida
                .update(cx, |saida, _, cx| {
                    saida.quadro = copia;
                    cx.notify();
                })
                .is_ok();
        }
        // Com a saída aberta, a pré-visualização cai para cerca de 15 fps e
        // deixa o desenho para quem o público vê.
        let passo = (self
            .reproducao
            .as_ref()
            .map_or(1.0, |r| r.info.fps / 15.0)
            .round() as u64)
            .max(1);
        if !com_saida || quadro.numero >= self.quadro.numero + passo {
            self.quadro = quadro;
            cx.notify();
        }
        self.soltar_imagens_antigas(cx);

        proximo
            .saturating_duration_since(Instant::now())
            .max(POUCO / 2)
    }

    /// Sem isto o atlas do GPUI guardaria um quadro novo a cada atualização.
    fn soltar_imagens_antigas(&mut self, cx: &mut Context<Self>) {
        let na_previa = self.quadro.imagem.clone();
        let na_saida = self
            .saida
            .and_then(|s| s.read_with(cx, |s, _| s.quadro.imagem.clone()).ok())
            .flatten();
        let mut antigas = Vec::new();
        self.imagens.retain(|imagem| {
            let em_uso = [&na_previa, &na_saida]
                .into_iter()
                .flatten()
                .any(|atual| atual.id == imagem.id);
            if !em_uso {
                antigas.push(imagem.clone());
            }
            em_uso
        });
        for imagem in antigas {
            cx.drop_image(imagem, None);
        }
    }

    fn concluir_medicao(&mut self, cx: &mut Context<Self>) {
        let Some(reproducao) = &self.reproducao else {
            return;
        };
        let agora = Instant::now();
        let segundos = reproducao
            .inicio
            .map_or(0.0, |inicio| (agora - inicio).as_secs_f64());
        let exibidos = reproducao.contador.total();
        let cheia = self
            .saida
            .and_then(|s| s.update(cx, |_, w, _| w.is_fullscreen()).ok());
        println!(
            "medida fps_origem={:.2} fps_exibido={:.2} quadros_exibidos={exibidos} \
             quadros_perdidos={} segundos={segundos:.2} resolucao={}x{} saida={}",
            reproducao.info.fps,
            exibidos as f64 / segundos.max(0.001),
            reproducao.perdidos(agora),
            reproducao.tamanho.0,
            reproducao.tamanho.1,
            match cheia {
                Some(true) => "tela_cheia",
                Some(false) => "janela",
                None => "nao",
            },
        );
        if exibidos == 0 {
            eprintln!("Erro: nenhum quadro foi exibido.");
        }
        self.encerrar(i32::from(exibidos == 0), cx);
    }
}

impl Render for Principal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.quadro.imagem.is_some()
            && self.saida.is_none()
            && let Some(reproducao) = &self.reproducao
        {
            reproducao.contador.desenhou(self.quadro.numero);
        }

        let tem_segunda = self.segunda_tela().is_some();
        let botao_saida = if self.saida.is_some() {
            Button::new("encerrar")
                .label("Encerrar saída (Esc)")
                .on_click(cx.listener(|principal, _, _, cx| principal.fechar_saida(cx)))
        } else {
            Button::new("saida")
                .label(if tem_segunda {
                    "Saída na segunda tela"
                } else {
                    "Saída em janela"
                })
                .on_click(cx.listener(|principal, _, window, cx| principal.abrir_saida(window, cx)))
        };

        let previa = div()
            .flex_1()
            .w_full()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x000000));
        let previa = match (&self.reproducao, self.quadro.elemento()) {
            (Some(_), Some(imagem)) => previa.child(imagem),
            _ => previa.child(
                Label::new("Abra um vídeo ou arraste o arquivo para cá.").text_color(rgb(0xbbbbbb)),
            ),
        };

        let medidas = self.reproducao.as_ref().map(|r| {
            format!(
                "{}  |  origem {:.1} fps  |  exibido {:.1} fps  |  quadros perdidos {}",
                r.nome,
                r.info.fps,
                r.fps_exibido,
                r.perdidos(Instant::now()),
            )
        });

        v_flex()
            .size_full()
            .gap_2()
            .p_3()
            .on_drop(
                cx.listener(|principal, soltos: &ExternalPaths, window, cx| {
                    if let Some(caminho) = soltos.paths().first() {
                        principal.carregar(caminho.clone(), window, cx);
                    }
                }),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("abrir")
                            .primary()
                            .label("Abrir vídeo")
                            .on_click(cx.listener(|principal, _, window, cx| {
                                principal.escolher_arquivo(window, cx);
                            })),
                    )
                    .child(botao_saida),
            )
            .children((!tem_segunda).then(|| {
                Label::new("Só há uma tela conectada. A saída pode ser aberta em janela.")
            }))
            .children(
                self.aviso
                    .clone()
                    .map(|aviso| Label::new(aviso).text_color(rgb(0xd93025))),
            )
            .child(previa)
            .children(medidas.map(Label::new))
    }
}

/// Atalhos: Esc encerra a saída; F alterna a tela cheia na janela de saída.
fn atalhos(principal: &Entity<Principal>, cx: &mut gpui_kit::App) {
    let principal = principal.downgrade();
    cx.observe_keystrokes(move |evento, window, cx| {
        let na_saida = window.root::<Saida>().flatten().is_some();
        match evento.keystroke.key.as_str() {
            "escape" => {
                let principal = principal.clone();
                cx.defer(move |cx| {
                    principal.update(cx, |p, cx| p.fechar_saida(cx)).ok();
                });
            }
            "f" if na_saida => window.toggle_fullscreen(),
            _ => {}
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
            let Argumentos {
                arquivo,
                saida,
                medir,
            } = args;

            let opcoes = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(800.), px(560.)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(TITULO.into()),
                    ..Default::default()
                }),
                app_id: Some("openlume".into()),
                inactive_frame_interval: None,
                ..Default::default()
            };

            let abertura = gpui_kit::open_window(opcoes, cx, move |window, cx| {
                window.set_window_title(TITULO);
                cx.new(|_| Principal {
                    reproducao: None,
                    quadro: Quadro::default(),
                    saida: None,
                    abrindo_saida: false,
                    imagens: Vec::new(),
                    telas: Vec::new(),
                    aviso: None,
                    numero: 0,
                    carga: 0,
                    medicao: medir.map(|s| (s, Instant::now())),
                    abrir_saida_ao_carregar: saida,
                })
            });

            cx.spawn(async move |cx| {
                let (janela, principal) = abertura.await?;
                cx.update(|cx| {
                    atalhos(&principal, cx);

                    // Fechar a janela principal encerra o programa; fechar a
                    // saída só atualiza os botões.
                    let principal_id = janela.window_id();
                    let observada = principal.downgrade();
                    cx.on_window_closed(move |cx, fechada| {
                        if fechada == principal_id {
                            observada.update(cx, |p, _| p.reproducao = None).ok();
                            cx.quit();
                        } else {
                            // A janela pode fechar enquanto `Principal` está
                            // sendo atualizada: só avisa depois.
                            let observada = observada.clone();
                            cx.defer(move |cx| {
                                observada
                                    .update(cx, |p, cx| {
                                        if p.saida.is_some_and(|s| s.window_id() == fechada) {
                                            p.saida = None;
                                            cx.notify();
                                        }
                                    })
                                    .ok();
                            });
                        }
                    })
                    .detach();

                    let ao_sair = principal.downgrade();
                    cx.on_app_quit(move |cx| {
                        ao_sair.update(cx, |p, _| p.reproducao = None).ok();
                        async {}
                    })
                    .detach();
                });

                janela.update(cx, |_, window, cx| {
                    principal.update(cx, |principal, cx| {
                        if let Some(arquivo) = arquivo {
                            principal.carregar(arquivo, window, cx);
                        }
                        // Relê os monitores de vez em quando (conectar/desconectar).
                        cx.spawn_in(window, async move |principal, cx| {
                            loop {
                                cx.background_executor().timer(Duration::from_secs(1)).await;
                                let vivo = principal.update_in(cx, |p, window, cx| {
                                    p.atualizar_telas(window, cx);
                                });
                                if vivo.is_err() {
                                    break;
                                }
                            }
                        })
                        .detach();
                        // Relógio da reprodução.
                        cx.spawn(async move |principal, cx| {
                            while let Ok(espera) = principal.update(cx, |p, cx| p.avancar(cx)) {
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
