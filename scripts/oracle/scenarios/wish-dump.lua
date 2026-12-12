-- wish-dump: print the object that received the last wish, with its fields:
-- what the inventory line does not show (BUC, enchantment, erosion). The wish
-- drops it to the floor when she cannot carry it (sparse: a field not listed
-- is 0). Which object it was comes from the snapshot the setup and the
-- previous dump left (lib/wishsnap.lua), not from the highest o_id, because a
-- wish that merges into a stack leaves the older object, with the lower id:
--   an object that was not there before:  `wish pack|floor invlet=X name=...`
--   a stack that grew:  the same, with `merged=<quantity added>` after invlet
--   nothing new:  `wish none`
--@include objfields
--@include wishsnap
local before, now = wish_load(), wish_state()
local newest, grown
for id, v in pairs(now) do
  if before[id] == nil then
    if newest == nil or id > newest then newest = id end
  elseif v.quan > before[id] then
    grown = id
  end
end
local function show(id, extra)
  local v = now[id]
  nh.pline(objline("wish " .. v.where .. " invlet=" .. (v.o:totable().invlet or "") .. extra, v.o, true))
end
if newest then
  show(newest, "")
elseif grown then
  show(grown, " merged=" .. (now[grown].quan - before[grown]))
else
  nh.pline("@probe wish none")
end
wish_save(now)
