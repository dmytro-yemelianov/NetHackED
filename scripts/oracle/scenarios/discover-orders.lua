-- discover-orders: hero at (10,5) on a lit floor, empty pack, then (a to p)
-- objects of every class whose look hides the name: gems, glass and gray
-- stones, containers and instruments, armor, two relics and the rest.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "uncursed touchstone", "uncursed sapphire",
                     "uncursed worthless piece of blue glass",
                     "uncursed magic harp", "uncursed bag of tricks",
                     "uncursed sack", "uncursed frost horn",
                     "uncursed elven cloak", "uncursed +0 gauntlets of power",
                     "uncursed scroll of light", "uncursed potion of booze",
                     "uncursed ring of hunger", "uncursed wand of sleep",
                     "uncursed spellbook of sleep",
                     "uncursed Bell of Opening", "uncursed Book of the Dead" }) do
  u.giveobj(obj.new(w));
end
