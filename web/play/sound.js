// The sound of the first-person view: its switch and volume beside the view's button, and the
// player's choice, kept for the next visit. The view plays (nethacked-view's sound.js); the map
// alone is silent, so the controls show only with the picture.
const PLACE = 'nethacked.sound', DEFAULT = { on: true, volume: 0.6 };

// The choice kept as `text`; the default for what is missing or broken.
export function choiceOf(text) {
  let kept = null;
  try { kept = JSON.parse(text); } catch { /* broken: the default */ }
  return {
    on: typeof kept?.on === 'boolean' ? kept.on : DEFAULT.on,
    volume: Number.isFinite(kept?.volume) ? Math.min(1, Math.max(0, kept.volume)) : DEFAULT.volume,
  };
}

let choice = DEFAULT;
export const soundChoice = () => choice;

// `words`: STR.sound. `tell(choice)` hears each change.
export function soundStart(words, tell) {
  const button = document.getElementById('sound'), volume = document.getElementById('volume');
  try { choice = choiceOf(localStorage.getItem(PLACE)); } catch { /* storage unavailable */ }
  const show = () => {
    button.textContent = choice.on ? '🔊' : '🔇';
    button.title = choice.on ? words.on : words.off;
    button.ariaLabel = words.name;
    button.ariaPressed = String(choice.on);
    volume.disabled = !choice.on;
  };
  const set = (part) => {
    choice = { ...choice, ...part };
    try { localStorage.setItem(PLACE, JSON.stringify(choice)); } catch { /* storage unavailable */ }
    show();
    tell(choice);
  };
  volume.ariaLabel = volume.title = words.volume;
  volume.value = choice.volume;
  show();
  // A pointer gives the keys back to the game (`detail`: 0 for a click made by a key).
  button.addEventListener('click', (e) => { if (e.detail) button.blur(); set({ on: !choice.on }); });
  volume.addEventListener('input', () => set({ volume: volume.valueAsNumber }));
  volume.addEventListener('pointerup', () => volume.blur());
}

// Whether a keydown is for the switch or the volume, which has the focus.
export function soundKey({ target, key }) {
  if (target.id === 'sound') return ['Tab', ' ', 'Enter'].includes(key);
  return target.id === 'volume' && (key === 'Tab' || /^(Arrow|Page|Home$|End$)/.test(key));
}
