-- she hits a orc-captain with Sting
--@include mgroom
u.giveobj(obj.new("elven dagger"));
des.monster({ id = "orc-captain", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
