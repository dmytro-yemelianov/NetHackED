-- a lamp lights a dark room
--@include mgroom
u.giveobj(obj.new("oil lamp"));
des.region({ region = {0,0,75,19}, lit = 0, type = "ordinary" });
