// Outras lojas: os jogos da Epic e da GOG. Só contas, sem tocar na página.
(function (root) {
  const NAMES = { epic: 'Epic', gog: 'GOG' };
  const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

  // f: {q, loja, so}. so: "" todos, "nova" os que faltam na Steam, "tem" os que ela também tem
  function filter(games, f) {
    const q = plain(f.q || '').trim();
    return games
      .filter(g => (!f.loja || g.loja === f.loja) && (!f.so || (f.so === 'tem') === (g.na_steam != null)) && (!q || plain(g.n).includes(q)))
      .sort((a, b) => a.n.localeCompare(b.n, 'pt') || a.loja.localeCompare(b.loja));
  }

  // "Epic", "Epic e GOG"
  const list = stores => (stores || []).map(s => NAMES[s] || s).sort().join(' e ');

  // What "Já tenho?" says when Steam doesn't have the game for sure; null when the other stores add nothing
  function verdict(x) {
    if (x.r === 'tem') return null;
    if (x.lojas?.length) return { as: 'sim', say: `✓ Você tem na ${list(x.lojas).replace(' e ', ' e na ')}` };
    if (x.r !== 'edicao' && x.edicoes?.length) return { as: 'talvez', say: `≈ Você tem outra edição na ${list(x.edicoes).replace(' e ', ' e na ')}` };
    return null;
  }

  root.Lojas = { NAMES, filter, list, verdict };
})(typeof window === 'undefined' ? globalThis : window);
