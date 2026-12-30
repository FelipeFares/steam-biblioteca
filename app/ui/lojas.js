// Outras lojas: os jogos da Epic e da GOG. Só contas, sem tocar na página.
(function (root) {
  const NAMES = { steam: 'Steam', epic: 'Epic', gog: 'GOG' };
  const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

  const key = s => plain(s).replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

  // Joins the other stores to the Steam library. A game that Steam also has stays as Steam's:
  // `also` says which stores have it too, by Steam's id. The others become rows of the same list,
  // one for each name, whatever the number of stores. saved(i): there is a mark or a time under i.
  function join(games, saved) {
    const also = new Map(), groups = new Map();
    for (const g of games) {
      const [map, k] = g.na_steam != null ? [also, g.na_steam] : [groups, key(g.n) || g.n];
      if (!map.has(k)) map.set(k, []);
      map.get(k).push(g);
    }
    const rows = [...groups.values()].map(L => {
      // what was saved stays with the game when it arrives in another store
      const own = L.find(g => saved(g.i)) || L[0], time = L.find(g => g.h || g.hf) || own, first = k => L.find(g => g[k])?.[k] ?? null;
      return {
        i: own.i, n: L[0].n, s: null, m: [], w: [], y: first('y'), nota: first('nota'), p: Math.max(...L.map(g => g.p || 0)),
        h: time.h, hp: time.hp, hf: time.hf, hn: time.hn, mu: time.mu, b: L.every(g => g.b), lojas: L,
      };
    });
    return { rows, also };
  }

  // The stores of a game of the list
  const of = (g, also) => g.lojas ? g.lojas.map(x => x.loja) : ['steam', ...(also.get(g.i) || []).map(x => x.loja)];

  // want: '' all, the name of a store, "fora" what Steam doesn't have, "mais" what more than one store has
  function inStore(g, also, want) {
    if (!want) return true;
    if (want === 'fora') return !!g.lojas;
    const L = of(g, also);
    return want === 'mais' ? new Set(L).size > 1 : L.includes(want);
  }

  // Another edition, or another name, is worth telling
  const sameName = (a, b) => key(a) === key(b);

  // A store may have the game twice, in two editions: the one with the very name speaks for it
  function onePerStore(games, name) {
    const L = [...(games || [])].sort((a, b) => sameName(b.n, name) - sameName(a.n, name));
    return L.filter((g, k) => L.findIndex(x => x.loja === g.loja) === k).sort((a, b) => a.loja.localeCompare(b.loja));
  }

  // "Epic", "Epic e GOG", "Steam, Epic e GOG"
  const join3 = L => L.join(', ').replace(/, ([^,]*)$/, ' e $1');
  const list = stores => join3([...new Set(stores || [])].map(s => NAMES[s] || s).sort((a, b) => (b === 'Steam') - (a === 'Steam') || a.localeCompare(b)));

  // What "Já tenho?" says when Steam doesn't have the game for sure; null when the other stores add nothing
  function verdict(x) {
    if (x.r === 'tem') return null;
    if (x.lojas?.length) return { as: 'sim', say: `✓ Você tem na ${list(x.lojas).replace(' e ', ' e na ')}` };
    if (x.r !== 'edicao' && x.edicoes?.length) return { as: 'talvez', say: `≈ Você tem outra edição na ${list(x.edicoes).replace(' e ', ' e na ')}` };
    return null;
  }

  root.Lojas = { NAMES, join, of, inStore, sameName, onePerStore, plain, list, verdict };
})(typeof window === 'undefined' ? globalThis : window);
