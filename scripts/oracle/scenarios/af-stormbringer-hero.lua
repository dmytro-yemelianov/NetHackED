-- a monster drains her with Stormbringer
--@include mgroom
des.monster({ id = "valkyrie", coord = {11,5}, peaceful = 0, asleep = 0, keep_default_invent = false, inventory = function() des.object({ id = "runesword", name = "Stormbringer" }); end });
