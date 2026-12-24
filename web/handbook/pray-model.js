// The prayer calculator as plain data: the form's values, the query `prayerForecast` of the
// game's wasm takes, and its answer in words. What the prayer brings is the engine's.
import { UI } from './strings.js';

export const DEFAULTS = {
  alignment: 'neutral', altar: 'none', temple: '', record: '10', luck: '0', anger: '0', timeout: '0',
  trouble: 'none', gehennom: '', water: '',
};
const NUMBERS = ['record', 'luck', 'anger', 'timeout'];
export const FLAGS = ['temple', 'water', 'gehennom'];
export const ALIGNMENTS = ['lawful', 'neutral', 'chaotic'];
export const ALTARS = ['none', ...ALIGNMENTS, 'unaligned'];
export const TROUBLES = ['none', 'minor', 'major'];

export function fill(values) {
  return Object.fromEntries(Object.entries(DEFAULTS).map(([k, v]) => [k, values[k] ?? v]));
}

export function changed(values) {
  return Object.fromEntries(Object.entries(values).filter(([k, v]) => v !== DEFAULTS[k]));
}

export function toQuery(values) {
  const q = { ...fill(values) };
  for (const k of NUMBERS) q[k] = Number(q[k]);
  for (const k of FLAGS) q[k] = q[k] !== '';
  return q;
}

// `chances` of the answer -> the lines of a list: each thing, with its share when it is known.
function lines(words, chances, names) {
  return chances.outcomes.map(([code, ways]) => (chances.of
    ? words.share(names[code], ways, chances.of, Math.round((100 * ways) / chances.of))
    : names[code]));
}

// The answer of `prayerForecast` -> {status, notes: [text], lists: [{title, lines}]}.
export function answerModel(answer, lang) {
  const w = UI[lang].pray;
  const notes = [answer.safe ? w.safe : w.unsafe, w.follows[answer.verdict]];
  if (answer.water !== null) notes.push(answer.water ? w.waterHoly : w.waterUnholy);
  const lists = [];
  if (answer.mend) lists.push({ title: answer.mend.of ? w.mendTitle : w.mendByLuck, lines: lines(w, answer.mend, w.mend) });
  if (answer.favor) {
    const [ways, of] = answer.favor_share;
    lists.push({ title: w.favorTitle(Math.round((100 * ways) / of)), lines: lines(w, answer.favor, w.favor) });
  }
  if (answer.wrath) {
    const title = answer.wrath_may_spare ? w.wrathMaybe : w.wrathTitle;
    lists.push({ title, lines: lines(w, answer.wrath, w.wrath) });
  }
  return { status: w.verdict[answer.verdict], notes, lists };
}
