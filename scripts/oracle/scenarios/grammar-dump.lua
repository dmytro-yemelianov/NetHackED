-- grammar-dump: C's nh.makeplural, nh.makesingular and nh.an over every
-- object name and description (with the class words an object's name is
-- built with), every monster name and every entry of C's word lists. The
-- list `words` is the monster names and the word lists, which record.py
-- reads from the C source (include/monsters.h, src/objnam.c) and pastes in.
-- One tab-separated line per input and function.
--@include grammar_words
--@include grammar_old
-- `old`: the inputs of the rows cases.jsonl already holds, in order (empty
-- when there is none). Object appearances are shuffled in every game, so a
-- new run cannot repeat part 1: with `old`, part 1 is skipped and the rows it
-- would give are those of the file, which record.py keeps as they are.
local seen = {}
local order = {}
local function emit(s)
  if s == nil or s == "" or seen[s] then return end
  seen[s] = true
  order[#order + 1] = s
  nh.pline("@probe g\tmakeplural\t" .. s .. "\t" .. nh.makeplural(s))
  nh.pline("@probe g\tmakesingular\t" .. s .. "\t" .. nh.makesingular(s))
  nh.pline("@probe g\tan\t" .. s .. "\t" .. nh.an(s))
end
local function part1()
for _, w in ipairs(words) do emit(w) end
-- the class words xname puts around a name or an appearance
local of = { ["/"] = "wand of ", ["="] = "ring of ", ["!"] = "potion of ",
             ["?"] = "scroll of ", ["+"] = "spellbook of " }
local after = { ["/"] = " wand", ["="] = " ring", ["!"] = " potion",
                ["+"] = " spellbook", ["\""] = " amulet", ["*"] = " gem" }
local i = 1
while true do
  local c = obj.class(i)
  if i > 0 and c.name == "strange object" then break end
  if i >= 16 then
    emit(c.name)
    emit(c.descr)
    if c.name and of[c.class] then emit(of[c.class] .. c.name) end
    if c.descr and after[c.class] then emit(c.descr .. after[c.class]) end
    if c.descr and c.class == "?" then emit("scroll labeled " .. c.descr) end
  end
  i = i + 1
end
end
if #old == 0 then
  part1()
else
  for _, w in ipairs(old) do seen[w] = true; order[#order + 1] = w end
end

-- Part 2 (O4b, rows appended after all of the above): nh.makesingular on
-- real plurals, so that every branch of C's makesingular (objnam.c:3037) is
-- reached. Part 1 gives it almost only singular names.
local sing_seen = {}
for k in pairs(seen) do sing_seen[k] = true end
local function sing(s)
  if s == nil or s == "" or sing_seen[s] then return end
  sing_seen[s] = true
  nh.pline("@probe g\tmakesingular\t" .. s .. "\t" .. nh.makesingular(s))
end
-- a noun: makesingular of it and of the plural makeplural gave for it. Only
-- makesingular rows are added: the counts of the other two functions stay.
local function noun(s)
  sing(s)
  sing(nh.makeplural(s))
end
-- 1. the plural of every input of part 1
local part1 = {}
for i, w in ipairs(order) do part1[i] = w end
for _, w in ipairs(part1) do sing(nh.makeplural(w)) end
-- 2. nouns for each branch
local nouns = {
  -- ies -> y, and the words that keep ies
  "ruby", "fairy", "harpy", "lily", "jelly", "dragonfly", "candy", "pony",
  "body", "city", "party", "berry", "story", "cherry", "baby", "family",
  "spy", "lady", "army", "enemy", "progeny", "magpie", "apple pie", "pie",
  "cookie", "fortune cookie", "genie", "zombie", "ettin zombie", "valkyrie",
  "Valkyrie", "hobbit", "Pie", "COOKIE",
  -- ves -> f, and cloves/nerves
  "wolf", "elf", "Green-elf", "werewolf", "leaf", "loaf", "thief", "shelf",
  "half", "calf", "self", "dwarf", "scarf", "hoof", "wife", "life", "knife",
  "staff", "clove", "nerve", "glove", "sleeve", "valve", "olive", "cave",
  "drive", "Wolf", "ELF",
  -- the drop-es group: eses oxes nxes ches uses shes sses atoes dingoes Aleaxes
  "diagnosis", "analysis", "thesis", "basis", "oasis", "crisis", "emphasis",
  "nemesis", "axis", "axe", "box", "fox", "ox", "lynx", "sphinx", "larynx",
  "church", "bench", "witch", "watch", "branch", "coach", "lotus", "bus",
  "virus", "status", "focus", "bonus", "splash", "dish", "bush", "brush",
  "wish", "priestess", "glass", "class", "moss", "boss", "kiss", "princess",
  "tomato", "potato", "dingo", "Aleax", "hero", "echo", "volcano", "torpedo",
  "nurse", "wumpus", "mass", "Box", "WITCH", "splash of venom",
  "box of candy", "church of nowhere", "glass of water",
  -- -us / -ss / lens
  "fungus", "octopus", "tengu", "hezrou", "nexus", "lens", "magic lens",
  "pair of lenses",
  -- matzot, ae, eaux, ia
  "matzo", "alga", "larva", "alumna", "vertebra", "bureau", "plateau",
  "chateau", "tableau", "gateau", "trousseau", "bacterium", "criterium",
  "cafeteria", "galleria", "media",
  -- -men
  "man", "woman", "fireman", "gentleman", "mailman", "caveman", "Norseman",
  "Roman", "Norman", "German", "human", "shaman", "talisman", "ottoman",
  "caiman", "cayman", "Dwarf lord", "Elvenking", "were-man",
  -- s-final words that stay, and pronouns
  "bus", "gas", "glass", "iris", "gnus", "mess",
  "they", "them", "their", "They", "Them", "Their", "THEY", "theirs",
}
for _, w in ipairs(nouns) do noun(w) end
-- 3. plurals given to makesingular directly: forms makeplural cannot make
local plurals = {
  "cookies", "fortune cookies", "pies", "apple pies", "magpies", "harpies",
  "progenies", "genies", "progenies of the genies", "zombies", "ettin zombies",
  "valkyries", "Valkyries", "lombies", "hobbies", "rubies", "fairies",
  "Cookies", "COOKIES", "Pies",
  "wolves", "elves", "Green-elves", "knives", "leaves", "thieves", "halves",
  "dwarves", "shelves", "loaves", "cloves", "nerves", "gloves", "sleeves",
  "valves", "olives", "caves", "Wolves", "WOLVES", "cloves of garlic",
  "knives of the north", "nerves of steel",
  "eses", "nemeses", "theses", "bases", "analyses", "oxes", "boxes", "foxes",
  "lynxes", "sphinxes", "churches", "benches", "witches", "lotuses",
  "buses", "viruses", "splashes", "dishes", "priestesses", "glasses",
  "tomatoes", "potatoes", "dingoes", "Aleaxes", "heroes", "echoes",
  "Boxes", "BOXES", "splashes of venom", "boxes of candy",
  "axes", "nurses", "wumpuses", "fungus", "tengus", "hezrous", "octopus",
  "lens", "magic lens", "lenses", "glass", "moss", "gnus", "gas", "bus",
  "matzot", "algae", "larvae", "bureaux", "plateaux", "bacteria", "criteria",
  "women", "firemen", "gentlemen", "mailmen", "Norsemen", "humans", "shamans",
  "talismans", "ottomans", "Germans", "Romans", "Normans", "specimen",
  "abdomen", "Abdomen", "big abdomen", "xabdomen", "stamen", "omen",
  "women of the north", "amen", "hymen", "yamen", "dolmen", "regimen",
  "lumen", "nomen", "numen", "semen", "ramen", "ruben", "oven",
}
for _, w in ipairs(plurals) do sing(w) end
-- 4. the badman() lists as whole words (C: objnam.c badman): prefix .. "men"
-- and prefix .. "man", alone, after a space and glued to another word
local no_men = { "albu", "antihu", "anti", "ata", "auto", "bildungsro", "cai",
  "cay", "ceru", "corner", "decu", "des", "dura", "fir", "hanu", "het",
  "infrahu", "inhu", "nonhu", "otto", "out", "prehu", "protohu", "subhu",
  "superhu", "talis", "unhu", "sha", "hu", "un", "le", "re", "so", "to",
  "at", "a" }
local no_man = { "abdo", "acu", "agno", "ceru", "cogno", "cycla", "fleh",
  "grava", "hegu", "preno", "sonar", "speci", "dai", "exa", "fla", "sta",
  "teg", "tegu", "vela", "da", "hy", "lu", "no", "nu", "ra", "ru", "se",
  "vi", "ya", "o", "a" }
local function badwords(p)
  for _, suffix in ipairs({ "men", "man", "mens", "mans" }) do
    local w = p .. suffix
    sing(w)
    sing("big " .. w)
    sing("x" .. w)
    sing(w:upper())
    sing(nh.makeplural(p .. "man"))
  end
end
for _, p in ipairs(no_men) do badwords(p) end
for _, p in ipairs(no_man) do badwords(p) end
