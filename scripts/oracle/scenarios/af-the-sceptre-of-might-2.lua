-- she hits a water demon with The Sceptre of Might
--@include mgroom
u.giveobj(obj.new("mace"));
des.monster({ id = "water demon", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
