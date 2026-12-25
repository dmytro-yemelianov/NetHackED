// A new game's session: the seed, the ruleset and the form's choices. The hall (hall.js) makes the
// same sessions to show who each hero will be, so one seed serves the whole choice.
import { wasm, BASE, params } from './env.js';
import { state } from './state.js';
import { STR, ROLES, PETS } from './strings.js';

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

export function makeSession(roleIdx, bytes) {
  const [role, race] = ROLES[roleIdx], pet = PETS[state.pet];
  const s = bytes
    ? wasm.WasmGameSession.newWithPackPet(seedNow(), role, race, STR.hero, pet, wasm.WasmPack.fromNhpack(bytes))
    : wasm.WasmGameSession.new_with_pet(seedNow(), role, race, STR.hero, pet);
  if (params.get('lang') === 'uk') s.set_locale('uk');
  return s;
}
