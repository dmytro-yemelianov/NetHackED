--@include mgroom
-- spell-nodir: remove curse, identify, detect monsters, detect food, detect treasure, haste, levitation, restore ability, invisibility, cause fear, confuse monster, charm monster, magic mapping, create monster, create familiar, cure blindness (the undirected arms)
u.giveobj(obj.new("cursed dagger"));
u.giveobj(obj.new("apple"));
u.giveobj(obj.new("uncursed potion of healing"));
des.monster({ id = "gnome", x = 13, y = 5, asleep = 1, peaceful = 0 });
