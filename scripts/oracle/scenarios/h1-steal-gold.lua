-- gold is stolen by a leprechaun claw
--@include mgroom
des.monster({ id = "gnome", x = 11, y = 5, peaceful = 0, inventory = function() des.object({ id = "gold piece", quantity = 30 }); end });
