-- f73-zombify-dump: one `@probe tmr` line for each corpse in the pack and on
-- the floor under the hero: where, name, quantity, corpse species, the turn
-- each of its timers triggers (0: no such timer) and the turn now. Run after
-- the wishes and again after the waiting, to see what the timers did.
local function show(where, o)
  local t = o:totable()
  if t.otyp_name ~= "corpse" then return end
  nh.pline(string.format(
    "@probe tmr %s o_id=%d quan=%d corpsenm=%d zombify-mon=%d rot-corpse=%d revive-mon=%d now=%d",
    where, t.o_id, t.quan, t.corpsenm, o:peek_timer("zombify-mon"),
    o:peek_timer("rot-corpse"), o:peek_timer("revive-mon"), u.moves))
end
local o = u.inventory
while not o:isnull() do show("pack", o); o = o:next() end
o = obj.at(u.ux, u.uy)
while not o:isnull() do show("floor", o); o = o:next(true) end
nh.pline("@probe tmr end")
