-- she hits a werewolf with Werebane
--@include mgroom
u.giveobj(obj.new("silver saber"));
des.monster({ id = "werewolf", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
