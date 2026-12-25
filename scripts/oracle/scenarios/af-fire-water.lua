-- Fire Brand vaporizes part of a water elemental
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "water elemental", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
