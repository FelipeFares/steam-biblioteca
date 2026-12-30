// As notas do ProtonDB: como os jogos rodam no Linux e no Steam Deck, segundo quem joga neles.
(function (root) {
  const TIERS = new Map([
    ['native', ['Nativo', 'bem']],
    ['platinum', ['Platina', 'bem']],
    ['gold', ['Ouro', 'bem']],
    ['silver', ['Prata', 'ajustes']],
    ['bronze', ['Bronze', 'ajustes']],
    ['borked', ['Não roda', 'nao']],
  ]);

  // "sem": nobody reported, too few did ("pending"), or it was not asked for yet
  const name = tier => TIERS.get(tier)?.[0] || '';
  const group = tier => TIERS.get(tier)?.[1] || 'sem';

  // What the badge says to whoever points at it
  const MEANS = {
    bem: t => `${t}. Roda bem no Steam Deck e no Linux`,
    ajustes: t => `${t}. Roda com problemas no Steam Deck e no Linux`,
    nao: t => `${t} no Steam Deck nem no Linux`,
  };
  const about = tier => name(tier) && `ProtonDB: ${MEANS[group(tier)](name(tier))}`;

  root.Proton = { group, name, about };
})(typeof window === 'undefined' ? globalThis : window);
