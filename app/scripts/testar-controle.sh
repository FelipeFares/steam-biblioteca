#!/usr/bin/env bash
# Um controle virtual aperta B e o direcional para baixo no AppImage: a janela de Configurações, que abre
# por não haver Steam aqui, tem de fechar, e a barra com os botões tem de aparecer no rodapé da página. Precisa de /dev/uinput, python3-evdev, openbox e xdotool.
set -euo pipefail
file=$(ls "$PWD"/src-tauri/target/release/bundle/appimage/*.AppImage)
here=$PWD/scripts out=$1
home=$(mktemp -d)
export HOME=$home XDG_DATA_HOME=$home/dados XDG_CONFIG_HOME=$home/config APPIMAGE_EXTRACT_AND_RUN=1 LIBGL_ALWAYS_SOFTWARE=1
data=$home/dados/io.github.felipefares.estantesteam; mkdir -p "$data"
echo '{"styles":[["a","Ação","#ff8a5b"]],"updated_ts":1,"games":[{"i":1,"n":"Jogo","s":0,"mc":90,"h":5,"p":0,"st":90,"mp":0,"m":[],"w":[],"y":2020}]}' > "$data/games.json"
python3 "$here/controle-virtual.py" 24 & pad=$!
trap 'kill $pad 2>/dev/null || true' EXIT
sleep 2
sudo chmod a+rw /dev/input/event*
kill -0 $pad || { echo "O controle virtual não ligou"; exit 1; }
grep -A8 "X-Box 360" /proc/bus/input/devices || true
# a janela precisa de um gerenciador para ter o foco, como no Steam Deck
dbus-run-session -- xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
  openbox & sleep 1; timeout 32 "$1" & sleep 14
  w=$(xdotool search --onlyvisible --name Estante | head -1); xdotool windowactivate --sync "$w" windowsize "$w" 1280 740 windowmove "$w" 0 0
  xdotool mousemove 640 300; sleep 1; import -window root "$2/antes.png"; sleep 9; import -window root "$2/depois.png"; wait %2' - "$file" "$out" > "$home/saida.txt" 2>&1 || true
# os pixels claros do rodapé são as bolinhas com o nome dos botões
for f in antes depois; do [ -s "$out/$f.png" ] || { echo "Sem a foto $f"; cat "$home/saida.txt"; exit 1; }; done
count() { convert "$1" -crop 1280x26+0+735 +repage -fuzz 5% -fill red -opaque '#e9eff4' -fill black +opaque red -fill white -opaque red -format '%[fx:int(mean*w*h)]' info:; }
a=$(count "$out/antes.png") b=$(count "$out/depois.png")
# as fotos, pequenas, ficam no registro: são de uma biblioteca inventada
for f in antes depois; do echo "foto-$f $(convert "$out/$f.png" -resize 800x -quality 45 jpg:- | base64 -w0)"; done
echo "pixels claros no rodapé: antes $a, depois $b"
kill -0 $pad || { echo "O controle virtual caiu"; exit 1; }
[ "$b" -gt $((a + 300)) ] || { echo "A barra do controle não apareceu"; grep -v "portal\|^$" "$home/saida.txt" | tail -30; exit 1; }
echo "ok     o app lê o controle"
