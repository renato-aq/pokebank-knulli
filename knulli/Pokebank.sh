#!/bin/bash
# Abre o pokebank pelo menu Ports do Knulli.

APP_DIR="$(cd "$(dirname "$0")" && pwd)/pokebank"
APP="$APP_DIR/pokebank-app"
LOG="$APP_DIR/log.txt"

# Copiar pela rede ou pelo Mac pode tirar a permissão de execução do arquivo.
chmod +x "$APP" 2>/dev/null
if [ ! -x "$APP" ]; then
    cp "$APP" /tmp/pokebank-app && chmod +x /tmp/pokebank-app
    APP=/tmp/pokebank-app
fi

# O log guarda só a última vez que o aplicativo abriu.
"$APP" /userdata/saves > "$LOG" 2>&1
CODE=$?
echo "Terminou com o código $CODE" >> "$LOG"

# Garante que tudo chegou ao cartão antes de voltar ao menu.
sync
exit $CODE
