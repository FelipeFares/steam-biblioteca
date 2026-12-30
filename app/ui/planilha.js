// Exportar para planilha: o que vai em cada coluna. O arquivo é feito pelo app (planilha.rs).
(function (root) {
  const { name: protonName } = root.Proton;
  const { PLAYED } = root.Escolha, { ENDED, iso } = root.Numeros;
  const day = ts => ts ? iso(new Date(ts * 1000)) : null;

  // names: the text of each status. Score, place and date only go when the app shows them too.
  const rows = (games, styles, marks, names, proton) => games.map(g => {
    const m = marks.get(g.i) || {}, played = PLAYED.has(m.status);
    return {
      id: g.i,
      jogo: g.n,
      status: names[m.status] || '',
      nota: played ? m.nota ?? null : null,
      quando: ENDED.has(m.status) && m.quando || null,
      onde: played ? m.onde || 'Steam' : '',
      jogou: g.p || null,
      ultima: day(g.u),
      campanha: g.h ?? null,
      completo: g.hf ?? null,
      metacritic: g.mc ?? null,
      steam: g.st ?? null,
      proton: protonName(proton.get(g.i)),
      estilo: styles[g.s][1],
      ano: g.y ?? null,
      chegou: day(g.d),
      marcas: [...g.m, ...g.w].join(', '),
    };
  });

  root.Planilha = { rows };
})(typeof window === 'undefined' ? globalThis : window);
