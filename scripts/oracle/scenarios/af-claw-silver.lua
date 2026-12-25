-- as a monster with claws and a silver ring
--@include mgroom
u.giveobj(obj.new("silver ring"));
des.monster({ id = "werewolf", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
