-- an engulfer puts her lamp out
--@include mgroom
u.giveobj(obj.new("oil lamp"));
u.giveobj(obj.new("wax candle"));
des.monster({ id = "lurker above", coord = {11,5}, peaceful=false });
