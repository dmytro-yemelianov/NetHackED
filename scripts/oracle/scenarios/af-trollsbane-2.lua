-- she hits a troll with Trollsbane
--@include mgroom
u.giveobj(obj.new("morning star"));
des.monster({ id = "troll", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
