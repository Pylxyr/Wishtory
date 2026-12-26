// The longest things that can really stand on the page, put in through the mock.
export const hardest = (game) => `(() => {
  const FEATURED = {
    genshin: { character: ['10000054', '10000005-507'], weapon: ['15514', '14502'] },
    star_rail: { character: ['1414', '1213', '1513', '1512', '1405'], weapon: ['23033', '24006', '23042', '23025'] },
    zenless: { character: ['1531', '1381', '1301', '1431', '1531x'], weapon: ['14153', '14158', '14124', '14143'] }
  }['${game}'];
  window.__wishtoryMock = {
    get_banners: async (_a, real) => {
      const list = await real(), now = Date.now(), on = (b) => Date.parse(b.start) <= now && now < Date.parse(b.end);
      for (const [pool, ids] of Object.entries(FEATURED)) {
        const mine = list.banners.filter((b) => b.pool === pool && on(b));
        const share = Math.ceil(ids.length / mine.length);
        mine.forEach((b, i) => { b.featured_5 = ids.slice(i * share, (i + 1) * share); b.name = i ? 'To the Looking-Glass the Mademoiselle Said / Starry Night\\'s Whispers' : 'The Northerly Wind\\'s Song of Triumph / The Lone Light Knocks at Night'; });
      }
      return list;
    },
    get_pity: async (_a, real) => (await real()).map((p, i) => {
      const five = p.recent_fives[0] ?? { time: '2026-01-01 00:00:00', outcome: null };
      const names = ['忍法帖•繚乱破魔', '神里綾華', '静水流転の輝き', '丹恒•騰荒'];
      return { ...p, five_stars: 1234, total: 98765, recent_fives: names.map((name, k) => ({ ...five, item_id: '', name, pity: p.hard_pity, at_least: k === 3, outcome: ['win', 'loss', 'guaranteed', null][k] })) };
    })
  };
})();`;
