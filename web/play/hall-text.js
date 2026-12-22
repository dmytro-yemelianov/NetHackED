// The hall of heroes as data for the view: no page, no engine.

export const WIDE = 68; // letters that fit the panel at its smallest

const cut = (text) => (text.length > WIDE ? `${text.slice(0, WIDE - 1)}…`.replace('…', '.') : text);

// A hero of the hall from the first scene of the game they would begin.
export function hallHero(scene, name) {
  const { face = null, hands } = scene.hero;
  const pet = (scene.creatures ?? []).find((c) => c.pet)?.look ?? null;
  return {
    face, pet, name, main: hands?.main ?? null, off: hands?.off ?? null,
    lines: (scene.hud?.status ?? []).map((l) => cut(l.replace(/^.*?( — | the )/, '').replace(/\s+/g, ' ').trim())),
  };
}

// The panel's last lines: the keys, a refused save's reason, the saved games.
export function hallHints(str, pet, saved, message) {
  const games = saved.map((name, i) => `${i + 1} ${str.cont}: ${name}`).join('   ');
  return [str.hallKeys(pet), message, games].filter(Boolean).map(cut);
}

// What a key does before the portraits: { go: hero }, { take: hero }, or null for the form's own.
export function hallAct(key, at, n) {
  if (key === 'ArrowLeft' || key === 'ArrowRight') return { go: (at + (key === 'ArrowLeft' ? n - 1 : 1)) % n };
  if (key === 'Home' || key === 'End') return { go: key === 'Home' ? 0 : n - 1 };
  // Not the space: it goes through the messages of the game before.
  if (key === 'Enter') return { take: at };
  if (key === '*') return { take: Math.floor(Math.random() * n) };
  const i = key.length === 1 ? key.charCodeAt(0) - 97 : -1;
  return i >= 0 && i < n ? { take: i } : null;
}
