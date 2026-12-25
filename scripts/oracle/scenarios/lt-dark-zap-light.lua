-- a ray of digging in a dark room with a lamp
--@include mgroom
u.giveobj(obj.new("oil lamp"));
u.giveobj(obj.new("wand of light"));
des.region({ region = {0,0,75,19}, lit = 0, type = "ordinary" });
