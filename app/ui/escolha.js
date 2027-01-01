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

  // o: {max: hours or null, style: index or -1, noScore: bool, day: string, seen: Set of ids,
  //     fits: a test that the game must also pass, or null}
  function choose(games, marks, nStyles, o) {
    const t = taste(games, marks, nStyles), known = usual(t);
    const pool = games.filter(g => {
      if (!candidate(g, marks) || o.seen?.has(g.i)) return false;
      if (o.style >= 0 && g.s !== o.style) return false;
      if (o.fits && !o.fits(g)) return false;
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

  // Games started on Steam and not finished, with how much is left. By time left, or ('parados') by time without playing.
  // Below a quarter it was only a taste, and near the end, without a status, most likely finished: that is for the
  // review to ask. Whoever says "jogando" stays, even a little past the usual time.
  function almost(games, marks, order) {
    const out = [];
    for (const g of games) {
      const m = marks.get(g.i) || {}, s = m.status || '';
      if (!(g.p > 0 && g.h) || g.mp || g.mu || m.onde || !['', 'quero', 'jogando'].includes(s)) continue;
      const part = g.p / g.h;
      if (s === 'jogando' ? part > 1.5 : part < 0.25 || part >= 0.9) continue;
      out.push({ g, left: Math.max(0, g.h - g.p), done: Math.min(1, part) });
    }
    const near = (a, b) => a.left - b.left || b.done - a.done;
    return out.sort(order === 'parados' ? (a, b) => (a.g.u || Infinity) - (b.g.u || Infinity) || near(a, b) : near);
  }

  // How long since the game was last played (Unix time).
  function idle(u, now) {
    if (!u) return '';
    const d = new Date(u * 1000), at = x => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate());
    const days = Math.round((at(now) - at(d)) / 864e5);
    if (days <= 0) return 'Você jogou hoje';
    if (days === 1) return 'Você jogou ontem';
    const months = (now.getFullYear() - d.getFullYear()) * 12 + now.getMonth() - d.getMonth() - (now.getDate() < d.getDate() ? 1 : 0);
    if (months < 1) return `Você jogou há ${days} dias`;
    const years = Math.floor(months / 12);
    return 'Parado há ' + (years ? years + (years === 1 ? ' ano' : ' anos') : months + (months === 1 ? ' mês' : ' meses'));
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

  root.Escolha = { PLAYED, statusOf, played, candidate, taste, usual, luck, choose, toReview, hint, almost, idle, toComplete };
})(typeof window === 'undefined' ? globalThis : window);
