-- tune-wrong-none: a wrong tune with no note of the right one
local BRIDGE, HX, HY, WAND = "closed", 9, 5, "nothing";
--@include bridge
u.clear_inventory();
u.giveobj(obj.new("uncursed wooden flute"));
