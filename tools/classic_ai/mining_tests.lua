-- Run the payment and pending-order cases against the Classic script used by the game.
for _, mode in ipairs({"payment", "queued"}) do
    arg = {"data/ai/classic_lua/purchasing.lua", mode}
    dofile("tools/classic_ai/pilots/recovery/ore_tests.lua")
end
