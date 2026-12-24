//! Decodificação por subprocesso: `ffprobe` descreve o vídeo e `ffmpeg` entrega
//! quadros BGRA crus por um pipe. Nada passa por shell e nada é linkado.

use std::ffi::OsString;
use std::io::{BufRead as _, BufReader, ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;

/// Quadros decodificados que podem esperar na fila.
const FILA: usize = 3;

/// Falha do motor. A interface escolhe o idioma do texto.
#[derive(Debug, Clone, PartialEq)]
pub enum Erro {
    SemFfmpeg,
    NaoEncontrado(PathBuf),
    Invalido(PathBuf),
    Iniciar(String),
}

impl Erro {
    pub fn texto(&self, ingles: bool) -> String {
        match (self, ingles) {
            (Self::SemFfmpeg, false) => if cfg!(windows) {
                "O ffmpeg não foi encontrado. No Prompt de Comando, rode: \
                 winget install --id Gyan.FFmpeg -e e abra o OpenLume de novo."
            } else {
                "O ffmpeg não foi encontrado. Instale-o (Debian/Ubuntu: sudo apt install ffmpeg) \
                 e abra o OpenLume de novo."
            }
            .into(),
            (Self::SemFfmpeg, true) => if cfg!(windows) {
                "ffmpeg was not found. In Command Prompt, run: \
                 winget install --id Gyan.FFmpeg -e and open OpenLume again."
            } else {
                "ffmpeg was not found. Install it (Debian/Ubuntu: sudo apt install ffmpeg) \
                 and open OpenLume again."
            }
            .into(),
            (Self::NaoEncontrado(c), false) => format!("Arquivo não encontrado: {}", c.display()),
            (Self::NaoEncontrado(c), true) => format!("File not found: {}", c.display()),
            (Self::Invalido(c), false) => format!(
                "Este arquivo não é um vídeo válido ou o formato não é suportado: {}",
                c.display()
            ),
            (Self::Invalido(c), true) => format!(
                "This file is not a valid video or the format is not supported: {}",
                c.display()
            ),
            (Self::Iniciar(e), false) => format!("Não foi possível iniciar o ffmpeg: {e}"),
            (Self::Iniciar(e), true) => format!("Could not start ffmpeg: {e}"),
        }
    }
}

/// O que o `ffprobe` informa sobre o vídeo.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    /// Tamanho como deve ser visto (já com rotação e pixel não quadrado).
    pub largura: u32,
    pub altura: u32,
    /// Quadros por segundo, como fração do ffmpeg e como número.
    pub taxa: String,
    pub fps: f64,
    /// Duração em segundos, se o arquivo informar.
    pub duracao: Option<f64>,
}

/// Procura o programa ao lado do executável; se não houver, deixa para o PATH.
fn programa(nome: &str) -> PathBuf {
    let arquivo = format!("{nome}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|pasta| pasta.join(&arquivo)))
        .filter(|caminho| caminho.is_file())
        .unwrap_or_else(|| PathBuf::from(arquivo))
}

fn comando(nome: &str) -> Command {
    let mut comando = Command::new(programa(nome));
    comando.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        comando.creation_flags(CREATE_NO_WINDOW);
    }
    comando
}

#[cfg(windows)]
fn baixar_prioridade_ao_criar(comando: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    comando.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
}

#[cfg(not(windows))]
fn baixar_prioridade_ao_criar(_: &mut Command) {}

/// No Linux, logo após criar, antes de o ffmpeg abrir as próprias threads.
#[cfg(target_os = "linux")]
fn baixar_prioridade(processo: &Child) {
    unsafe extern "C" {
        fn getpriority(qual: i32, quem: u32) -> i32;
        fn setpriority(qual: i32, quem: u32, valor: i32) -> i32;
    }
    // PRIO_PROCESS = 0; quem = 0 é o próprio programa. A prévia fica abaixo
    // dele mesmo que já rode com prioridade baixa. Se falhar, segue normal.
    unsafe {
        setpriority(0, processo.id(), getpriority(0, 0) + 9);
    }
}

#[cfg(not(target_os = "linux"))]
fn baixar_prioridade(_: &Child) {}

/// Prefixo `file:`: o ffmpeg não interpreta o nome como opção nem como endereço.
fn entrada(caminho: &Path) -> OsString {
    let mut texto = OsString::from("file:");
    texto.push(caminho);
    texto
}

fn erro_ao_iniciar(erro: std::io::Error) -> Erro {
    if erro.kind() == ErrorKind::NotFound {
        Erro::SemFfmpeg
    } else {
        Erro::Iniciar(erro.to_string())
    }
}

/// Lê largura, altura, taxa e duração do primeiro fluxo de vídeo.
pub fn examinar(caminho: &Path) -> Result<Info, Erro> {
    if !caminho.is_file() {
        return Err(Erro::NaoEncontrado(caminho.to_path_buf()));
    }
    let saida = comando("ffprobe")
        .args(["-v", "error", "-protocol_whitelist", "file"])
        .args(["-select_streams", "v:0", "-show_entries"])
        .arg(
            "stream=width,height,avg_frame_rate,r_frame_rate,sample_aspect_ratio\
             :stream_side_data=rotation:format=duration",
        )
        .args(["-of", "default=noprint_wrappers=1"])
        .arg(entrada(caminho))
        .output()
        .map_err(erro_ao_iniciar)?;
    let invalido = || Erro::Invalido(caminho.to_path_buf());
    if !saida.status.success() {
        return Err(invalido());
    }
    interpretar(&String::from_utf8_lossy(&saida.stdout)).ok_or_else(invalido)
}

/// Um quadro BGRA do início do vídeo, para a miniatura.
pub fn miniatura(caminho: &Path, (largura, altura): (u32, u32)) -> Result<Vec<u8>, Erro> {
    let saida = comando("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(entrada(caminho))
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf"])
        .arg(format!("scale={largura}:{altura}"))
        .args(["-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"])
        .output()
        .map_err(erro_ao_iniciar)?;
    if saida.stdout.len() != largura as usize * altura as usize * 4 {
        return Err(Erro::Invalido(caminho.to_path_buf()));
    }
    Ok(saida.stdout)
}

fn fracao(texto: &str, separador: char) -> Option<f64> {
    let (a, b) = texto.split_once(separador)?;
    let valor = a.parse::<f64>().ok()? / b.parse::<f64>().ok()?;
    (valor.is_finite() && valor > 0.0).then_some(valor)
}

fn interpretar(texto: &str) -> Option<Info> {
    let campo = |nome: &str| {
        texto.lines().find_map(|linha| {
            let (chave, valor) = linha.split_once('=')?;
            (chave == nome).then(|| valor.trim())
        })
    };
    let mut largura: u32 = campo("width")?.parse().ok()?;
    let mut altura: u32 = campo("height")?.parse().ok()?;
    if largura == 0 || altura == 0 {
        return None;
    }
    if let Some(proporcao) = campo("sample_aspect_ratio").and_then(|v| fracao(v, ':')) {
        largura = ((f64::from(largura) * proporcao).round() as u32).max(1);
    }
    let rotacao: i32 = campo("rotation").and_then(|v| v.parse().ok()).unwrap_or(0);
    if rotacao.rem_euclid(180) == 90 {
        std::mem::swap(&mut largura, &mut altura);
    }
    let taxa = ["avg_frame_rate", "r_frame_rate"]
        .into_iter()
        .filter_map(campo)
        .find(|v| fracao(v, '/').is_some_and(|fps| fps <= 240.0))?;
    Some(Info {
        largura,
        altura,
        taxa: taxa.to_string(),
        fps: fracao(taxa, '/')?,
        duracao: campo("duration")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|d| d.is_finite() && *d > 0.0),
    })
}

/// Reduz (nunca amplia) para caber no limite, mantendo a proporção.
pub fn caber(largura: u32, altura: u32, limite: (u32, u32)) -> (u32, u32) {
    let escala = (f64::from(limite.0) / f64::from(largura))
        .min(f64::from(limite.1) / f64::from(altura))
        .min(1.0);
    let ajustar = |v: u32| ((f64::from(v) * escala).round() as u32).max(1);
    (ajustar(largura), ajustar(altura))
}

pub enum Mensagem {
    Quadro(Vec<u8>),
    /// O ffmpeg parou; traz a última linha de erro dele.
    Fim(String),
}

/// Um `ffmpeg` tocando em repetição. Ao ser descartado, o processo é encerrado.
pub struct Decodificador {
    /// `None` só no decodificador falso dos testes.
    processo: Option<Child>,
    pub quadros: Receiver<Mensagem>,
}

impl Decodificador {
    pub fn iniciar(
        caminho: &Path,
        info: &Info,
        (largura, altura): (u32, u32),
        leve: bool,
    ) -> Result<Self, Erro> {
        let mut ffmpeg = comando("ffmpeg");
        if leve {
            // A prévia usa um núcleo só e cede a vez ao vídeo que está no ar.
            ffmpeg.args(["-threads", "1", "-skip_loop_filter", "all"]);
            ffmpeg.args(["-filter_threads", "1"]);
            baixar_prioridade_ao_criar(&mut ffmpeg);
        }
        let mut processo = ffmpeg
            .args(["-nostdin", "-v", "error", "-stream_loop", "-1"])
            .args(["-protocol_whitelist", "file", "-i"])
            .arg(entrada(caminho))
            .args(["-map", "0:v:0", "-an", "-sn", "-dn", "-vf"])
            .arg(format!(
                "fps={},scale={largura}:{altura}:flags=fast_bilinear",
                info.taxa
            ))
            .args(["-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(erro_ao_iniciar)?;
        if leve {
            baixar_prioridade(&processo);
        }

        let mut saida = processo.stdout.take().expect("stdout com pipe");
        let erros = processo.stderr.take().expect("stderr com pipe");
        let ultimo_erro = Arc::new(Mutex::new(String::new()));
        let guarda = ultimo_erro.clone();
        // Esvazia o stderr para o ffmpeg nunca travar; guarda só a última linha.
        let leitor_de_erros = thread::spawn(move || {
            for linha in BufReader::new(erros).split(b'\n').map_while(Result::ok) {
                if let Ok(mut ultima) = guarda.lock() {
                    *ultima = String::from_utf8_lossy(&linha).trim().to_string();
                }
            }
        });

        let (envio, quadros) = sync_channel(FILA);
        let bytes = largura as usize * altura as usize * 4;
        thread::spawn(move || {
            loop {
                let mut quadro = vec![0; bytes];
                if saida.read_exact(&mut quadro).is_err() {
                    break;
                }
                if envio.send(Mensagem::Quadro(quadro)).is_err() {
                    return;
                }
            }
            let _ = leitor_de_erros.join();
            let erro = ultimo_erro.lock().map(|e| e.clone()).unwrap_or_default();
            let _ = envio.send(Mensagem::Fim(erro));
        });

        Ok(Self {
            processo: Some(processo),
            quadros,
        })
    }

    /// Sem ffmpeg: os quadros vêm do teste.
    #[cfg(test)]
    pub fn falso(quadros: Receiver<Mensagem>) -> Self {
        Self {
            processo: None,
            quadros,
        }
    }
}

impl Drop for Decodificador {
    fn drop(&mut self) {
        if let Some(processo) = &mut self.processo {
            let _ = processo.kill();
            let _ = processo.wait();
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_saida_do_ffprobe() {
        let info = interpretar(
            "width=1920\nheight=1080\nsample_aspect_ratio=1:1\n\
             r_frame_rate=60/1\navg_frame_rate=30000/1001\n",
        )
        .unwrap();
        assert_eq!((info.largura, info.altura), (1920, 1080));
        assert_eq!(info.taxa, "30000/1001");
    }

    #[test]
    fn respeita_rotacao_e_taxa_reserva() {
        let info = interpretar(
            "width=1920\nheight=1080\nsample_aspect_ratio=N/A\n\
             r_frame_rate=30/1\navg_frame_rate=0/0\nrotation=-90\n",
        )
        .unwrap();
        assert_eq!((info.largura, info.altura, info.fps), (1080, 1920, 30.0));
    }

    #[test]
    fn recusa_sem_video() {
        assert_eq!(interpretar(""), None);
    }

    #[test]
    fn so_reduz_mantendo_proporcao() {
        assert_eq!(caber(3840, 2160, (1920, 1080)), (1920, 1080));
        assert_eq!(caber(1080, 1920, (1920, 1080)), (608, 1080));
        assert_eq!(caber(640, 360, (1920, 1080)), (640, 360));
    }
}
