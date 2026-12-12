-- f71-adjust-dump: the egg stacks of the pack (letter, quantity, whether the
-- hatch timer is on, when it triggers) and how many objects the pack holds.
local n, eggs, total = 0, 0, 0
local o = u.inventory
while not o:isnull() do
  local t = o:totable()
  n = n + 1
  if t.otyp_name == "egg" then
    eggs = eggs + t.quan
    nh.pline(string.format("@probe eggs invlet=%s quan=%d corpsenm=%d hatch-egg=%d now=%d",
      t.invlet, t.quan, t.corpsenm, o:peek_timer("hatch-egg"), u.moves))
  end
  o = o:next()
end
nh.pline(string.format("@probe pack objects=%d eggs=%d", n, eggs))
