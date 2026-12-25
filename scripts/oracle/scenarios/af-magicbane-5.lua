-- a +2 Magicbane against a orc-captain
--@include mgroom
u.giveobj(obj.new("+2 athame"));
des.monster({ id = "orc-captain", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
