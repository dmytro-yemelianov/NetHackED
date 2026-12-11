// A direction key from the engine (C `getdir`: the keys of `sdir`, and `.`
// and `s` for self), not typed here: [engine direction name, dx, dy] or null.
import { wasm } from './env.js';

export const dirOf = (key) => JSON.parse(wasm.directionForKey(key));
