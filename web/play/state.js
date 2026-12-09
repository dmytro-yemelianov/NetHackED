// Mutable game state shared by the modules: read and write state.x.
export const state = {
  session: null,
  mode: 'pick', // pick | play | prompt | prev | overlay | over
  pending: null, // prompt state
  messages: [], // queued messages (shown with --More--)
  message: '',
  overlay: null, // lines drawn over the map
  overlayRest: [], // further pages of the overlay
  prev: null, // ^P position in the message ring
  packLabel: '',
  roleLabel: '',
};
