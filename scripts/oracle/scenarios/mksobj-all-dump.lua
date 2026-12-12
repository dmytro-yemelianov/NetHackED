-- mksobj-all-dump: make every object type with obj.new and an id, which
-- calls mksobj(id, TRUE, FALSE) (nhlobj.c l_obj_new_readobjnam), and print
-- its fields after the draws that made it (sparse: a field not listed is 0). A container's contents follow.
--@include objfields
local i = 1
while true do
  local c = obj.class(i)
  if c.name == "strange object" then break end   -- objects[NUM_OBJECTS]
  -- slots 1 .. MAXOCLASSES-1 are "generic" class placeholders (objects.h),
  -- and some scroll labels have no name: neither can be made
  if c.name ~= nil and string.sub(c.name, 1, 8) ~= "generic " then
    local o = obj.new({ id = c.name, class = c.class })
    if o:isnull() then
      nh.pline(string.format("@probe none %d name=%q", i, c.name))
    else
      local t = o:totable()
      if t.otyp ~= i then
        nh.pline(string.format("@probe mismatch %d name=%q got=%d", i, c.name, t.otyp))
      end
      nh.pline(objline(string.format("obj %d", i), o, true))
      contents(o)
    end
  end
  i = i + 1
end
