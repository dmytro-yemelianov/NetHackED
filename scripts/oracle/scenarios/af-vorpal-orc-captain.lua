-- the Vorpal Blade beheads a orc-captain
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "orc-captain", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
