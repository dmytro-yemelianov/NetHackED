-- tune-right-open: the right tune opens the closed bridge
local BRIDGE, HX, HY, WAND = "closed", 9, 5, "nothing";
--@include bridge
u.clear_inventory();
u.giveobj(obj.new("uncursed wooden flute"));
