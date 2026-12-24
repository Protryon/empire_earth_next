-- Check the repair overlay with a small set of observed units.
local root = assert(arg[1], "expected the prepared overlays directory")
local policy = arg[2] or "fixguard"
package.path = root .. "/" .. policy .. "/?.lua;data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local civ = require("classic_lua.civ")
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local repair
for i = 1, math.huge do
    local name, fn = debug.getupvalue(civ.update, i)
    assert(name, "repair pass missing")
    if name == "repair_buildings" then repair = fn; break end
end

local view = {time = 60000, era = ERA.copper, town_x = 20, town_y = 20}
local memory = {me = 1, allies = {[3] = true}, t = {behavior = {drop_off_distance = 9}}}
local damaged = {id = 10, type = C.hospital, hp = 79, hp_max = 100, x = 20, y = 20, built = true, attacker = 30}
local safe = {id = 11, type = C.settlement, hp = 10, hp_max = 100, x = 30, y = 20, built = true}
local enemy = {id = 30, type = "archer", player = 2, x = 26, y = 20, hp = 5, action = "attack", range = 300}
local tower = {id = 40, type = "b_guard_tower_copper", x = 21, y = 20, attack = 10, range = 500, hp = 1}
local soldier = {id = 50, type = "spear", x = 25, y = 20, attack = 5, action = "attack", hp = 1}
local people = {[10] = damaged, [11] = safe, [20] = {id = 20, x = 19, y = 20}, [30] = enemy}
local calls, selected, hurt = 0, nil, true
local by_food = policy == "fed" or policy == "thin" or policy == "either"
local sea = by_food or policy == "shorecover" or policy == "standstore" or policy == "guardstore"
local raiders, guards = {30}, 0
ai = {
    unit = function(id) return people[id] end,
    units = function(q)
        if q.category == "citizen" then assert(q.idle); return {20} end
        if q.category == "soldier" then
            if q.near[3] == 24 then return {50, 51} end
            assert(q.near[1] == damaged.x and q.near[3] == 8)
            return people[50] and {50} or {}
        end
        assert(q.category == "building")
        if not q.near then return {10, 11} end
        assert(q.built and q.near[1] == enemy.x)
        return people[40] and {40} or {}
    end,
    can_hurt = function(_, target) assert(target == enemy.type); return hurt end,
    reach = function() return true end,
    seen = function(q)
        assert(q.enemy and q.armed and q.category == "soldier" and q.limit == 4)
        return raiders
    end,
    attack = function(ids, target)
        assert(target == enemy.id and #ids == 2 and ids[1] == 50 and ids[2] == 51)
        guards = guards + 1
        return "ok", nil, 2
    end,
    repair = function(ids, target)
        assert(ids[1] == 20 and #ids == 1)
        calls, selected = calls + 1, target
        return "ok"
    end,
}

local function expect(id)
    R.begin_step(view)
    calls, selected = 0, nil
    repair(view, memory)
    assert(calls == 1 and selected == id, "wanted " .. id .. ", got " .. tostring(selected))
end

if by_food then
    local price = 40
    local U = require("classic_lua.units")
    U.cost = function(k) assert(k == C.citizen); return {food = price} end
    local staffed, plots = {}, {}
    for id = 101, 108 do
        people[id] = {id = id, type = C.farm, built = true}
        plots[#plots+1], staffed[id] = id, 1
    end
    local units = ai.units
    ai.units = function(q)
        if q.type == C.farm then return plots end
        return units(q)
    end
    ai.gatherers = function() return staffed end
    view.income, view.stock = {food = 120}, {food = 200}
    local rich = policy == "thin" and 10 or 11
    local thin = policy == "fed" and 10 or 11
    expect(rich)
    memory.t.deathmatch = true
    expect(10)
    memory.t.deathmatch = false
    staffed[108] = 0
    expect(thin)
    staffed[108], people[108].built = 1, false
    expect(thin)
    people[108].built, view.income.food = true, 119
    expect(thin)
    view.income.food, view.stock.food = 120, 199
    expect(thin)
    view.stock.food, price = 200, 50
    expect(thin)
    if policy == "fed" then price = 40 end
end

expect(11)  -- unprotected, the same worker can take another job
enemy.category = "ship"
expect(sea and 10 or 11)
enemy.category = nil
damaged.type = C.dock
expect(sea and 10 or 11)
damaged.type = C.settlement
expect(policy == "standstore" and 10 or 11)
if policy == "guardstore" then
    enemy.category = "soldier"
    people[50] = soldier
    soldier.action = "move"
    people[51] = {id = 51, type = "spear", attack = 5, action = "idle", hp = 10}
    raiders = {30, 31, 32, 33}
    expect(11)
    assert(guards == 0)
    raiders = {30}
    expect(11)
    expect(11)
    assert(guards == 1 and memory.militia.fight[51] == view.time + 12000)
    people[50], people[51], enemy.category, soldier.action = nil, nil, nil, "attack"
end
damaged.type = C.granary
expect(policy == "cropcover" and 10 or 11)
damaged.built = false
expect(11)
damaged.type, damaged.built = C.hospital, true
view.era = ERA.stone
expect(10)
view.era = ERA.bronze
people[30] = nil
expect(10)
people[30] = enemy
for _, field in ipairs({{"hp", 0}, {"player", 1}, {"player", 3}, {"player", 0},
                         {"action", "move"}, {"inside", 99}, {"x", 27}}) do
    local k, original = field[1], enemy[field[1]]
    enemy[k] = field[2]
    expect(10)
    enemy[k] = original
end
people[40] = tower
expect(10)
tower.range = 400
expect(11)
tower.range, hurt = 500, false
expect(11)
people[40], people[50] = nil, soldier
expect(11)
hurt = true
expect(10)
soldier.action = "move"
expect(11)
enemy.action = "move"
expect(10)
damaged.hp = 80
expect(11)

print("Classic repair cover checks passed")
