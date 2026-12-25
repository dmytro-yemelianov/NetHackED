-- the Vorpal Blade beheads a hill giant
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "hill giant", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
