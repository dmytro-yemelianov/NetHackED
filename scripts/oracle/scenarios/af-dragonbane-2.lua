-- she hits a red dragon with Dragonbane
--@include mgroom
u.giveobj(obj.new("broadsword"));
des.monster({ id = "red dragon", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
