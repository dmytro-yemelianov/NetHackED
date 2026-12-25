-- a +0 Magicbane against a minotaur
--@include mgroom
u.giveobj(obj.new("+0 athame"));
des.monster({ id = "minotaur", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
