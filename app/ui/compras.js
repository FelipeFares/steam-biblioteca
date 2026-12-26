// "Já tenho?" e "Novos na estante": só contas, sem tocar na página.
(function (root) {
  const LINK = /store\.steampowered\.com\/(?:agecheck\/)?(app|sub|bundle)\/(\d+)(?:\/([^/?#\s"')\]]*))?/i;
  // what the store writes around the names, in English and in Portuguese
  const LABELS = new Set(['add', 'remove', 'add to cart', 'for my account', 'free', 'free to play', 'adicionar', 'remover', 'adicionar ao carrinho', 'para minha conta', 'para a minha conta', 'gratis', 'gratuito', 'coming soon', 'to be announced', 'em breve', 'a ser anunciada']);
  // "60% de desconto. Preço original: R$159,99..." too, but not "100% Orange Juice"
  const PRICE = /^-?\d+%($| off\b| de desconto\b)|^(R\$|US\$|\$|€|£)\s?\d|^\d+[.,]\d{2}\s?(€|\$|£)$/i;
  const MONTHS = 'january february march april may june july august september october november december janeiro fevereiro marco abril maio junho julho agosto setembro outubro novembro dezembro'.split(' ');

  // "Don't Starve", "Dont_Starve" -> "dontstarve": only to tell whether two names are the same
  const bare = s => s.normalize('NFD').replace(/[^\p{L}\p{N}]/gu, '').toLowerCase();
  const plain = s => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

  // "18/mai./2015", "May 18, 2015", "24/12/2026", "maio de 2026". Not a year alone: it may be a game
  function isDate(s) {
    const parts = plain(s).split(/[^\p{L}\p{N}]+/u).filter(x => x && x !== 'de'), year = parts.pop();
    return /^(19|20)\d\d$/.test(year) && parts.length > 0 && parts.every(x => /^\d\d?$/.test(x) || x.length > 2 && MONTHS.some(m => m.startsWith(x)));
  }

  function item(match, text) {
    const [, kind, id, slug] = match;
    let own = '';
    try { own = decodeURIComponent(slug || '').replace(/_/g, ' ').trim() } catch (e) {}
    // the text of a link can bring the date and the price along: it only counts when it is the same name
    const said = text.trim().replace(/\s+/g, ' ');
    const nome = bare(own) && bare(own) !== bare(said) ? own : said;
    return kind.toLowerCase() === 'app' ? { id: +id, nome: nome || 'Jogo ' + id } : { pacote: true, nome: nome || 'Pacote ' + id };
  }

  // a game that came with its number doesn't come again by name
  function unique(items) {
    const ids = new Set(), names = new Set(items.filter(x => x.id).map(x => bare(x.nome)));
    return items.filter(x => {
      const [seen, key] = x.id ? [ids, x.id] : [names, bare(x.nome)];
      return !seen.has(key) && seen.add(key);
    });
  }

  // links: [{href, text}] of what was copied from a store page
  const fromLinks = links => unique(links.flatMap(l => {
    const m = LINK.exec(l.href);
    return m ? [item(m, l.text)] : [];
  }));

  // The box shows only names, and two games can have the same one: `known` keeps, for each name, the
  // items that came from links. `rest` is what stays in the box when `items` arrive.
  function remember(known, items, rest) {
    const kept = new Set(rest.split('\n').map(x => x.trim()));
    for (const name of known.keys()) if (!kept.has(name)) known.delete(name);
    for (const x of items) known.set(x.nome, [...known.get(x.nome) || [], x]);
  }

  // Names or store addresses, one per line
  const fromText = (text, known) => unique(text.split('\n').flatMap(line => {
    const same = known?.get(line.trim());
    if (same) return same;
    const links = [...line.matchAll(new RegExp(LINK, 'gi'))];
    if (links.length) return links.map(m => item(m, ''));
    const nome = line.trim().replace(/^([-•*]|\d+[.)])\s+/, '');
    const skip = !bare(nome) || nome.length > 120 || /^\d{1,2}$/.test(nome) || PRICE.test(nome) || isDate(nome) || LABELS.has(plain(nome));
    return skip ? [] : [{ nome }];
  }));

  // Games that came into the library after `until` (Unix time) and still wait for an answer. Best rated first.
  const arrived = (games, marks, until) => {
    const quality = g => g.mc || (g.st || 0) * 0.85;
    return games
      .filter(g => g.d > until && !marks.get(g.i)?.status && !(g.p > 0))
      .sort((a, b) => quality(b) - quality(a));
  };

  // Unix time -> "hoje, 14h32", "ontem, 23h05", "3/11, 9h00" or "31/12/2025"
  function when(ts, now) {
    if (!ts) return '';
    const d = new Date(ts * 1000), day = x => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
    const ago = Math.round((day(now) - day(d)) / 864e5), date = `${d.getDate()}/${d.getMonth() + 1}`;
    if (ago > 1 && d.getFullYear() !== now.getFullYear()) return `${date}/${d.getFullYear()}`;
    return `${ago === 0 ? 'hoje' : ago === 1 ? 'ontem' : date}, ${d.getHours()}h${String(d.getMinutes()).padStart(2, '0')}`;
  }

  // Tells when to refresh alone. `read` takes the stamp of what was just read; `look`, called now and
  // then, answers true when Steam wrote something new and has stopped writing.
  function watcher() {
    let done, last;
    return {
      read(stamp) { done = last = stamp },
      look(stamp) {
        const calm = stamp === last;
        last = stamp;
        return calm && stamp !== done;
      },
    };
  }

  root.Compras = { fromLinks, fromText, remember, arrived, when, watcher };
})(typeof window === 'undefined' ? globalThis : window);
