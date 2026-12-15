# Minha estante Steam

Um site, que também roda como app de desktop do Claude, para explorar a sua biblioteca Steam inteira, incluindo os jogos da Família Steam. Ele cruza a **duração** de cada jogo (HowLongToBeat) com a **nota no Metacritic** e agrupa tudo por **estilo e mecânica**.

O que o site mostra:

- um gráfico de nota × horas para zerar, com os quadrantes "curtos e aclamados", "épicos aclamados" e assim por diante;
- os seus jogos divididos em 21 estilos (soulslike/metroidvania, roguelike, JRPG, estratégia...), com a nota média e a campanha típica de cada um;
- sugestões do que jogar a seguir, entre os jogos que você nunca abriu;
- uma lista completa com filtros por estilo, mecânica, duração, nota e "já joguei".

## Como funciona

Nada de chave de API nem login: tudo é lido do **cache local do cliente Steam** neste computador.

| Script | O que faz |
| --- | --- |
| `scripts/parse_steam.py` | Lê os arquivos binários `appcache/appinfo.vdf` e `packageinfo.vdf` da Steam (nome, tipo, tags, nota Metacritic, licenças). |
| `scripts/build_library.py` | Filtra os jogos da sua biblioteca (licenças próprias e da Família presentes em `librarycache`), sem demos, servidores de teste e trilhas sonoras, e junta as suas horas jogadas (`localconfig.vdf`). |
| `scripts/hltb.py` | Busca no HowLongToBeat a duração de cada jogo. Pode ser retomado: só busca o que ainda falta. |
| `scripts/merge.py` | Classifica cada jogo por estilo e mecânica a partir das tags da Steam e gera `site/games.json`. |
| `scripts/refresh.py` | Roda as quatro etapas em sequência. |

## Uso

Requer Python 3.10+ e o cliente Steam instalado, com a conta conectada pelo menos uma vez.

```powershell
pip install -r requirements.txt
python scripts/refresh.py
python -m http.server 8765 --directory site
```

Depois, abra http://localhost:8765.

A pasta da Steam e a conta são detectadas automaticamente: a pasta pelo registro do Windows, a conta pela entrada `MostRecent` de `config/loginusers.vdf`. Se houver mais de uma conta neste PC, ou se a Steam estiver num lugar incomum, use as variáveis `STEAM_PATH` e `STEAM_ACCOUNT` (a pasta numérica dentro de `Steam/userdata`).

## Como app de desktop

Publicado como artefato do Claude, o site pode ser instalado como app pelo Claude para desktop. Com o acesso ao computador permitido, ele ganha dois botões: **Jogar na Steam**, que abre `steam://rungameid/…`, e **Atualizar biblioteca**, que roda `scripts/refresh.py` e recarrega os dados. A pasta do projeto é configurável no próprio app.

## Avisos

- **Dados pessoais:** `data/` e `site/games.json` contêm a sua biblioteca e as suas horas de jogo. Por isso ficam fora do Git (`.gitignore`).
- **HowLongToBeat:** não tem API oficial. Este projeto usa a biblioteca comunitária [`howlongtobeatpy`](https://github.com/ScrappyCocco/HowLongToBeat-PythonAPI) e consulta um jogo por vez, com pausas. Respeite o site: não aumente o ritmo. Pedidos demais levam a bloqueios temporários (HTTP 429). Para uma biblioteca de ~3.000 jogos, a primeira busca leva cerca de uma hora.
- O pareamento com o HowLongToBeat é feito pelo nome (mais o ano de lançamento), então alguns jogos podem ser associados à versão errada.
- Jogos que são só multiplayer geralmente não têm tempo de campanha.
- O formato binário do cache da Steam não é documentado e pode mudar com atualizações do cliente.
