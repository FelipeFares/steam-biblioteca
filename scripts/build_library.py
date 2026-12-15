"""Build data/library.json: games in the local Steam library (owned + Family) with tags, genres, Metacritic."""
import json, os, re
from steam_paths import steam_path, account_id

STEAM = steam_path()
ACCOUNT = account_id(STEAM)
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(ROOT, 'data')

GENRES = {1: 'Ação', 2: 'Estratégia', 3: 'RPG', 4: 'Casual', 9: 'Corrida', 18: 'Esportes', 23: 'Indie',
          25: 'Aventura', 28: 'Simulação', 29: 'MMO', 37: 'Gratuito', 70: 'Acesso antecipado'}
BAD = re.compile(r'(public test|test server|experimental server|dedicated server|technical test|\bbeta\b|playtest|'
                 r'test environment|\bPTS\b|\bsdk\b|soundtrack|benchmark)', re.I)


def text_vdf(s):
    """Tiny parser for text KeyValues."""
    tok = re.findall(r'"((?:[^"\\]|\\.)*)"|([{}])', s)
    def parse(i):
        out = {}
        while i < len(tok):
            q, b = tok[i]
            if b == '}':
                return out, i + 1
            k = q; i += 1
            q2, b2 = tok[i]
            if b2 == '{':
                v, i = parse(i + 1)
            else:
                v = q2; i += 1
            out[k] = v
        return out, i
    return parse(0)[0]


def playtimes():
    p = os.path.join(STEAM, 'userdata', ACCOUNT, 'config', 'localconfig.vdf')
    try:
        v = text_vdf(open(p, encoding='utf-8', errors='replace').read())
        apps = v['UserLocalConfigStore']['Software']['Valve']['Steam']['apps']
    except Exception as e:
        print('playtime unavailable', e); return {}
    return {k: int(x.get('Playtime', 0) or 0) for k, x in apps.items() if isinstance(x, dict)}


def lst(d):
    return [d[k] for k in sorted(d, key=int)] if isinstance(d, dict) else []


def main():
    raw = json.load(open(os.path.join(D, 'raw.json'), encoding='utf-8'))
    apps, pkgs = raw['apps'], raw['packages']
    tp = os.path.join(D, 'tags.json')
    if not os.path.exists(tp):  # public list of Steam tag names
        import urllib.request
        with urllib.request.urlopen('https://store.steampowered.com/tagdata/populartags/english', timeout=30) as r:
            open(tp, 'wb').write(r.read())
    tagnames = {t['tagid']: t['name'] for t in json.load(open(tp, encoding='utf-8'))}
    in_pkg = {str(x) for p in pkgs.values() for x in lst(p.get('appids') or {})}
    libcache = set(os.listdir(os.path.join(STEAM, 'appcache', 'librarycache')))
    pt = playtimes()
    games = []
    for k, v in apps.items():
        c = v.get('common', {})
        if c.get('type', '').lower() != 'game' or k not in in_pkg or k not in libcache:
            continue
        name = (c.get('name') or '').replace('\u2122', '').replace('\u00ae', '').replace('\ufffd', '').strip()
        if not name or BAD.search(name):
            continue
        rel = c.get('original_release_date') or c.get('steam_release_date')
        games.append({
            'id': int(k), 'name': name,
            'tags': [tagnames.get(int(t), str(t)) for t in lst(c.get('store_tags') or {})][:20],
            'genres': [GENRES.get(int(g), str(g)) for g in lst(c.get('genres') or {})],
            'mc': int(c['metacritic_score']) if c.get('metacritic_score') else None,
            'steam_pct': int(c['review_percentage']) if c.get('review_percentage') else None,
            'year': int(__import__('time').gmtime(int(rel)).tm_year) if rel else None,
            'played_min': pt.get(k, 0),
            'cat': sorted(int(x.split('_')[1]) for x in (c.get('category') or {}) if x.startswith('category_')),
        })
    games.sort(key=lambda g: g['name'].lower())
    json.dump(games, open(os.path.join(D, 'library.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=0)
    print(len(games), 'games;', sum(1 for g in games if g['mc']), 'with Metacritic;',
          sum(1 for g in games if g['played_min']), 'played')


if __name__ == '__main__':
    main()
