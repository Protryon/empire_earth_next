-- Run the same fixture that siege_probe.py installs for the attacker.
local file = assert(io.open("tools/classic_ai/siege_wave.lua"))
local code = file:read("a"):gsub("WAVE", "4, 4, 3, 9, 5"):gsub("DEPLOY_MS", "20000")
file:close()
local fixture = assert(load(code))()

local tile, units, occupied
ai = {}
function ai.test_town(player)
    assert(player == 2)
    return 50, 50
end
-- An obstructed tile can still share a nearby land region with town.
function ai.reach() return true end
function ai.test_tile(x, y) return tile(x, y) end
function ai.test_spawn(kind, x, y, player)
    local key = x .. "," .. y
    assert(not occupied[key], "duplicate spawn " .. key)
    occupied[key] = true
    units[#units+1] = {type=kind, x=x, y=y, player=player}
    return true
end
function ai.units()
    local ids = {}
    for id, u in ipairs(units) do
        if u.type == "gun_siege04_catapult" then ids[#ids+1] = id end
    end
    return ids
end
function ai.unit(id) return units[id] end
function ai.seen() return {} end
function ai.take() end
function ai.stance() end
function ai.move(ids, x, y)
    assert(#ids == 3 and x == 50 and y == 56, "move along the selected approach")
end

local dry = {terrain=0, continent=2}
for _, obstacle in ipairs({{terrain=1, continent=1}, {terrain=10, continent=2},
                           {terrain=9, continent=2}, {terrain=6, continent=0}}) do
    tile = function(x) return x == 59 and obstacle or dry end
    local memory = {}
    units, occupied = {}, {}
    fixture.step({time=56}, memory)
    assert(#units == 0)
    fixture.step({time=20000}, memory)
    assert(#units == 16)
    for _, id in ipairs(ai.units()) do assert(units[id].y == 59) end
    fixture.step({time=21000}, memory)
end

-- Catch the entire invalid formation before adding a single unit.
units, occupied = {}, {}
tile = function() return nil end
assert(not pcall(fixture.step, {time=20000}, {}) and #units == 0)
tile = function() return dry end
local memory = {}
fixture.step({time=56}, memory)
tile = function(x) if x ~= 59 then return dry end end
assert(not pcall(fixture.step, {time=20000}, memory) and #units == 0)
print("Classic siege wave deployment checks passed")
