# The handbook's data

Made by `cargo run -p nethacked-handbook -- base --out web/handbook/data`.
Do not edit by hand: a test makes the files again and compares.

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

`words[group][code]` is the label of every code above.
