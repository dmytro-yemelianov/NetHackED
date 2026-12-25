// What a new game starts with: the seed, the ruleset and the clock. The choice (choice.js) and the
// hall (hall.js) read the same seed, so one serves them all.
import { BASE, params } from './env.js';

const packId = params.get('pack');
let seed = null, pack = null;

// The seed of the game to come; `forgetSeed` when it began.
export function seedNow() {
  seed ??= BigInt(params.get('seed') || Math.floor(Math.random() * 2 ** 31));
  return seed;
}
export function forgetSeed() { seed = null; }

// The bytes of the ruleset the URL names, fetched once; null for the game's own.
export function packBytes() {
  if (!packId) return Promise.resolve(null);
  pack ??= (async () => {
    const index = await (await fetch(`${BASE}packs/index.json`)).json();
    const entry = index.find((p) => p.id === packId);
    if (!entry) throw new Error(`unknown pack "${packId}"`);
    return new Uint8Array(await (await fetch(`${BASE}packs/${entry.file}`)).arrayBuffer());
  })();
  pack.catch(() => { pack = null; }); // the next try fetches again
  return pack;
}

// The session starts at the host's local time (C `getlt`): the engine's lines
// of the moon and of Friday the 13th.
export function startClock(session) {
  const now = Math.floor(Date.now() / 1000) - new Date().getTimezoneOffset() * 60;
  return JSON.parse(session.startClockJson(now));
}
