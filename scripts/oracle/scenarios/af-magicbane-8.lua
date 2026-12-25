-- a +1 Magicbane against a ettin
--@include mgroom
u.giveobj(obj.new("+1 athame"));
des.monster({ id = "ettin", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
