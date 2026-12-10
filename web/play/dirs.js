// Direction keys from the engine's generated table (C sdir), not typed here.
import { wasm } from './env.js';

// key -> [engine direction name, dx, dy]
export const DIRS = Object.fromEntries(JSON.parse(wasm.direction_keys_json()).map(([k, name, dx, dy]) => [k, [name, dx, dy]]));

// getdir "self" keys (C NHKF_GETDIR_SELF, NHKF_GETDIR_SELF2). Not in the generated table yet.
export const SELF_KEYS = ['.', 's'];
