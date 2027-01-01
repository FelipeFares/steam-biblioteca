#!/usr/bin/env bash
# Abre o AppImage recém-compilado numa tela do tamanho da do Steam Deck. Ele tem de continuar aberto e
# a página tem de carregar: ao mostrar a biblioteca, aqui de um jogo só, ela guarda a ordem da lista.
set -euo pipefail
file=$(ls "$PWD"/src-tauri/target/release/bundle/appimage/*.AppImage)
home=$(mktemp -d)
export HOME=$home XDG_DATA_HOME=$home/dados XDG_CONFIG_HOME=$home/config APPIMAGE_EXTRACT_AND_RUN=1 LIBGL_ALWAYS_SOFTWARE=1
log=$home/saida.txt
data=$home/dados/io.github.felipefares.estantesteam; mkdir -p "$data"
echo '{"styles":[["a","Ação","#ff8a5b"]],"updated_ts":1,"games":[{"i":1,"n":"Jogo","s":0,"mc":90,"h":5,"p":0,"st":90,"mp":0,"m":[],"w":[],"y":2020}]}' > "$data/games.json"
code=0
# o app precisa do D-Bus de uma sessão, que o SteamOS tem e o CI não: sem ele a janela não aparece;
# a foto da tela, antes do fim, mostra o que houve se algo der errado
dbus-run-session -- xvfb-run -a -s "-screen 0 1280x800x24" bash -c '(sleep 25; import -window root "$2") & timeout 30 "$1"' - "$file" "${1:-$home/tela.png}" > "$log" 2>&1 || code=$?
# 124: ainda estava aberto quando o tempo acabou
[ "$code" = 124 ] || { echo "O app fechou sozinho, com $code"; cat "$log"; exit 1; }
find "$data/localstorage" -type f | grep -q . || { echo "A página não carregou"; find "$data" -maxdepth 2; cat "$log"; exit 1; }
echo "ok     o app abre e a página carrega"
