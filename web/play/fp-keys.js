// Keys that go by the hero's facing in the first-person view: the arrows and the number pad.
// The letters stay C's commands, hjklyubn by the compass among them.
const STEPS = {
  ArrowUp: 'forward', ArrowDown: 'back',
  Numpad8: 'forward', Numpad2: 'back', Numpad4: 'left', Numpad6: 'right',
  Numpad7: 'forward_left', Numpad9: 'forward_right', Numpad1: 'back_left', Numpad3: 'back_right',
};
const TURNS = { ArrowLeft: -1, ArrowRight: 1 };
const SIDES = { ArrowLeft: 'left', ArrowRight: 'right' };

// {turn}, {step} or null. `asked`: a direction or a square is asked for, so the side arrows name
// a side.
export function facingKey(e, asked) {
  if (e.ctrlKey || e.metaKey || e.altKey) return null;
  const code = e.code || e.key;
  if (code in TURNS && !asked) return { turn: TURNS[code] };
  const step = STEPS[code] ?? SIDES[code];
  return step ? { step } : null;
}

// A held key repeats every 30 to 90 ms, as the system is set; a step or a turn takes the view
// 180 ms, and the next one takes over from the last.
export const REPEAT_MS = 80;
