-- ball-beartrap: her thrown ball pulls her out of a bear trap
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.trap({ type = "bear", x = 11, y = 5, victim = false });
