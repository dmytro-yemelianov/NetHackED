-- a Ranger shoots a volley
--@include mgroom
u.giveobj(obj.new("+2 bow"));
u.giveobj(obj.new("20 +0 arrows"));
des.monster({ id = "hill giant", coord = {14,5} });
