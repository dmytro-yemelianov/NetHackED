-- a rust trap splashes a lit candle
--@include mgroom
u.giveobj(obj.new("wax candle"));
des.trap({ type = "rust", coord = {11,5} });
