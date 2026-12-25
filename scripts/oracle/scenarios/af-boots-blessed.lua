-- she kicks a zombie with blessed boots
--@include mgroom
u.giveobj(obj.new("blessed leather gloves"));
u.giveobj(obj.new("blessed low boots"));
des.monster({ id = "water demon", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
