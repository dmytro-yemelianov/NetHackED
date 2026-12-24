-- ball-pit: she drags her ball and falls into a pit
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.trap({ type = "pit", x = 14, y = 5, victim = false });
