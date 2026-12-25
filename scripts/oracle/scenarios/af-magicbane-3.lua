-- a +5 Magicbane against a hill giant
--@include mgroom
u.giveobj(obj.new("+5 athame"));
des.monster({ id = "hill giant", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
