-- Shared by the dump scenarios (record.py pastes it where a file says
-- --@include objfields). Every dump line is a pline starting with "@probe ",
-- which record.py writes into the trace as a `probe` line.

-- the fields of an object's totable() that a dump prints, in this order
local OBJ_KEYS = {
  "o_id", "otyp", "owt", "quan", "spe", "cursed", "blessed",
  "known", "dknown", "bknown", "rknown", "tknown", "cknown", "lknown",
  "oeroded", "odiluted", "oeroded2", "oerodeproof", "greased",
  "olocked", "obroken", "otrapped", "opoisoned", "recharged", "lamplit",
  "globby", "corpsenm", "age", "oeaten", "has_contents",
}

-- ` key=value` for each key the table has, in order. A sparse line leaves
-- out a field that is 0, except the keys in `always`, to keep a dump of
-- hundreds of objects under the trace size cap.
local ALWAYS = { o_id = true, otyp = true, quan = true, spe = true }
local function kv(t, keys, sparse)
  local out = {}
  for _, k in ipairs(keys) do
    if t[k] ~= nil and not (sparse and t[k] == 0 and not ALWAYS[k]) then
      out[#out + 1] = string.format("%s=%s", k, tostring(t[k]))
    end
  end
  return table.concat(out, " ")
end

-- one object: name, then the fields (sparse: see kv)
local function objline(tag, o, sparse)
  local t = o:totable()
  return string.format("@probe %s name=%q %s", tag, t.otyp_name or "", kv(t, OBJ_KEYS, sparse))
end

-- a container's contents, one line each
local function contents(o)
  local t = o:totable()
  if t.has_contents == 0 then return end
  local c = o:contents()
  while not c:isnull() do
    nh.pline(objline("  in", c, true))
    c = c:next()
  end
end
