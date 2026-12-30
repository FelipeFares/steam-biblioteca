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

  root.Proton = { group, name };
})(typeof window === 'undefined' ? globalThis : window);
