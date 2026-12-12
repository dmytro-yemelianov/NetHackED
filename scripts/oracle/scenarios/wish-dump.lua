-- wish-dump: print the newest object (highest o_id) of the pack and of the
-- floor under the hero, with its fields: what the last wish made, which the
-- inventory line does not show (BUC, enchantment, erosion). The wish drops
-- it to the floor when she cannot carry it (sparse: a field not listed is 0).
--@include objfields
local best, where = nil, nil
local function consider(o, w)
  while not o:isnull() do
    local id = o:totable().o_id
    if best == nil or id > best then best, where = id, w; best_o = o end
    o = o:next(w == "floor")
  end
end
consider(u.inventory, "pack")
consider(obj.at(u.ux, u.uy), "floor")
if best_o then
  nh.pline(objline("wish " .. where .. (" invlet=" .. (best_o:totable().invlet or "")), best_o, true))
end
