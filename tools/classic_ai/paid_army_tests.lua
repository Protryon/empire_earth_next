-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local U = require("classic_lua.units")
local R = require("classic_lua.resource")

local classes = {
    pike = {category = "soldier", domain = "land", attack = 12},
    general = {category = "hero", domain = "land", attack = 10},
    catapult = {category = "soldier", domain = "land", attack = 30},
    frigate = {category = "ship", domain = "sea", attack = 35},
    fighter = {category = "air", domain = "air", attack = 12},
    cruiser = {category = "soldier", domain = "space", attack = 15},
    citizen = {category = "citizen", domain = "land", attack = 2},
    medic = {category = "soldier", domain = "land", attack = 0},
    trawler = {category = "boat", domain = "sea", attack = 0},
}
function R.class_of(name) return assert(classes[name]) end
function U.tree()
    return {byId = {
        [1] = {makes="pike"}, [2] = {makes="general"}, [3] = {makes="catapult"},
        [4] = {makes="frigate"}, [5] = {makes="fighter"}, [6] = {makes="cruiser"},
        [7] = {makes="citizen"}, [8] = {makes="medic"}, [9] = {makes="trawler"},
        [10] = {}, -- research
    }}
end

local buildings, active, queued = {}, {}, {}
ai = {
    units = function(q)
        assert(q.category == "building" and q.built)
        return buildings
    end,
    get = function(ids, fields)
        assert(ids == buildings and #ids > 0)
        assert(fields[1] == "producing" and fields[2] == "queued")
        return {producing = active, queued = queued}
    end,
}
local view = {army_count = 32}
local function check(all, field)
    assert(U.military_in_production_now(view) == all)
    assert(U.military_in_production_now(view, "land") == field)
end
check(0, 0)
buildings, active, queued = {101, 102}, {4, 4}, {{4, 4}}
check(4, 0)
assert(view.army_count + U.military_in_production_now(view, "land") < 34)
buildings, active, queued = {101, 102, 103, 104, 105}, {4, 1, 7, 10}, {{4}, {1, 2, 3}, {7, 8}, {9, 0, 901}, {5, 6}}
check(8, 4)
assert(U.military_in_production_now(view, "sea") == 2)
assert(U.military_in_production_now(view, "air") == 1)
assert(U.military_in_production_now(view, "space") == 1)
print("paid military orders counted by domain")
