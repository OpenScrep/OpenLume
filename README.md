# OpenLume

O projeto está em fase inicial.

Hoje ele é só o aplicativo base para desktop: uma janela com o título "OpenLume" e um botão que conta cliques. Ainda não há funções de VJ. Os requisitos e o plano de funcionalidades estão em [docs/](docs/).

Feito em Rust com [GPUI](https://github.com/zed-industries/gpui) por meio do [GPUI Kit](https://github.com/longbridge/gpui-kit) (dependência única, versão fixada em 1.1.0).

## Instalar as dependências

Em todos os sistemas, instale o Rust estável pelo [rustup](https://rustup.rs). O projeto usa a edição 2024 (as bibliotecas atuais exigem Rust 1.95 ou mais novo; prefira a última estável).

### Linux (Ubuntu/Debian)

```bash
sudo apt-get update
sudo apt-get install -y build-essential clang pkg-config \
  libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libxcb1-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev \
  libvulkan1 mesa-vulkan-drivers
```

Para abrir a janela é preciso um driver Vulkan. Placas NVIDIA usam o driver do fabricante; `mesa-vulkan-drivers` cobre Intel, AMD e a renderização por software.

### Windows

- [Build Tools para Visual Studio](https://visualstudio.microsoft.com/pt-br/downloads/) com a carga de trabalho "Desenvolvimento para desktop com C++" (inclui o compilador MSVC e o Windows SDK).

### macOS

```bash
xcode-select --install
```

## Rodar

Na pasta do projeto, em qualquer um dos três sistemas:

```bash
cargo run --locked
```

A primeira compilação baixa e compila muitas bibliotecas e demora vários minutos. Para uma versão otimizada, use `cargo run --release --locked`.

## CI

No GitHub Actions, o Linux é verificado em cada push na `main` e em pull requests (mudanças só em arquivos `.md` não disparam). Windows e macOS são compilados apenas manualmente, em Actions > CI > Run workflow, para poupar minutos.

## Release

Depois do CI verde na `main`, o workflow `Release` publica uma prerelease se houver commit `feat`, `fix`, `perf` ou incompatível (`!`) desde a última tag. A versão começa em 0.1.0 e é calculada pelo [git-cliff](https://git-cliff.org) (`cliff.toml`). Ela é gravada no binário só durante a release; o `Cargo.toml` do repositório não muda.

Para só conferir a próxima versão: Actions > Release > Run workflow, com "apenas_calcular" marcado.

Para desfazer uma release de teste: `gh release delete vX.Y.Z --cleanup-tag`.

## Conferir antes de enviar mudanças

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
```
