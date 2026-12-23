import { withEffects } from './effects.js';

// Mutable game state shared by the modules: read and write state.x.
export const state = {
  session: null,
  mode: 'pick', // pick | play | prompt | prev | overlay | over
  pending: null, // prompt state
  messages: [], // queued messages (shown with --More--)
  message: '',
  overlay: null, // lines drawn over the map
  overlayRest: [], // further pages of the overlay
  actions: [], // the names of the commands that fit now
  screen: [], // [ch, kind, color] cells, 21 rows of 80
  cursor: null, // getpos cursor {x, y}
  prev: null, // ^P position in the message ring
  packLabel: '',
  over: null, // the finished game: { dumplog, name }
  showExp: false, // C `showexp` option: Xp:level/points on the status line
  showTime: true, // C `time` option: T: on the status line
  bye: '', // the line shown on the picker after a save
  pet: 0, // index into PETS: the new-game form's starting pet
  pickMessage: '', // a refused restore, shown on the role picker
};

// The engine's screen: what the hero sees and remembers.
export function loadScreen() {
  state.screen = withEffects(JSON.parse(state.session.screen_json()), state.session);
  state.actions = state.mode === 'play' || state.mode === 'prev' ? JSON.parse(state.session.actionsJson()) : [];
}
