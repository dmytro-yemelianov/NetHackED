-- she hits a water demon with Demonbane
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "water demon", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
