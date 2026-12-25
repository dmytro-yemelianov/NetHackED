-- she hits a hill giant with Stormbringer
--@include mgroom
u.giveobj(obj.new("runesword"));
des.monster({ id = "hill giant", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
