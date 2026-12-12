// Which row of the inventory list a button acts on. The rows come in the
// order the hero sees them (C display_pickinv: by class), so a row's position
// is not its place in the pack: an action names the row's `index`. The
// selection is kept by the object's letter, which survives a list drawn anew.

// The selected row: the one carrying `letter`, else the first row.
export function pickRow(rows, letter) {
  return rows.find((r) => r.letter === letter) ?? rows[0];
}

// The `index` an inventory action sends for the selected row; none for the
// purse (`$`), which is a row of the list and no object an action takes.
export function actionIndex(rows, letter) {
  const row = pickRow(rows, letter);
  return row === undefined || row.index == null ? null : String(row.index);
}
