-- the Vorpal Blade beheads a mind flayer
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "mind flayer", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
