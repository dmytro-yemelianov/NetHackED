-- overview-named: a staged first level with a fountain room, a neutral temple and a
-- general store, joined by open doors; the hero walks east through them.
nh.debug_flags({ hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " " });
des.map([[
-------------
|...|...|...|
|...........|
|...|...|...|
-------------
]]);
des.door("open", 4, 2);
des.door("open", 8, 2);
des.teleport_region({ region = {02,02,02,02}, dir = "both" });
des.feature("fountain", 02, 01);
des.region({ region = {05,01,07,03}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 06, y = 01, align = "neutral", type = "shrine" });
des.region({ region = {09,01,11,03}, lit = 1, type = "shop", filled = 1 });
des.region({ region = {01,01,03,03}, lit = 1 });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
