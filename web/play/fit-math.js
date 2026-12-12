// The text terminal's scale and margins. The grid is w x h (unscaled box);
// the window is winW x winH, of which the touch bar takes barW (beside the
// screen) or barH (under it). The scaled grid must fit the room that is left,
// and its layout box must be the scaled size too, or the box (as wide as the
// unscaled grid) pushes the bar off the page. The margins shrink the box.
export function fitTerm({ winW, winH, barW, barH, w, h }) {
  const room = { w: Math.max(winW - barW, 1), h: Math.max(winH - barH, 1) };
  const scale = Math.min(room.w / w, room.h / h) * 0.96;
  return { scale, mx: -(w * (1 - scale)) / 2, my: -(h * (1 - scale)) / 2 };
}
