-- mkobj-random-dump: 300 objects of a random class, each made as
-- obj.new({}) does it: mkobj(RANDOM_CLASS, FALSE) (nhlobj.c
-- l_obj_new_readobjnam). Fields follow the draws (sparse: a field not
-- listed is 0).
--@include objfields
for n = 1, 300 do
  local o = obj.new({})
  nh.pline(objline(string.format("obj %d", n), o, true))
  contents(o)
end
