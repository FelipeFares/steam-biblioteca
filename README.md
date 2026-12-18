# Minha estante Steam

Um site, que também roda como app de desktop do Claude, para explorar a sua biblioteca Steam inteira, incluindo os jogos da Família Steam. Ele cruza a **duração** de cada jogo (HowLongToBeat) com a **nota no Metacritic** e agrupa tudo por **estilo e mecânica**.

O que o site mostra:

- um gráfico de nota × horas para zerar, com os quadrantes "curtos e aclamados", "épicos aclamados" e assim por diante;
- os seus jogos divididos em 21 estilos (soulslike/metroidvania, roguelike, JRPG, estratégia...), com a nota média e a campanha típica de cada um;
- sugestões do que jogar a seguir, entre os jogos que você nunca abriu;
- uma lista completa com filtros por estilo, mecânica, duração, nota e "já joguei".

## Baixar o app (Windows)

Em [Releases](https://github.com/FelipeFares/steam-biblioteca/releases), baixe o instalador `.exe` (ou o `.msi`) da versão mais recente. O app é feito em Rust com [Tauri](https://tauri.app): não precisa de Python, do Claude nem de chave de API.

- Na primeira vez, ele lê a biblioteca do cliente Steam deste PC e busca a duração de cada jogo no HowLongToBeat, um por vez. Numa biblioteca de ~3.000 jogos, isso leva cerca de uma hora. Depois, **Atualizar biblioteca** só busca os jogos novos.
- **Jogar na Steam** abre o jogo direto no cliente Steam.
- **Já joguei** marca jogos que você jogou fora da Steam (em outro console, antes de ter Steam...). A marcação fica salva no computador.
- Os dados ficam em `%APPDATA%\io.github.felipefares.estantesteam`.
- O instalador não é assinado: o Windows pode avisar que o editor é desconhecido. Clique em "Mais informações" e depois em "Executar assim mesmo".

### Compilar o app

Requer [Rust](https://rustup.rs), Node.js e, no Windows, as Visual Studio Build Tools com C++.

```powershell
cd app
npm install
npm run dev      # abre o app em modo de desenvolvimento
npm run build    # gera os instaladores em app/src-tauri/target/release/bundle
```

Testes: `cargo test` em `app/src-tauri`. Para comparar a leitura da Steam com a dos scripts Python e para fazer uma busca real no HowLongToBeat, use `cargo test -- --ignored`.

Para publicar uma versão, envie uma tag (`git tag v0.1.0 && git push --tags`): o GitHub Actions compila e anexa os instaladores à release.

## Scripts Python (versão web)

Os scripts abaixo geram os mesmos dados para a versão web (`site/`).

### Como funciona

Nada de chave de API nem login: tudo é lido do **cache local do cliente Steam** neste computador.

| Script | O que faz |
| --- | --- |
| `scripts/parse_steam.py` | Lê o cache binário da Steam (nome, tipo, tags, nota Metacritic, licenças): `appcache/appinfo/appinfo_00..ff.vdf` (formato v42, dos clientes desde dezembro de 2026) ou o antigo `appcache/appinfo.vdf`, mais o `packageinfo.vdf`. |
| `scripts/build_library.py` | Filtra os jogos da sua biblioteca (licenças próprias e da Família presentes em `librarycache`), sem demos, servidores de teste e trilhas sonoras, e junta as suas horas jogadas (`localconfig.vdf`). |
| `scripts/hltb.py` | Busca no HowLongToBeat a duração de cada jogo. Pode ser retomado: só busca o que ainda falta. |
| `scripts/merge.py` | Classifica cada jogo por estilo e mecânica a partir das tags da Steam e gera `site/games.json`. |
| `scripts/refresh.py` | Roda as quatro etapas em sequência. |

### Uso

Requer Python 3.10+ e o cliente Steam instalado, com a conta conectada pelo menos uma vez.

```powershell
pip install -r requirements.txt
python scripts/refresh.py
python -m http.server 8765 --directory site
```

Depois, abra http://localhost:8765.

A pasta da Steam e a conta são detectadas automaticamente: a pasta pelo registro do Windows, a conta pela entrada `MostRecent` de `config/loginusers.vdf`. Se houver mais de uma conta neste PC, ou se a Steam estiver num lugar incomum, use as variáveis `STEAM_PATH` e `STEAM_ACCOUNT` (a pasta numérica dentro de `Steam/userdata`).

### Como app de desktop do Claude

Publicado como artefato do Claude, o site pode ser instalado como app pelo Claude para desktop. Com o acesso ao computador permitido, ele ganha dois botões: **Jogar na Steam**, que abre `steam://rungameid/…`, e **Atualizar biblioteca**, que roda `scripts/refresh.py` e recarrega os dados. A pasta do projeto é configurável no próprio app.

## Avisos

- **Dados pessoais:** `data/` e `site/games.json` contêm a sua biblioteca e as suas horas de jogo. Por isso ficam fora do Git (`.gitignore`).
- **HowLongToBeat:** não tem API oficial. Este projeto usa a biblioteca comunitária [`howlongtobeatpy`](https://github.com/ScrappyCocco/HowLongToBeat-PythonAPI) e consulta um jogo por vez, com pausas. Respeite o site: não aumente o ritmo. Pedidos demais levam a bloqueios temporários (HTTP 429). Para uma biblioteca de ~3.000 jogos, a primeira busca leva cerca de uma hora.
- O pareamento com o HowLongToBeat é feito pelo nome (mais o ano de lançamento), então alguns jogos podem ser associados à versão errada.
- Jogos que são só multiplayer geralmente não têm tempo de campanha.
- O formato binário do cache da Steam não é documentado e pode mudar com atualizações do cliente.
