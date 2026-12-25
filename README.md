# pokebank-knulli

O aplicativo para o portátil: mostra as caixas de FireRed/LeafGreen e de Emerald lado a lado e move Pokémon entre os dois saves. Feito para o Anbernic RG40XX H com Knulli.

> **Rodou num RG40XX H com Knulli, em saves reais, em 25/12/2026.** Um Pokémon foi movido de FireRed para Emerald: saiu da origem, chegou na caixa do destino, lutou, e o jogo salvou e reabriu com ele. O sentido Emerald para FireRed só foi testado no computador, com saves sintéticos. Ainda assim, comece pelo teste com cópias, em [`knulli/LEIA-ME.txt`](knulli/LEIA-ME.txt).

## As pastas

| pasta | papel |
|---|---|
| `pokebank/` | a biblioteca que lê e grava os saves |
| `app/` | a tela, que usa a biblioteca |
| `knulli/` | o script de abertura, as instruções e a montagem do pacote |

É um *workspace*: dois projetos (*crates*) numa compilação só, como uma solution do .NET com dois `.csproj`.

## Rodar no computador

Precisa do Rust 1.88 ou mais novo e do SDL2 (`brew install sdl2` no Mac, `apt install libsdl2-dev` no Ubuntu). No Mac com Homebrew, o compilador pode precisar de `export LIBRARY_PATH="$(brew --prefix)/lib"`.

```sh
cargo test
cargo run --example saves_de_teste -- /tmp/saves
cargo run --bin pokebank-app -- /tmp/saves
```

No teclado: setas, `Z` é o A, `X` é o B, `Q` e `W` são L1 e R1.

Para ver as telas como imagens, sem abrir janela:

```sh
mkdir -p /tmp/telas
cargo run --example telas -- /tmp/saves /tmp/telas "AADA"
```

## Compilar para o portátil

```sh
rustup target add aarch64-unknown-linux-gnu
cargo install cargo-zigbuild
./knulli/montar.sh
```

O script instala o Zig sozinho (pacote `ziglang`), num ambiente Python dentro de `target/venv`. Só precisa de um `python3` no computador.

O resultado fica em `dist/ports`.

## Como o código funciona

A ideia é a do React: a tela é uma função do estado.

| aqui | no React |
|---|---|
| `App`, em `app.rs` | o estado |
| `App::press(botão)` | o reducer: recebe uma ação e muda o estado |
| `view::draw(&app, &mut canvas)` | o `render` |
| `Screen::Picker` e `Screen::Boxes` | um componente por rota |
| `main.rs` | o `react-dom`: liga tudo ao mundo real |

`view::draw` recebe `&App`, uma referência só de leitura. Se alguém tentar mudar o estado enquanto desenha, não compila.

| arquivo de `app/src` | papel |
|---|---|
| `app.rs` | o estado e o que cada botão faz |
| `view.rs` | desenha cada tela |
| `canvas.rs` | retângulos, textos e linhas numa folha de pixels |
| `saves.rs` | procura os saves no cartão |
| `input.rs` | os botões e a repetição ao segurar |
| `pads.rs` | traduz os botões do SDL para os do portátil |
| `main.rs` | janela e laço principal |

Uma boa ordem de leitura: `app.rs`, `tests/moving.rs`, `view.rs`, `main.rs`.

## Decisões principais

**O desenho é feito em memória.** O aplicativo pinta 640x480 pixels numa lista, e o SDL só leva a lista para a tela. Por isso os testes desenham todas as telas sem janela.

**Ensaio antes da pergunta.** Ao soltar um Pokémon, a mudança é feita em cópias dos saves na memória. Se a biblioteca recusar, o aviso aparece antes da confirmação.

**Depois de gravar, relê do disco.** O que aparece na tela é o que ficou no cartão. Se a gravação falhar, nenhuma mudança pela metade fica na memória.

**A e B não repetem ao segurar**, para ninguém confirmar sem querer.

**Os botões passam por duas trocas de nome.** O SDL chama de "A" o botão de baixo, como no Xbox, e o Knulli compensa isso. `pads.rs` desfaz a troca, para a tela sempre dizer o nome escrito no botão.

**Aviso de save state.** Se existe um `Nome.state.auto` ao lado do save, a confirmação avisa: abrir o jogo por ele desfaria a mudança.

**O SDL2 não vai no pacote.** O programa usa o que já vem no Knulli, que tem os ajustes para a tela e os botões do aparelho.

## O que foi conferido no código do Knulli

Lido em 25/12/2026, nos repositórios `knulli-cfw/knulli-linux` (commit `57afa66`) e `knulli-cfw/buildroot` (commit `c2d7985`):

| ponto | valor | onde |
|---|---|---|
| tela | 640x480 | `rg40xx-h.dts` |
| processador | ARM de 64 bits, Cortex-A53 | `configs/knulli-h700.board` |
| SDL2 e glibc | 2.32.8 e 2.40 | `package/sdl2`, `package/glibc` |
| Ports | arquivos `.sh` em `/userdata/roms/ports` | `es_systems.yml` |
| saves de GBA | `/userdata/saves/gba`, `.srm` | `libretroConfig.py` |
| botões | entrada "Anbernic RG40XX-H Controller" | `es_input.cfg` |

O programa precisa de SDL2 2.28 e glibc 2.28, ou mais novos.

## Limites desta versão

- Só move entre FireRed/LeafGreen e Emerald, nos dois sentidos. Não troca de lugar dentro do mesmo jogo.
- O destino é sempre uma caixa, nunca o time.
- A Pokédex do destino não muda.
- Os backups não são apagados sozinhos. Cada mudança cria dois arquivos de 128 KB.
- As regras da biblioteca estão em [`pokebank/README.md`](pokebank/README.md).

## Licenças de terceiros

A fonte é a Barlow Semi Condensed, com licença OFL (`app/fonts/OFL.txt`). As bibliotecas Rust são `sdl2` (MIT) e `fontdue` (MIT, Apache ou Zlib). Nenhum código, sprite, fonte ou ROM da Nintendo, e nenhum código do PKHeX.
