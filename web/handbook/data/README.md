# The handbook's data

Made by the generator, from the repository's root:

    cargo run -p nethacked-handbook -- base --out web/handbook/data
    cargo run --release -p nethacked-handbook -- ways --seeds 200 --out web/handbook/data

Do not edit by hand: a test makes the `base` files again and compares, and
checks `ways.json` against a short run.

Every file is `{"schema": 1, ...}`, one entry to a line. A name or a word is
`{"en": "...", "uk": "..."}`. Fields other than those below are C's, as
`data/nethack-5.0/*.toml` writes them; a field a table leaves out is absent.

## `items.json`: `items`, C's `objects[]` in C's order

- `id`, `class` (words `item_class`), `glyph`, `src` (the C line).
- `name`: the full name of a known type ("potion of healing"); `null` for C's
  spare looks, which have no name.
- `appearance`: the unidentified look, or `null`.
- `prob`, `delay`, `weight`, `cost`, `damage_small`, `damage_large` (the sides
  of the dice), `oc1`, `oc2`, `nutrition`.
- `to_hit` (weapons and weapon-tools), `ac_bonus` and `magic_cancellation`
  (armor): C's names for `oc1` and `oc2`.
- Codes: `color`, `material`, `flags` (`object_flag`), `skill`,
  `skill_is_ammo`, `dir` (`direction`), `armor_slot`, `property`.

## `monsters.json`: `monsters`, C's `mons[]`

- `id`, `name`, `name_male`, `name_female` (the last two only where C has
  them), `class` (words `monster_class`), `glyph`, `src`.
- `level`, `speed`, `ac`, `mr`, `alignment` (C's `maligntyp`), `difficulty`,
  `frequency`, `weight`, `nutrition`.
- `attacks`: `{"at", "ad", "n", "d"}`, words `attack_type` and `damage_type`.
- Codes: `color`, `size`, `sound`, `gen` (`generation_flag`), `flags1` to
  `flags3` (`monster_flag`), `resists` and `conveys` (`resistance`).
- `corpse_timeout_policy`, `corpse_thaw_policy`: the engine's, not for show.

## `artifacts.json`: `artifacts`, C's `artilist[]`

- `id` (an artifact, not an entry of `items`), `name`, `base` (an `id` of
  `items`), `src`.
- `alignment`: a code of words `alignment`. `role`, `race`: their words.
- `attack`, `defense`, `carried`: `{"ad", "n", "d"}`, words `damage_type`.
- `spfx`, `cspfx` (words `artifact_power`), `invoke` (words `invoke`),
  `color`, `gen_spe`, `gift_value`, `cost`.
- `targets`: `[{"group", "code"}]`, a word of that group.

## `words.json`: `words`

`words[group][code]` is the label of every code above and below.

## `ways.json`

`seeds` is `{"first", "count"}`: the games the file was made from. The page
says "seen at", not "can be at": a depth or a level outside these games is not
listed.

- `branches`: `{"from", "to", "depths"}`, dungeons by their `dungeon.lua` names
  (words `dungeon`); `depths` of the end in `from`. Fort Ludios has `from` null
  and no depth: C places its portal while levels are made.
- `levels`: `{"dungeon", "level", "depths", "files"}`, `level` by words
  `level`; a level of the Quest is `x-strt`, `x-loca` or `x-goal`.
- `depths`: `[{"depth", "seeds"}]`, C's depth (the planes are negative), and
  the number of seeds that put it there. A level with a chance adds up to
  fewer than `count`.
- `files`: the level's files, one of which a game uses (for the Quest, the
  one of the hero's role); none for a level that C makes in code (`rogue`) or
  whose file the data lacks (the tutorial). `{"file", "role", "loads",
  "monsters", "items", "artifacts", "features", "traps"}`: what was there
  under every one of `loads` loads, each `{"id", "count"}` with the least
  number seen. `monsters`, `items` and `artifacts` are ids of those files;
  `features` and `traps` are words `feature` and `trap`. An item's count is of
  objects, not of what is in a stack; contents of containers and what monsters
  carry count too. This is what `load_special` puts on the level: what C adds
  to its rooms afterwards (a shop's stock, a throne room's court) is not in it.
