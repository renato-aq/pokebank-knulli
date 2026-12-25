#!/bin/bash
# Compila para o RG40XX H e monta a pasta que vai para o cartão, em dist/.
#
# Precisa de: rustup target add aarch64-unknown-linux-gnu
#             cargo install cargo-zigbuild
# O Zig (pacote ziglang) é instalado sozinho, num ambiente Python dentro de target/.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=aarch64-unknown-linux-gnu

# O Python do Homebrew e o do pyenv recusam ou não têm o "pip install" solto. Um ambiente
# próprio (venv) resolve, e o cargo-zigbuild acha o Zig pelo python3 que estiver no PATH.
VENV=target/venv
if ! "$VENV/bin/python3" -m ziglang version >/dev/null 2>&1; then
    python3 -m venv "$VENV"
    "$VENV/bin/python3" -m pip install --quiet ziglang
fi
export PATH="$PWD/$VENV/bin:$PATH"
# O SDL2 já vem no Knulli e não vai no pacote. Esta cópia para ARM, publicada no PyPI, serve
# só para o compilador conferir os nomes das funções.
SDL=target/sdl2-arm64
if [ ! -f "$SDL/libSDL2.so" ]; then
    mkdir -p "$SDL"
    python3 -m pip download --quiet --no-deps --only-binary=:all: \
        --platform manylinux_2_28_aarch64 --dest "$SDL" pysdl2-dll==2.32.10
    unzip -p "$SDL"/*.whl sdl2dll/dll/libSDL2-2.0.so > "$SDL/libSDL2.so"
fi

# O 2.28 no fim é a versão mínima da glibc, a biblioteca base do Linux. O Knulli usa a 2.40.
RUSTFLAGS="-L native=$PWD/$SDL -C target-cpu=cortex-a53" \
    cargo zigbuild --release --package pokebank-app --bin pokebank-app --target $TARGET.2.28

rm -rf dist
mkdir -p dist/ports/pokebank/licencas
cp knulli/Pokebank.sh dist/ports/
cp "target/$TARGET/release/pokebank-app" knulli/LEIA-ME.txt dist/ports/pokebank/
cp app/fonts/OFL.txt dist/ports/pokebank/licencas/Barlow-OFL.txt
cp knulli/licencas/* dist/ports/pokebank/licencas/
echo "Pronto: copie o conteúdo de dist/ports para a pasta roms/ports do portátil."
