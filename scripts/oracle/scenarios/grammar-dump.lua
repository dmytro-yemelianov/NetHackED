-- grammar-dump: C's nh.makeplural, nh.makesingular and nh.an over every
-- object name and description (with the class words an object's name is
-- built with), every monster name and every entry of C's word lists. The
-- list `words` is the monster names and the word lists, which record.py
-- reads from the C source (include/monsters.h, src/objnam.c) and pastes in.
-- One tab-separated line per input and function.
--@include grammar_words
local seen = {}
local function emit(s)
  if s == nil or s == "" or seen[s] then return end
  seen[s] = true
  nh.pline("@probe g\tmakeplural\t" .. s .. "\t" .. nh.makeplural(s))
  nh.pline("@probe g\tmakesingular\t" .. s .. "\t" .. nh.makesingular(s))
  nh.pline("@probe g\tan\t" .. s .. "\t" .. nh.an(s))
end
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
