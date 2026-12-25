-- a rust trap splashes her lit lamp
--@include mgroom
u.giveobj(obj.new("oil lamp"));
u.giveobj(obj.new("wax candle"));
des.trap({ type = "rust", coord = {11,5} });
