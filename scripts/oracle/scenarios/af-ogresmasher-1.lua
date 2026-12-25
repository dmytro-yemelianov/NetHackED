-- she hits a ogre with Ogresmasher
--@include mgroom
u.giveobj(obj.new("war hammer"));
des.monster({ id = "ogre", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
