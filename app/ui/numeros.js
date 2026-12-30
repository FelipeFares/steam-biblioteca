// "Suas estatísticas": só contas, sem tocar na página.
(function (root) {
  const { PLAYED, statusOf } = root.Escolha;
  const TOP = 5;
  // fewer finished or dropped games than this say nothing about a style
  const HABIT = 3;
  const mean = a => a.length ? a.reduce((x, y) => x + y, 0) / a.length : null;

  // finished or dropped: the only statuses that have a date
  const ENDED = new Set(['zerei', 'abandonei']);
  const iso = d => [String(d.getFullYear()).padStart(4, '0'), d.getMonth() + 1, d.getDate()].map(x => String(x).padStart(2, '0')).join('-');
  const validDate = (v, today) => /^\d{4}-\d\d-\d\d$/.test(v || '') && v >= '1970' && v <= today;

  // When the game was finished or dropped, as far as the app can tell. The user can correct it.
  // The day of the click is only right for who was playing: the others may be years old.
  function dateFor(g, old, status, today) {
    if (!ENDED.has(status)) return null;
    if (old && ENDED.has(old.status)) return old.quando || null;
    const steam = g.u && !old?.onde ? iso(new Date(g.u * 1000)) : null;
    if (steam && validDate(steam, today)) return steam;
    return old?.status === 'jogando' ? today : null;
  }

  // The date to keep when the place changes: the one from Steam says nothing about another place.
  function placeDate(g, m, onde) {
    const steam = g.u ? iso(new Date(g.u * 1000)) : null;
    return onde && m.quando === steam ? null : m.quando || null;
  }

  // What was typed as dia/mês/ano: the date, '' for an empty field, null while it is no date.
  // The field of the browser follows the language of Windows, and would swap day and month.
  function typedDate(text, today) {
    const v = text.trim(), p = v.match(/^(\d\d?)[/.-](\d\d?)[/.-](\d{4})$/) || v.match(/^(\d\d)(\d\d)(\d{4})$/);
    if (!v || !p) return v ? null : '';
    const [d, m, y] = [+p[1], +p[2], +p[3]], t = new Date(y, m - 1, d);
    return t.getMonth() === m - 1 && t.getDate() === d && validDate(iso(t), today) ? iso(t) : null;
  }

  // [id, date] of the games without a date for which Steam knows the last time played
  function missingDates(games, marks, today) {
    return games.flatMap(g => {
      const m = marks.get(g.i);
      if (!m || m.quando || !ENDED.has(m.status)) return [];
      const d = dateFor(g, { onde: m.onde }, m.status, today);
      return d ? [[g.i, d]] : [];
    });
  }

  function stats(games, marks) {
    const n = { zerei: 0, abandonei: 0, jogando: 0, joguei: 0 };
    const styles = new Map();
    const style = s => styles.get(s) || styles.set(s, { s, zerei: 0, abandonei: 0, p: 0, n: 0 }).get(s);
    const notas = [], pairs = [], years = new Map();
    let horas = 0, campanha = 0, semData = 0;
    for (const g of games) {
      const s = statusOf(g, marks), nota = PLAYED.has(s) ? marks.get(g.i).nota : null, e = style(g.s);
      // the hours and the styles are only those of Steam: the other stores don't tell the style
      if (g.p > 0 && !g.lojas) { horas += g.p; e.p += g.p; e.n++; }
      if (s in n) n[s]++;
      if (ENDED.has(s)) {
        e[s]++;
        const ano = parseInt(marks.get(g.i).quando, 10);
        if (!ano) semData++;
        else {
          if (!years.has(ano)) years.set(ano, { ano, zerei: 0, abandonei: 0 });
          years.get(ano)[s]++;
        }
      }
      // the time that HowLongToBeat gives a multiplayer game is not a campaign
      if (s === 'zerei' && g.h && !g.mu && !g.mp) campanha += g.h;
      if (nota != null) {
        notas.push(nota);
        if (g.mc) pairs.push({ g, nota, d: nota * 10 - g.mc });
      }
    }
    const all = [...styles.values()];
    const estilos = all.filter(e => e.s != null && e.zerei + e.abandonei)
      .map(({ s, zerei, abandonei }) => ({ s, zerei, abandonei }))
      .sort((a, b) => b.zerei + b.abandonei - a.zerei - a.abandonei || b.zerei - a.zerei);
    const rate = e => e.abandonei / (e.zerei + e.abandonei);
    const larga = estilos.filter(e => e.abandonei > 1 && e.zerei + e.abandonei >= HABIT)
      .sort((a, b) => rate(b) - rate(a) || b.abandonei - a.abandonei)[0] || null;
    return {
      ...n, horas, campanha,
      notas: { n: notas.length, media: mean(notas) },
      critica: {
        n: pairs.length, dif: mean(pairs.map(x => x.d)),
        mais: pairs.filter(x => x.d > 0).sort((a, b) => b.d - a.d).slice(0, TOP),
        menos: pairs.filter(x => x.d < 0).sort((a, b) => a.d - b.d).slice(0, TOP),
      },
      estilos, larga, semData,
      anos: [...years.values()].sort((a, b) => b.ano - a.ano),
      porEstilo: all.filter(e => e.p > 0).map(({ s, p, n }) => ({ s, p, n })).sort((a, b) => b.p - a.p),
    };
  }

  root.Numeros = { stats, dateFor, placeDate, typedDate, missingDates, validDate, iso, ENDED };
})(typeof window === 'undefined' ? globalThis : window);
