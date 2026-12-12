-- object-menus: hero at (10,5) on a lit floor, empty pack, and on her square a
-- mixed pile, put there so that its order is not C's menu order: gold in the
-- middle, weapons of five subclasses, two looks of potion in two piles, gems
-- and gray stones, a container, towels, foods and a corpse.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "2 uncursed +0 daggers", "uncursed long sword",
                     "uncursed potion of sleeping", "uncursed wand of sleep",
                     "3 uncursed food rations", "uncursed newt corpse",
                     "7 uncursed +0 arrows", "uncursed sling",
                     "uncursed +0 pair of fumble boots", "uncursed +1 helmet",
                     "uncursed ring of protection", "25 gold pieces",
                     "uncursed touchstone", "2 uncursed rubies",
                     "uncursed sack", "uncursed towel",
                     "2 uncursed potions of booze", "uncursed +2 dagger",
                     "uncursed halberd", "uncursed scroll of teleportation",
                     "uncursed +0 leather cloak", "uncursed tin opener" }) do
  obj.new(w):placeobj(u.ux, u.uy);
end
