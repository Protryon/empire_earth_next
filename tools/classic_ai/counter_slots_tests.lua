-- Run with Lua 5.4 from the repo root. Pick the last weighted option after
-- the free units run out, so reuse is observable without a random seed.
package.path = "data/ai/?.lua;" .. package.path
local army = require("classic_lua.army")
local function find(fn, key, seen)
    if seen[fn] then return end
    seen[fn] = true
    for i = 1, math.huge do
        local name, child = debug.getupvalue(fn, i)
        if not name then return end
        if name == key then return child end
        if type(child) == "function" then
            local result = find(child, key, seen)
            if result then return result end
        end
    end
end
local function upvalue(key)
    return assert(find(army.select_naval, key, {}), "missing " .. key)
end
local stock, choose = upvalue("counter_stock"), upvalue("counter_slots")
local kinds = {foot = 2, gun = 20, priest = 3, emissary = 3, prophet = 3, flame = 3, boat = 4, escort = 2, enemy = 1}
local weighted, repeat_first = 0, false
ai = {
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    class = function(name)
        return {ai_kind = assert(kinds[name]), counters = {4, 20, 2}, speed = 1, attack_unit = true,
            domain = (name == "boat" or name == "escort") and "sea" or "land"}
    end,
    used = function() return 0 end,
    techs = function()
        return {{id = 1, makes = "foot"}, {id = 2, makes = "gun"},
            {id = 3, makes = "boat"}, {id = 4, makes = "escort"}}
    end,
    random = function(lo, hi)
        if lo == 1 and hi == 4 then
            weighted = weighted + 1
            if repeat_first then return 1 end
        end
        return hi
    end,
}
local b = {rps_selection_non_islands_k = 1000, rps_selection_islands_k = 1000,
    specialized_unit_chance_k = 0, siege_weapon_percentage_k = 100}
local memory = {army = {groups = {}}, t = {behavior = b}}
local g1, g2 = {id = 11, type = "gun"}, {id = 12, type = "gun"}
local function plan(list, held, slots, expected, draws)
    local available = stock(memory, list, held, slots)
    weighted = 0
    local got, left = choose(memory, {[2] = {"foot"}, [20] = {"gun"}}, {[2] = 1, [20] = 3},
        available, 4, 2, 1)
    assert(left == 0 and table.concat(got, ",") == expected, table.concat(got, ","))
    assert(weighted == draws)
end
plan({}, {}, {}, "foot,foot,foot,foot", 4)
plan({g1}, {}, {}, "gun,foot,foot,foot", 3)
plan({g1, g1, g2}, {}, {}, "gun,gun,foot,foot", 2)
plan({g1, g2}, {g1}, {}, "gun,foot,foot,foot", 3)
plan({g1}, {g2}, {}, "gun,foot,foot,foot", 3) -- a borrowed defender
plan({g1, g2}, {}, {"gun"}, "gun,foot,foot,foot", 3)
repeat_first = true
plan({g1}, {}, {}, "gun,gun,gun,gun", 3) -- can still request more of this class
repeat_first = false

-- Same-step assignments, prior open requests and the pool itself.
memory.army.groups = {{role = "army", units = {11}}, {role = "pool", units = {12}}}
plan({g1, g2}, {}, {}, "gun,foot,foot,foot", 3)
memory.army.groups[1].slots = {{c = "gun", asked = true}}
plan({g1, g2}, {}, {}, "foot,foot,foot,foot", 4)
memory.army.groups[1].slots[1].asked = false
plan({g1, g2}, {}, {}, "foot,foot,foot,foot", 4)
memory.army.groups = {}

-- A special draw does not consume a free ordinary counter.
local available = stock(memory, {g1}, {}, {})
b.specialized_unit_chance_k = 1000
local got = choose(memory, {[3] = {"flame"}, [20] = {"gun"}}, {[20] = 3}, available, 1, 2)
assert(got[1] == "flame" and available.gun == 1)

-- Even with a special draw for every slot, temple classes fall
-- through to the regular counter and reuse any available troops.
for _, name in ipairs({"priest", "emissary", "prophet"}) do
    available = stock(memory, {g1}, {}, {})
    got = choose(memory, {[3] = {name}, [20] = {"gun"}, [2] = {"foot"}},
        {[20] = 3, [2] = 1}, available, 4, 2)
    assert(table.concat(got, ",") == "gun,foot,foot,foot" and available.gun == 0)
end
b.specialized_unit_chance_k = 0

-- Exercise the public naval selector, including its land fallback.
local view = {epoch = 3, epoch_count = 15, time = 0,
    costs = {{type = "foot", military = true}, {type = "gun", military = true}}}
local enemy = {types = {"enemy"}}
local land = army.select_naval(view, memory, 4, enemy, 100, {g1}, 3)
assert(table.concat(land.slots, ",") == "gun,foot,foot")
view.costs[3], view.costs[4] = {type = "boat", military = true}, {type = "escort", military = true}
memory.t.island = true
local sea = army.select_naval(view, memory, 4, enemy, 100, {{id = 13, type = "boat"}}, 3)
assert(table.concat(sea.slots, ",") == "boat,escort,escort")

-- A mixed force can be short of its goal. Each trace belongs to one subgroup.
local create = assert(find(army.attack_player, "create_group", {}))
view.town_x, view.town_y, view.era = 10, 9, 3
ai.time = function() return 0 end
ai.me = function() return 1 end
ai.unit = function(id) return {id = id, player = 1, x = 10, y = 9, attack = 6, hp = 55} end
ai.take = function() end
ai.move = function() return "ok" end
memory.cp = {}
local log, output = {}, print
print = function(line) log[#log + 1] = line end
create(view, memory, 1, 1, 2, "defend", nil, nil,
    {count = 5, held = {g1}, slots = {"foot", "boat"}, strength = 100, sea_k = 400})
print = output
assert(#log == 2)
assert(log[1]:find("size=2 held=1 slots=1 .*goal=5 "))
assert(log[2]:find("size=1 held=0 slots=1 .*goal=5 .* navy$"))
-- The same soldier can be a counter and a favorite. Keep the
-- source of each position when the selection becomes a formation.
memory.cp.favorite_land = "foot"
local part = create(view, memory, 0, 2, 2, "attack", nil, nil,
    {count=4, held={}, slots={"foot","foot","gun","foot"}, strength=100, sea_k=0,
     line_start=2})
assert(not part.slots[1].line and part.slots[2].line)
assert(not part.slots[3].line and part.slots[4].line)
print("Classic counter availability checks passed")
