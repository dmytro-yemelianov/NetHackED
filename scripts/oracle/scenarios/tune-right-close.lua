-- tune-right-close: the right tune closes the open bridge
local BRIDGE, HX, HY, WAND = "open", 9, 5, "nothing";
--@include bridge
u.clear_inventory();
u.giveobj(obj.new("uncursed wooden flute"));
