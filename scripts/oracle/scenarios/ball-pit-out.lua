-- ball-pit-out: her ball falls into a pit behind her
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.trap({ type = "pit", x = 11, y = 5, victim = false, seen = true });
