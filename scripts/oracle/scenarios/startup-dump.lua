-- startup-dump: after startup, one line per object type from C's obj.class
-- and one per pack object from totable (see lib/objfields.lua). The pack
-- lines are sparse (a field that is 0 is left out, as in the other dumps):
-- all 30 fields would pass pline's 255 characters, and C cuts the rest.
--@include objfields
local i = 1
while true do
  local c = obj.class(i)
  -- objects[NUM_OBJECTS] is a second "strange object", after slot 0's
  if i > 0 and c.name == "strange object" then break end
  nh.pline(string.format(
    "@probe type %d name=%q descr=%q color=%d material=%s name_known=%d encountered=%d uname=%q tough=%d prob=%d",
    i, c.name or "", c.descr or "", c.color, c.material, c.name_known,
    c.encountered, c.uname or "", c.tough, c.prob))
  i = i + 1
end
local o = u.inventory
while not o:isnull() do
  local t = o:totable()
  nh.pline(objline(string.format("pack invlet=%s owornmask=%d", t.invlet, t.owornmask), o, true))
  o = o:next()
end
