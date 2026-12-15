"""Look up HowLongToBeat for every game in data/library.json; cache in data/hltb.json (resumable)."""
import json, os, re, sys
from difflib import SequenceMatcher
from howlongtobeatpy import HowLongToBeat

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIB = os.path.join(ROOT, 'data', 'library.json')
OUT = os.path.join(ROOT, 'data', 'hltb.json')

STRIP = re.compile(r"\s*[-:–]?\s*\(?(game of the year|goty|definitive|complete|enhanced|remastered|director'?s cut|"
                   r"anniversary|deluxe|ultimate|gold|special|collector'?s|legendary|premium|standard)( edition)?\)?\s*$", re.I)


MIN_SIM = 0.62  # below this the name alone is too different: better no time than a wrong one


def clean(n):
    n = re.sub(r'[™®©]', '', n)
    return STRIP.sub('', n).strip()


def norm(n):
    return re.sub(r'[^a-z0-9]+', ' ', clean(n).lower()).strip()


def sim(a, b):
    """Case- and punctuation-insensitive similarity; a full prefix match (subtitle added) counts as close."""
    a, b = norm(a), norm(b)
    s = SequenceMatcher(None, a, b).ratio()
    if a and (b.startswith(a + ' ') or a.startswith(b + ' ')):
        s = max(s, 0.8)
    return s


def pick(results, game):
    if not results:
        return None
    best = None
    for r in results:
        if (r.json_content.get('game_type') or 'game') != 'game':  # skip DLCs and mods
            continue
        s = sim(game['name'], r.game_name)
        yr = r.json_content.get('release_world')
        if game.get('year') and yr and abs(int(yr) - game['year']) <= 1:
            s += 0.15
        if best is None or s > best[0]:
            best = (s, r)
    if best is None:
        return None
    s, r = best
    if s < 0.55 or sim(game['name'], r.game_name) < MIN_SIM:
        return None
    j = r.json_content
    h = lambda x: round(x / 3600, 1) if x else None
    return {'hltb_id': r.game_id, 'hltb_name': r.game_name, 'sim': round(sim(game['name'], r.game_name), 2),
            'main': h(j.get('comp_main')), 'plus': h(j.get('comp_plus')), 'full': h(j.get('comp_100')),
            'mp': h(j.get('invested_mp')), 'co': h(j.get('invested_co')),
            'user_score': j.get('review_score') or None}


def main():
    import time
    from howlongtobeatpy.HTMLRequests import HTMLRequests
    orig = HTMLRequests.send_website_get_auth_token
    tok = {'v': None, 't': 0}

    def cached(url, ua):  # reuse the auth token instead of fetching one per search
        if tok['v'] is None or time.time() - tok['t'] > 240:
            tok['v'], tok['t'] = orig(url, ua), time.time()
        return tok['v']
    HTMLRequests.send_website_get_auth_token = staticmethod(cached)

    games = json.load(open(LIB, encoding='utf-8'))
    cache = json.load(open(OUT, encoding='utf-8')) if os.path.exists(OUT) else {}
    recheck = '--recheck' in sys.argv  # look again at games with no match or a doubtful one
    cache = {k: v for k, v in cache.items()
             if not (v and v.get('error')) and not (recheck and (not v or v.get('sim', 1) < 0.7))}
    todo = [g for g in games if str(g['id']) not in cache]
    print(len(todo), 'to fetch', flush=True)
    for n, g in enumerate(todo, 1):
        res, wait = None, 15
        for attempt in range(5):
            try:
                res = HowLongToBeat(0).search(clean(g['name']), similarity_case_sensitive=False)
            except Exception:
                res = None
            if res is not None:
                break
            tok['v'] = None
            time.sleep(wait); wait *= 2
        cache[str(g['id'])] = pick(res, g) if res is not None else {'error': True}
        if n % 25 == 0:
            json.dump(cache, open(OUT, 'w', encoding='utf-8'), ensure_ascii=False)
            print(n, flush=True)
        time.sleep(0.7)
    json.dump(cache, open(OUT, 'w', encoding='utf-8'), ensure_ascii=False)
    print('done', sum(1 for v in cache.values() if v and v.get('main')), 'with main time', flush=True)


if __name__ == '__main__':
    main()
