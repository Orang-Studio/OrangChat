export function scoreMatch(query: string, target: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const hay = target.toLowerCase();
  if (hay === q) return 1000;
  if (hay.startsWith(q)) return 800 - (hay.length - q.length);
  const idx = hay.indexOf(q);
  if (idx !== -1) {
    const boundary = idx === 0 || /[\s#\-_./]/.test(hay[idx - 1]!);
    return (boundary ? 650 : 500) - idx;
  }

  let qi = 0;
  let consecutive = 0;
  let score = 100;
  for (let hi = 0; hi < hay.length && qi < q.length; hi++) {
    if (hay[hi] === q[qi]) {
      qi += 1;
      consecutive += 1;
      score += consecutive * 8;
    } else {
      consecutive = 0;
    }
  }
  return qi === q.length ? score - (hay.length - q.length) * 0.25 : -1;
}

export function rankSwitcherItems<T extends { label: string; keywords: string; unread?: boolean }>(
  items: readonly T[],
  query: string,
): T[] {
  const q = query.trim();
  if (!q) {
    return [...items].sort((a, b) => Number(Boolean(b.unread)) - Number(Boolean(a.unread)));
  }

  const scored: { item: T; score: number }[] = [];
  for (const item of items) {
    const labelScore = scoreMatch(q, item.label);
    const keywordScore = scoreMatch(q, item.keywords);
    const best = Math.max(labelScore, keywordScore - 40);
    if (best >= 0) {
      scored.push({ item, score: best + (item.unread ? 25 : 0) });
    }
  }
  scored.sort((a, b) => b.score - a.score);
  return scored.map((entry) => entry.item);
}