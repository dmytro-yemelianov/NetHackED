-- she hits a hill giant with Cleaver
--@include mgroom
u.giveobj(obj.new("battle-axe"));
des.monster({ id = "hill giant", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
