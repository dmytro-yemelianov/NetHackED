// Mutable game state shared by the modules: read and write state.x.
export const state = {
  session: null,
  mode: 'pick', // pick | play | item | dir | text | overlay | over
  pending: null, // prompt state
  messages: [], // queued messages (shown with --More--)
  message: '',
  overlay: null, // lines drawn over the map
  packLabel: '',
  roleLabel: '',
};
