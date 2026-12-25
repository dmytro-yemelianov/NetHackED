--@include mgroom
-- potion-breathe-were-blessed-werejackal: blessed water vapour on a lycanthrope (you_unwere, you_were)
u.giveobj(obj.new("blessed potion of water"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
