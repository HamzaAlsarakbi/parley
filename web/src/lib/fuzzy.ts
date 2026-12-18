export interface Match {
  score: number;
  idx: number[];
}

export function fuzzy(query: string, text: string): Match | null {
  const q = query.toLowerCase().replace(/\s+/g, "");
  const t = text.toLowerCase();
  if (!q) return { score: 0, idx: [] };
  const at = t.indexOf(q);
  if (at >= 0) {
    return {
      score: 200 - at - t.length * 0.1,
      idx: [...q].map((_, i) => at + i)
    };
  }
  const idx: number[] = [];
  let score = 0;
  let from = 0;
  for (const ch of q) {
    const i = t.indexOf(ch, from);
    if (i < 0) return null;
    const prev = idx[idx.length - 1];
    score +=
      (prev !== undefined && i === prev + 1 ? 12 : 0) +
      (i === 0 || /[\s/_-]/.test(t[i - 1] ?? "") ? 8 : 0) -
      Math.min(i - from, 6);
    idx.push(i);
    from = i + 1;
  }
  const first = idx[0] ?? 0;
  const last = idx[idx.length - 1] ?? 0;
  if (last - first + 1 > q.length * 4) return null;
  return { score: score - t.length * 0.1, idx };
}

export interface Segment {
  text: string;
  hit: boolean;
}

export function segments(text: string, idx: readonly number[] | null | undefined): Segment[] {
  if (!idx || !idx.length) return text ? [{ text, hit: false }] : [];
  const on = new Set(idx);
  const out: Segment[] = [];
  for (let i = 0; i < text.length; i++) {
    const hit = on.has(i);
    const last = out[out.length - 1];
    if (last && last.hit === hit) last.text += text[i];
    else out.push({ text: text[i] ?? "", hit });
  }
  return out;
}
