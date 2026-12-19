// What the engine drew over the map for a moment (a ray's path), laid over its
// screen. Drawn by the effect's squares, never by its variant: an effect that
// has `squares` is drawn, so a new kind needs no change here.
// `effects_json` is [{"Kind": {"squares": [[{x, y}, {ch, kind, color, pet}], ...]}}];
// the screen's cells are [ch, kind, color, pet].
export function withEffects(rows, session) {
  if (!session.effects_json) return rows;
  const effects = JSON.parse(session.effects_json());
  if (!effects.length) return rows;
  const out = rows.map((row) => row.slice());
  for (const effect of effects) {
    for (const body of Object.values(effect)) {
      for (const [at, c] of body.squares ?? []) {
        if (out[at.y] && out[at.y][at.x]) out[at.y][at.x] = [c.ch, c.kind, c.color, c.pet];
      }
    }
  }
  return out;
}
