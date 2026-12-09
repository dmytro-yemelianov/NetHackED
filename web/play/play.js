// NetHackED clean terminal: an 80x24 NetHack-style screen driven only by the
// keyboard. Line 0 is the message line, lines 1-21 the map, 22-23 status.
// URL options: ?pack=<bundled pack id>  ?lang=uk  ?seed=<n>

import { wasm, BASE, term, pixel, params, LANG } from './env.js';
import { state } from './state.js';
import { COLS, STR, ROLES, HELP } from './strings.js';
import { draw } from './draw.js';
const { WasmGameSession, WasmPack } = wasm;

const DIRS = { h: 'west', j: 'south', k: 'north', l: 'east', y: 'northwest', u: 'northeast', b: 'southwest', n: 'southeast' };
const ARROWS = { ArrowLeft: 'h', ArrowDown: 'j', ArrowUp: 'k', ArrowRight: 'l' };

// Item commands: key -> [action, verb for the prompt].
const ITEM_CMDS = Object.fromEntries(
  Object.entries({ e: 'eat', q: 'quaff', r: 'read', w: 'wield', d: 'drop', a: 'apply', R: 'rub', S: 'sacrifice' })
    .map(([k, action]) => [k, [action, STR.verbs[action]]]),
);
const DIR_CMDS = { x: ['cast', 'cast'], z: ['zap', 'zap'], f: ['fire', 'fire'], F: ['kick', 'kick'] };

function pushEvents(res) {
  if (!res) return;
  const texts = (res.last_events || []).filter((e) => e.LogMessage).map((e) => e.LogMessage.text);
  state.messages = [];
  // Pack messages into 80-column lines, leaving room for --More--.
  let line = '';
  for (const t of texts) {
    if (!line) line = t;
    else if ((line + '  ' + t).length <= COLS - STR.more.length) line += '  ' + t;
    else { state.messages.push(line); line = t; }
  }
  if (line) state.messages.push(line);
  state.message = state.messages.length === 1 ? state.messages.shift() : '';
  if (res.is_game_over) {
    state.mode = 'over';
    state.messages.push(STR.die);
  }
}

function act(action, arg = null) {
  const res = JSON.parse(state.session.step(action, arg));
  if (res.error) {
    state.message = res.error;
    return;
  }
  pushEvents(res);
}

function inventory() {
  try {
    return JSON.parse(state.session.get_inventory_json());
  } catch {
    return [];
  }
}

function invLines(title) {
  const items = inventory();
  if (!items.length) return [title, '', STR.empty, '', STR.anyKey];
  return [
    title,
    '',
    ...items.map((it) => {
      const letter = String.fromCharCode(97 + it.index);
      const buc = STR.buc[it.buc] || '';
      const ench = it.enchantment ? `${it.enchantment > 0 ? '+' : ''}${it.enchantment} ` : '';
      const cost = it.unpaid_cost ? STR.unpaid(it.unpaid_cost) : '';
      return `${letter} - ${buc}${ench}${it.display_name || it.name}${cost}`;
    }),
    '',
    STR.anyKey,
  ];
}

function itemPrompt(action, verb) {
  const items = inventory();
  if (!items.length) {
    state.message = STR.nothingTo(verb);
    return;
  }
  const last = String.fromCharCode(96 + items.length);
  state.message = STR.whatTo(verb, last);
  state.mode = 'item';
  state.pending = { action, verb, count: items.length };
}

function dirPrompt(action) {
  state.message = STR.direction;
  state.mode = 'dir';
  state.pending = { action };
}

async function newGame(roleIdx) {
  const [role, race, label] = ROLES[roleIdx];
  state.roleLabel = label;
  const seed = BigInt(params.get('seed') || Math.floor(Math.random() * 2 ** 31));
  const packId = params.get('pack');
  try {
    if (packId) {
      const index = await (await fetch(`${BASE}packs/index.json`)).json();
      const entry = index.find((p) => p.id === packId);
      if (!entry) throw new Error(`unknown pack "${packId}"`);
      const bytes = new Uint8Array(await (await fetch(`${BASE}packs/${entry.file}`)).arrayBuffer());
      state.session = WasmGameSession.newWithPack(seed, role, race, STR.hero, WasmPack.fromNhpack(bytes));
    } else {
      state.session = WasmGameSession.new_with_character(seed, role, race, STR.hero);
    }
  } catch (e) {
    state.session = WasmGameSession.new_with_character(seed, role, race, STR.hero);
    state.message = STR.packFail(e.message || e);
    state.packLabel = '';
  }
  if (params.get('lang') === 'uk') state.session.set_locale('uk');
  state.messages = [];
  if (!state.message) {
    const align = LANG === 'uk' ? state.session.get_localized_alignment() : state.session.get_player_alignment();
    state.message = STR.welcome(STR.hero, align, label);
  }
  state.mode = 'play';
}

// F2 / F3 / F4: display system, palette, visual effects (pixel renderer only).
function onDisplayKey(key) {
  if (!pixel) return false;
  const label = key === 'F2' ? pixel.cycleSystem() : key === 'F3' ? pixel.cyclePalette() : key === 'F4' ? pixel.cycleEffects() : null;
  if (label === null) return false;
  try { localStorage.setItem('nethacked.pixel', JSON.stringify(Array.from(pixel.state()))); } catch { /* storage unavailable */ }
  if (state.mode !== 'pick') state.message = label;
  draw();
  return true;
}

function onKey(e) {
  if (e.target.closest?.('.project-links a')) return;
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (onDisplayKey(e.key)) {
    e.preventDefault();
    return;
  }
  const key = ARROWS[e.key] || e.key;
  if (key.length > 1 && key !== 'Escape' && key !== 'Enter') return;
  e.preventDefault();

  if (state.mode === 'pick') {
    const i = key === '*' ? Math.floor(Math.random() * ROLES.length) : key.charCodeAt(0) - 97;
    if (i >= 0 && i < ROLES.length && key.length === 1) {
      newGame(i).then(draw);
    }
    return;
  }

  if (state.messages.length) {
    // --More--: any key advances.
    state.messages.shift();
    if (!state.messages.length && state.mode === 'over') {
      state.mode = 'pick';
      state.session = null;
    }
    draw();
    return;
  }

  if (state.mode === 'over') {
    state.mode = 'pick';
    state.session = null;
    draw();
    return;
  }

  if (state.mode === 'overlay') {
    state.overlay = null;
    state.mode = 'play';
    draw();
    return;
  }

  if (state.mode === 'item') {
    if (key === 'Escape') {
      state.message = STR.never;
    } else if (key === '?' || key === '*') {
      state.overlay = invLines(STR.inventory);
      draw();
      state.overlay = null;
      return;
    } else {
      const idx = key.charCodeAt(0) - 97;
      if (key.length === 1 && idx >= 0 && idx < state.pending.count) {
        act(state.pending.action, String(idx));
      } else {
        state.message = STR.noObject;
      }
    }
    state.mode = 'play';
    state.pending = null;
    draw();
    return;
  }

  if (state.mode === 'dir') {
    if (key === 'Escape') state.message = STR.never;
    else if (DIRS[key]) act(state.pending.action, DIRS[key]);
    else state.message = STR.strangeDir;
    state.mode = 'play';
    state.pending = null;
    draw();
    return;
  }

  if (state.mode === 'text') {
    if (key === 'Escape') {
      state.message = STR.never;
      state.mode = 'play';
    } else if (key === 'Enter') {
      const text = state.pending.text.trim();
      state.mode = 'play';
      if (text) act(state.pending.action, text);
      else state.message = STR.never;
    } else if (key === 'Backspace') {
      state.pending.text = state.pending.text.slice(0, -1);
      state.message = state.pending.prompt + state.pending.text;
    } else if (key.length === 1 && state.pending.text.length < 60) {
      state.pending.text += key;
      state.message = state.pending.prompt + state.pending.text;
    }
    draw();
    return;
  }

  // mode === 'play'
  state.message = '';
  if (DIRS[key]) act('move', DIRS[key]);
  else if (key === '.') act('wait');
  else if (key === 's') act('search');
  else if (key === ',') act('pickup');
  else if (key === '<') act('ascend');
  else if (key === '>') act('descend');
  else if (key === 'p') act('pay');
  else if (key === 'P') act('pray');
  else if (key === 'i') { state.overlay = invLines(STR.inventory); state.mode = 'overlay'; }
  else if (key === '?') { state.overlay = HELP; state.mode = 'overlay'; }
  else if (ITEM_CMDS[key]) itemPrompt(...ITEM_CMDS[key]);
  else if (DIR_CMDS[key]) dirPrompt(DIR_CMDS[key][0]);
  else if (key === 'E') {
    state.pending = { action: 'engrave', prompt: STR.engrave, text: '' };
    state.message = state.pending.prompt;
    state.mode = 'text';
  } else if (key !== 'Escape') state.message = STR.unknown(key);
  draw();
}

window.addEventListener('keydown', onKey);

if (pixel) {
  const t0 = performance.now();
  const loop = (now) => {
    pixel.frame((now - t0) / 1000);
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

const packParam = params.get('pack');
if (packParam) state.packLabel = packParam;
draw();
term.focus();
