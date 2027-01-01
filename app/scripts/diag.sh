#!/usr/bin/env bash
# TEMPORÁRIO: por que a página não aparece
file=$(ls "$PWD"/src-tauri/target/release/bundle/appimage/*.AppImage); raw=$PWD/src-tauri/target/release/estante-steam
export APPIMAGE_EXTRACT_AND_RUN=1 LIBGL_ALWAYS_SOFTWARE=1
one() { # nome, comando...
  local n=$1; shift; local h; h=$(mktemp -d); local d=$h/dados/io.github.felipefares.estantesteam; mkdir -p "$d" "$h/tmp"
  echo '{"styles":[["a","Ação","#ff8a5b"]],"updated_ts":1,"games":[{"i":1,"n":"Jogo","s":0,"mc":90,"h":5,"p":0,"st":90,"mp":0,"m":[],"w":[],"y":2020}]}' > "$d/games.json"
  HOME=$h TMPDIR=$h/tmp XDG_DATA_HOME=$h/dados XDG_CONFIG_HOME=$h/config xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
    h=$1; shift; "$@" > $h/saida 2>&1 & p=$!; sleep 20; import -window root $h/t.png; ps -eo pid,ppid,stat,wchan:20,args | grep -i "estante\|WebKit" | grep -v grep | cut -c1-200 > $h/ps; kill $p' - "$h" "$@" > "$h/xvfb" 2>&1
  { echo "=== $n"; find "$d" -maxdepth 1 | wc -l; head -c 1500 "$h/saida"; grep "$h" "$h/ps" || tail -12 "$h/ps"; cat "$h/xvfb" | head -5; identify -format "cores %k\n" "$h/t.png"; convert "$h/t.png" -resize 320x -quality 30 "$h/t.jpg"; echo "FOTO $n $(base64 -w0 "$h/t.jpg")"; } > "diag-$n.txt" 2>&1
}
one appimage "$file" & one binario "$raw" & one dbus dbus-run-session -- "$file" & one semcomposicao env WEBKIT_DISABLE_COMPOSITING_MODE=1 "$file" &
wait; cat diag-*.txt; id; command -v dbus-launch; sysctl kernel.apparmor_restrict_unprivileged_userns 2>/dev/null; dpkg -l | grep -i "webkit2gtk\|libjavascriptcoregtk" | awk '{print $2,$3}'
