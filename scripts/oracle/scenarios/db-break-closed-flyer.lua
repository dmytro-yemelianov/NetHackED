-- db-break-closed-flyer: a bat over the moat when the portcullis falls
local BRIDGE, HX, HY, WAND = "closed", 9, 5, "striking";
--@include bridge
des.monster({ id = "bat", x = 11, y = 5, asleep = 1, peaceful = 0 });
