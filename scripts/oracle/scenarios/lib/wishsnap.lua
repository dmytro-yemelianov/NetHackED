-- Shared by wish-forms.lua (the setup) and wish-dump.lua (after each wish):
-- a snapshot of the pack and of the floor under the hero, o_id to quantity,
-- kept between the two Lua runs in nh.variable (the sandbox has no globals
-- that outlive a run). wish-dump compares it with the objects now there to
-- tell which object received the wish.

-- { [o_id] = { quan = n, where = "pack"|"floor", o = obj } } for what is there
local function wish_state()
  local t = {}
  local o = u.inventory
  while not o:isnull() do
    local x = o:totable()
    t[x.o_id] = { quan = x.quan, where = "pack", o = o }
    o = o:next()
  end
  o = obj.at(u.ux, u.uy)
  while not o:isnull() do
    local x = o:totable()
    t[x.o_id] = { quan = x.quan, where = "floor", o = o }
    o = o:next(true)
  end
  return t
end

local function wish_save(t)
  local out = {}
  for id, v in pairs(t) do out[#out + 1] = id .. "=" .. v.quan end
  nh.variable("wishsnap", table.concat(out, ";"))
end

-- { [o_id] = quan } as wish_save left it (empty before the first save)
local function wish_load()
  local t = {}
  for id, q in string.gmatch(nh.variable("wishsnap") or "", "(%d+)=(%d+)") do
    t[tonumber(id)] = tonumber(q)
  end
  return t
end
