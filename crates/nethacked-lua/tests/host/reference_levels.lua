-- The fake host of tests/common/fake.rs, written in Lua, for the installed
-- `lua`. It runs nhlib.lua and then each file of C's dat directory, logs every
-- call of the host, and prints `file lines hash` of each log.
-- usage: lua reference_levels.lua <dat directory> [directory for the logs]
local dat, dumpdir = arg[1], arg[2]

local DES = { "altar", "door", "drawbridge", "engraving", "exclusion", "feature", "gas_cloud",
   "gold", "ladder", "level_flags", "level_init", "levregion", "map", "mazewalk", "message",
   "monster", "non_diggable", "non_passwall", "object", "random_corridors", "region",
   "replace_terrain", "room", "stair", "teleport_region", "terrain", "trap", "wallify" }
local NH = { "rn2", "random", "level_difficulty", "debug_themerm", "is_genocided", "eckey",
   "pline", "impossible", "callback", "gamestate", "parse_config", "start_timer_at", "text",
   "dnum_name", "dump_fmtstr" }
local SEL = { "area", "bounds", "circle", "clone", "ellipse", "fillrect", "filter_mapchar",
   "floodfill", "get", "grow", "iterate", "line", "match", "negate", "new", "numpoints",
   "percentage", "randline", "rect", "rndcoord", "room", "set" }
local OBJ = { "addcontent", "class", "new", "placeobj", "start_timer", "stop_timer", "totable" }
local OPS = { "__add", "__band", "__bor", "__bxor", "__bnot", "__sub", "__unm" }

local log, seed, ids

local function rnd(n)
   seed = (seed * 1103515245 + 12345) % 2147483648
   return (seed >> 16) % n
end

local function show(v, seen)
   local t = type(v)
   if t == "string" then
      return "'" .. v:gsub("\n", "\\n") .. "'"
   elseif math.type(v) == "float" then
      local s = string.format("%.14g", v)
      if s:match("^-?%d+$") then s = s .. ".0" end
      return s
   elseif t == "function" then
      return "fn"
   elseif t ~= "table" then
      return tostring(v)
   end
   local mt = getmetatable(v)
   if mt and mt.kind then return mt.kind .. "#" .. v.id end
   seen = seen or {}
   if seen[v] then return "cycle" end
   seen[v] = true
   local parts, n = {}, 0
   while rawget(v, n + 1) ~= nil do
      n = n + 1
      parts[#parts + 1] = show(v[n], seen)
   end
   local keys = {}
   for k in pairs(v) do
      if not (math.type(k) == "integer" and k >= 1 and k <= n) then keys[#keys + 1] = k end
   end
   table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)
   for _, k in ipairs(keys) do
      parts[#parts + 1] = tostring(k) .. "=" .. show(v[k], seen)
   end
   seen[v] = nil
   return "{" .. table.concat(parts, ",") .. "}"
end

local function record(name, ...)
   local parts = {}
   for i = 1, select("#", ...) do
      parts[#parts + 1] = show((select(i, ...)))
   end
   log[#log + 1] = name .. "(" .. table.concat(parts, ",") .. ")"
end

local selection_meta, obj_meta
local selection, obj

local function new_value(meta)
   ids = ids + 1
   return setmetatable({ id = ids }, meta)
end

local function room(args)
   local w = type(args) == "table" and args.w or 7
   local h = type(args) == "table" and args.h or 5
   local lit = rnd(2) == 1
   return { width = w, height = h, lit = lit, region = { x1 = 3, y1 = 2, x2 = 9, y2 = 6 } }
end

local function sel_result(name, ...)
   if name == "numpoints" then
      return rnd(20) + 1
   elseif name == "rndcoord" then
      local x = rnd(60) + 1
      return { x = x, y = rnd(18) + 1 }
   elseif name == "bounds" then
      local lx = rnd(10)
      local ly = rnd(5)
      local hx = 40 + rnd(10)
      return { lx = lx, ly = ly, hx = hx, hy = 10 + rnd(5) }
   elseif name == "get" then
      return true
   elseif name == "iterate" then
      local _, f = ...
      for _ = 1, 2 do
         local x = rnd(60) + 1
         f(x, rnd(18) + 1)
      end
      return
   end
   return new_value(selection_meta)
end

local function make_selection()
   selection = {}
   selection_meta = { kind = "sel", __index = selection }
   for _, name in ipairs(SEL) do
      selection[name] = function(...)
         record("selection." .. name, ...)
         return sel_result(name, ...)
      end
   end
   for _, op in ipairs(OPS) do
      selection_meta[op] = function(a, b)
         if op == "__unm" or op == "__bnot" then
            record("selection." .. op, a)
         else
            record("selection." .. op, a, b)
         end
         return new_value(selection_meta)
      end
   end
end

local function make_obj()
   obj = {}
   obj_meta = { kind = "obj", __index = obj }
   for _, name in ipairs(OBJ) do
      obj[name] = function(...)
         record("obj." .. name, ...)
         if name == "new" then
            return new_value(obj_meta)
         elseif name == "class" then
            return { material = rnd(3) == 0 and "glass" or "iron" }
         elseif name == "totable" then
            local x = rnd(60) + 1
            return { ox = x, oy = rnd(18) + 1 }
         end
      end
   end
end

local function make_des()
   local des = {}
   for _, name in ipairs(DES) do
      des[name] = function(...)
         record("des." .. name, ...)
         local first = ...
         local result
         if name == "object" then
            result = new_value(obj_meta)
         elseif name == "map" then
            result = new_value(selection_meta)
         end
         if type(first) == "table" and not getmetatable(first) then
            if type(first.contents) == "function" then
               first.contents(name == "object" and result or room(first))
            end
            if type(first.inventory) == "function" then first.inventory() end
         end
         return result
      end
   end
   return des
end

local function make_nh()
   local nh = {}
   for _, name in ipairs(NH) do
      nh[name] = function(...)
         record("nh." .. name, ...)
         local a, b = ...
         if name == "rn2" then
            return rnd(a)
         elseif name == "random" then
            if b then return a + rnd(b) end
            return rnd(a)
         elseif name == "level_difficulty" then
            return 12
         elseif name == "is_genocided" then
            return false
         elseif name == "eckey" then
            return "#" .. a
         elseif name == "dnum_name" then
            return "dungeon"
         elseif name == "dump_fmtstr" then
            return a
         end
      end
   end
   return nh
end

local BASE = { "type", "tostring", "tonumber", "pairs", "ipairs", "next", "select", "error",
   "assert", "pcall", "setmetatable", "getmetatable", "string" }

local function environment()
   local env = {}
   env._G = env
   for _, name in ipairs(BASE) do env[name] = _G[name] end
   env.table, env.math = {}, {}
   for k, v in pairs(table) do env.table[k] = v end
   for k, v in pairs(math) do env.math[k] = v end
   env.math.random = nil
   make_selection()
   make_obj()
   env.selection, env.obj = selection, obj
   env.des, env.nh = make_des(), make_nh()
   env.nhc = { COLNO = 80, ROWNO = 21 }
   env.u = { depth = 20, role = "Tourist", dnum = 0, dlevel = 3, moves = 100, uhunger = 900,
      ux = 10, uy = 10, invocation_level = false, uhave_amulet = 0, uenmax = 20 }
   return env
end

local function run(env, name)
   local chunk = assert(loadfile(dat .. "/" .. name, "t", env))
   chunk()
end

-- What C calls in the files that only define things.
local function drive(env, name)
   if name == "themerms.lua" then
      env.pre_themerooms_generate()
      for _ = 1, 40 do env.themerooms_generate() end
      for i = 1, #env.themeroom_fills do env.themeroom_fills[i].contents(room()) end
      for i = 1, #env.themerooms do env.themerooms[i].contents() end
      env.post_level_generate()
   elseif name == "dungeon.lua" then
      record("dungeon", env.dungeon)
   elseif name == "quest.lua" then
      record("questtext", env.questtext)
   end
end

local function hash(s)
   local h = 0xcbf29ce484222325
   for i = 1, #s do
      h = (h ~ s:byte(i)) * 0x100000001b3
   end
   return string.format("%016x", h)
end

local files = {}
local list = io.popen('/bin/ls "' .. dat .. '"')
for line in list:lines() do
   if line:match("%.lua$") then files[#files + 1] = line end
end
list:close()
table.sort(files)

for _, name in ipairs(files) do
   log, seed, ids = {}, 1, 0
   local env = environment()
   local ok, err = pcall(function()
      run(env, "nhlib.lua")
      if name ~= "nhlib.lua" then run(env, name) end
      drive(env, name)
   end)
   if not ok then log[#log + 1] = "error: " .. tostring(err):gsub("^.*/", "") end
   local text = table.concat(log, "\n") .. "\n"
   if dumpdir then
      local out = assert(io.open(dumpdir .. "/" .. name .. ".log", "w"))
      out:write(text)
      out:close()
   end
   print(name .. " " .. #log .. " " .. hash(text) .. (ok and "" or " failed"))
end
