--@include mgroom
-- spell-nodir-skilled: remove curse, identify, confuse monster, detect food, cause fear and charm Skilled: blessed (spelleffects)
u.giveobj(obj.new("cursed dagger"));
u.giveobj(obj.new("apple"));
des.monster({ id = "gnome", x = 13, y = 5, asleep = 1, peaceful = 0 });
