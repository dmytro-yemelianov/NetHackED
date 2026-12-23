// Where the first-person view looks when it is not ahead: down at the hero's feet (`:` and `,`),
// or at the square a question asks for (`;`, travel), which a frame shows. Decisions only: the
// view (web/view/embed.js) is given, and no game time goes by.

export class Gaze {
  #down = null; // null, 'look' (till the next command) or 'take' (till the thing is taken)
  #asked = false; // the view goes down now
  #framed = false; // a square is framed
  #turn = false; // by the keys the view turns to the square; under a pointer it stands
  #done = false; // the framed square was of an earlier question
  #read = false; // the square was picked: it stays in sight while its words are read

  get down() { return this.#down; }

  look(why) { this.#down = why; }

  // A command's key: whatever was looked at is done with.
  next() {
    this.#down = null;
    this.#read = false;
    this.#done = this.#framed;
  }

  // The square now goes by the keys (true) or by the pointer.
  byKeys(turn) { this.#turn = turn; }

  // The question of a square was answered, or dropped.
  picked(yes) { this.#read = yes; }

  // Tells the view. `cursor` is the square asked for or null; `idle`: nothing is asked or told.
  sync(view, cursor, idle) {
    if (cursor) {
      if (!this.#framed || this.#done) this.#start(view);
      view.mark([cursor.x, cursor.y], this.#turn);
      return;
    }
    if (this.#framed && !this.#read) {
      this.#framed = false;
      view.mark(null);
    }
    if (this.#down === 'take' && idle) this.#down = null;
    if (this.#framed) return;
    const down = Boolean(this.#down);
    if (down !== this.#asked) view.lookDown(down);
    this.#asked = down;
  }

  // Another question: the hero looks ahead till a key moves the square.
  #start(view) {
    if (this.#framed) view.mark(null);
    else if (this.#asked) view.lookDown(false);
    this.#done = false;
    this.#framed = true;
    this.#down = null;
    this.#asked = false;
    this.#turn = false;
  }
}
