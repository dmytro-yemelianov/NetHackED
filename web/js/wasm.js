// One-time initialization of the NetHackED wasm module, shared by all pages.
import init, * as wasm from '../pkg/nethacked_wasm.js';

let ready = null;

export function loadWasm() {
  if (!ready) ready = init().then(() => wasm);
  return ready;
}

// Dev mode (`?dev=1`) allows the `stage` action: session.step('stage', json).
export function enableDev(session) {
  if (new URLSearchParams(location.search).get('dev') === '1') session.setDev(true);
  return session;
}
