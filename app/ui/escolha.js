// "O que jogo hoje?" e a revisão rápida: só contas, sem tocar na página.
(function (root) {
  const PLAYED = new Set(['jogando', 'joguei', 'zerei', 'abandonei']);
  const statusOf = (g, marks) => marks.get(g.i)?.status || '';
  const played = (g, marks) => g.p > 0 || PLAYED.has(statusOf(g, marks));
  // the user's own status wins over Steam hours: a game opened for ten minutes can still be "quero jogar"
  const candidate = (g, marks) => {
    const s = statusOf(g, marks);
    return s === 'quero' || (!s && !(g.p > 0));
  };

  // How much the user likes each style, from -1 to 1. Hours count on a log scale, so that one
  // endless game doesn't decide everything.
  function taste(games, marks, nStyles) {
    const t = Array(nStyles).fill(0);
    for (const g of games) {
      const m = marks.get(g.i) || {};
      let v = g.p > 0 ? Math.log2(1 + g.p) : 0;
      if (PLAYED.has(m.status)) {
        if (m.nota != null) v += (m.nota - 5) * 1.5;
        if (m.status === 'zerei') v += 2;
        if (m.status === 'abandonei') v -= 3;
      } else if (m.status === 'ignorar') v -= 1;
      t[g.s] += v;
    }
    const max = Math.max(1, ...t.map(Math.abs));
    return t.map(v => v / max);
  }

  // The styles the user plays most: the third suggestion comes from outside them.
  const usual = t => new Set(t.map((v, s) => [v, s]).filter(x => x[0] > 0).sort((a, b) => b[0] - a[0]).slice(0, 5).map(x => x[1]));

  // The same number all day for a game, so the picks change from day to day but not at each redraw.
  function luck(id, day) {
    let h = 2166136261;
    for (const c of id + '|' + day) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
    h = Math.imul(h ^ (h >>> 15), 2246822507);
    return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
  }

  // o: {max: hours or null, style: index or -1, noScore: bool, day: string, seen: Set of ids}
  function choose(games, marks, nStyles, o) {
    const t = taste(games, marks, nStyles), known = usual(t);
    const pool = games.filter(g => {
      if (!candidate(g, marks) || o.seen?.has(g.i)) return false;
      if (o.style >= 0 && g.s !== o.style) return false;
      // the time that HowLongToBeat gives a multiplayer game is not how long it takes to finish
      if (o.max && (g.mu || !(g.h && g.h <= o.max))) return false;
      return g.mc || statusOf(g, marks) === 'quero' || (o.noScore && g.st);
    }).map(g => {
      const want = statusOf(g, marks) === 'quero';
      const quality = g.mc || (g.st ? g.st * 0.85 : 65);
      return { g, want, out: !known.has(g.s), score: quality + 12 * t[g.s] + (want ? 15 : 0) + (o.max ? 6 * g.h / o.max : 0) + 8 * luck(g.i, o.day) };
    }).sort((a, b) => b.score - a.score);
    const picks = [];
    const take = ok => {
      const i = pool.findIndex(ok);
      if (i >= 0) picks.push(pool.splice(i, 1)[0]);
      return i >= 0;
    };
    const any = () => true, other = x => !picks.some(p => p.g.s === x.g.s);
    if (o.style >= 0) for (let i = 0; i < 3; i++) take(any);
    else {
      take(x => !x.out) || take(any);
      take(x => !x.out && other(x)) || take(other) || take(any);
      if (take(x => x.out && other(x))) picks[picks.length - 1].change = true;
      else take(other) || take(any);
    }
    return { picks, left: pool.length };
  }

  // Games opened on Steam, or marked only "já joguei", that still lack a real status. Most played first.
  const toReview = (games, marks) => games
    .filter(g => { const s = statusOf(g, marks); return s === 'joguei' || (!s && g.p > 0); })
    .sort((a, b) => b.p - a.p || (b.mc || 0) - (a.mc || 0));

  // What the hours suggest. Only a hint: nothing is saved without the user's click.
  function hint(g) {
    if (!(g.p > 0)) return '';
    if (g.h && !g.mp) return g.p >= g.h * 0.9 ? 'zerei' : g.p < Math.min(1, g.h * 0.2) ? 'quero' : '';
    return '';
  }

  // Games without a time that the user hasn't settled yet, leaving out the ones (b) still to be searched. The ones that could be suggested come
  // first, then the multiplayer-only ones, which rarely have a time, then the ones already played.
  const toComplete = (games, marks, times) => {
    const quality = g => g.mc || (g.st || 0) * 0.85;
    const group = g => statusOf(g, marks) === 'quero' ? 0 : !candidate(g, marks) ? 3 : g.mp ? 2 : 1;
    return games
      .filter(g => !g.h && !g.b && !times.has(g.i) && statusOf(g, marks) !== 'ignorar')
      .sort((a, b) => group(a) - group(b) || quality(b) - quality(a));
  };

  root.Escolha = { PLAYED, statusOf, played, candidate, taste, usual, luck, choose, toReview, hint, toComplete };
})(typeof window === 'undefined' ? globalThis : window);
