-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local function d2(x, y, a, b)
    return (x - a)^2 + (y - b)^2
end

package.loaded["classic_lua.resource"] = {
    d2 = d2,
    state = function(memory) return memory.rm end,
    add_idle = function() end,
    add_idle_batch = function() end,
    drops = function() return {} end,
}
local units = {
    [1] = {id=1, player=2, x=1, y=1, category="citizen", hp=100, attack=1},
    [2] = {id=2, player=2, x=2, y=1, category="citizen", hp=100, attack=1},
    [3] = {id=3, player=3, x=1, y=2, category="soldier", hp=100, attack=1},
}
local residents, orders, soldiers = {1}, {}, {}
ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    unit = function(id) return units[id] end,
    units = function(q)
        return q.category == "citizen" and residents or q.category == "soldier" and soldiers or {}
    end,
    seen = function() return {3} end,
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    move = function(ids, _, _, options)
        assert(options.forced)
        orders[#orders+1] = "run " .. table.concat(ids, ",")
    end,
    attack = function(ids, target)
        assert(target == 3)
        orders[#orders+1] = "fight " .. table.concat(ids, ",")
    end,
}

local M = dofile("data/ai/classic_lua/militia.lua")
local function start()
    residents = {1}
    return {me=2, town_x=30, town_y=1, t={personality={militia=true}}, rm={}}
end

local function hit(memory, time, enemy_hp, expected)
    orders = {}
    units[3].hp = enemy_hp
    M.on_events(memory, {{kind="attacked", unit=1, attacker=3}}, time)
    local result = table.concat(orders, ";")
    assert(result == expected, time .. " expected " .. expected .. ", got " .. result)
end

-- A losing assessment leaves the worker alone. If help arrives,
-- a later assessment can still finish a small fight at the work site.
local m = start()
hit(m, 0, 100, "")
hit(m, 1000, 25, "")
hit(m, 4000, 25, "fight 1")
assert(not m.militia.retreat)

-- A tower withdrawal (or a save made during an old retreat) still
-- protects the returning worker. Do not restart a timer on a new hit.
m = start()
m.militia = {retreat={[1]=0}}
hit(m, 4000, 25, "")
hit(m, 8000, 40, "fight 1")
assert(not m.militia.retreat[1])
m = start()
m.militia = {retreat={[1]=0}}
hit(m, 4000, 100, "")
hit(m, 8000, 60, "")
hit(m, 12000, 60, "fight 1")

m = start()
m.militia = {retreat={[1]=0}}
residents = {1, 2}
hit(m, 4000, 60, "fight 2")

-- The two equally near soldiers arrive in reverse ID order. Only
-- dispatched soldiers should be withheld from regular group orders.
soldiers = {6, 5, 4}
for _, id in ipairs(soldiers) do
    units[id] = {id=id, player=2, category="soldier", hp=100, attack=1,
        x=id == 6 and 9 or 2, y=1}
end
m = start()
m.cp = {epoch=2, era=ERA.copper}
hit(m, 0, 100, "fight 4,5")
assert(m.militia.fight[4] == 20000 and m.militia.fight[5] == 20000)
assert(m.militia.fight[6] == nil)
hit(m, 4000, 300, "fight 4,5,6")
assert(m.militia.fight[6] == 24000)

-- Only one raider is targetable. Log the number behind the odds
-- as well, including when the defender decides to hold.
do
    local say, notes = print, {}
    print = function(s) notes[#notes + 1] = s end
    m = start()
    m.cp, m.t.sees_all = {epoch=2, era=ERA.copper}, true
    ai.enemy_force = function() return 3, 100, 2 end
    hit(m, 0, 100, "fight 4,5")
    ai.enemy_force = function() return 16, 1511, 199 end
    hit(m, 4000, 100, "")
    print, ai.enemy_force = say, nil
    local text = table.concat(notes, "\n")
    assert(text:match("militia fight citizens=0 soldiers=2 raiders=1 [^\n]*at=1,1 assessed=3 remote=1"))
    assert(text:match("militia%.hold at=1,1 [^\n]*raiders=1 alarm=0 assessed=16 remote=1"))
end

m = start()
m.cp = {epoch=1, era=ERA.stone}
hit(m, 0, 100, "fight 6,5,4")

-- Optional first argument selects the staged soldier-only trial.
if arg and arg[1] then
    M = dofile(arg[1])
    soldiers = {4}
    units[4].range, units[1].range = 500, 500
    units[7] = {id=7, player=3, x=1, y=3, category="soldier", hp=1, attack=1}
    ai.seen = function() return {3, 7} end
    ai.attack = function(ids, target)
        orders[#orders+1] = target .. ":" .. table.concat(ids, ",")
    end
    local function defend(epoch, near_hp, far_hp, expected)
        local memory = start()
        memory.cp = {epoch=epoch, era=epoch}
        units[7].hp = far_hp
        hit(memory, 0, near_hp, expected)
    end
    -- Both defenders are needed. The soldier can finish the farther raider,
    -- but the citizen stays on the nearest even if its HP is already reserved.
    defend(2, 40, 1, "3:1;7:4")
    defend(2, 1, 40, "3:4,1")
    defend(1, 40, 1, "3:4,1")
    units[4].range = 100
    defend(2, 40, 1, "3:4,1")
end


-- Preserve list identity, survivor order and the last position of repeated IDs.
package.loaded["classic_lua.tune"] = {C = {}}
local resources = dofile("data/ai/classic_lua/resource.lua")
for _, ids in ipairs({{}, {2}, {2, 5, 3, 9, 2}, {1, 2, 3, 4, 5, 6}}) do
    local function roster()
        return {lists={idle={2, 4}, food={1, 3, 5}, wood={6}, iron={}}}
    end
    local actual, expected = roster(), roster()
    local idle = actual.lists.idle
    for _, id in ipairs(ids) do resources.add_idle(expected, id) end
    resources.add_idle_batch(actual, ids)
    assert(actual.lists.idle == idle)
    for key, list in pairs(expected.lists) do
        assert(table.concat(actual.lists[key], ",") == table.concat(list, ","))
    end
end

-- A dense town under attack. Use the real resource lists so an untouched
-- worker must keep both the job and the reservation on its patch.
package.loaded["classic_lua.resource"] = resources
resources.unit = ai.unit
M = dofile("data/ai/classic_lua/militia.lua")
local attackers, moves, screen
ai.seen = function() return attackers end
ai.units = function(q)
    if q.category == "citizen" then return residents end
    if q.category == "soldier" then return {900} end
    return {901}
end
ai.can_hurt = function() return true end
ai.reach = function() return true end
ai.attack = function(ids, target)
    assert(#ids == 1 and ids[1] == 900 and target == 501)
    screen = screen + 1
    return "ok", nil, 1
end
ai.move = function(ids, x, y, options)
    assert(#ids > 0 and options.forced and x == 36 and y == 20)
    moves[#moves + 1] = table.concat(ids, ",")
end

local function raid(count, epoch, deathmatch, builder, foes)
    local memory = start()
    memory.town_x, memory.town_y = 36, 20
    memory.cp, memory.t.deathmatch = {epoch=epoch, era=epoch}, deathmatch
    memory.rm = nil
    local rm = resources.state(memory)
    rm.mine_orders = {}
    residents, attackers, moves, screen = {}, {}, {}, 0
    for id = 1, count do
        units[id] = {id=id, player=2, x=26, y=20, category="citizen", action="gather", hp=100, attack=1}
        residents[id], rm.lists.iron[id], rm.mine_orders[id] = id, id, true
    end
    units[1].x = 20
    units[2].x = 17                         -- three tiles from melee
    units[3].x, units[3].y = 20, 18         -- seven from a five-tile bow
    units[4].x = 24                         -- four from the hit, outside weapon reach
    units[5].x = 25
    if builder then
        units[1].action = "build"
        units[2].inside, units[3].inside = 99, 99
    end
    for i = 1, foes or 5 do
        local id = 500 + i
        attackers[i] = id
        units[id] = {id=id, player=3, x=14, y=20, category="soldier", hp=1000, attack=100}
    end
    units[502].x, units[502].y, units[502].range = 20, 11, 500
    units[900] = {id=900, player=2, x=30, y=20, category="soldier", hp=100, attack=1}
    M.on_events(memory, {{kind="attacked", unit=1, attacker=501}}, 1000)
    assert(screen == 1 and memory.militia.fight[900] == 13000)
    return memory
end

local function working(memory, count)
    assert(#moves == 0 and not memory.militia.retreat)
    assert(#memory.rm.lists.idle == 0 and #memory.rm.lists.iron == count)
    for k=1,count do assert(memory.rm.lists.iron[k] == k and memory.rm.mine_orders[k]) end
end
local dense = raid(20, 2)
working(dense, 20)
assert(dense.militia.home_evacuation == 1000)
assert(resources.danger_at(dense, 30, 20) and not resources.danger_at(dense, 31, 20))
M.flee({time=2000, town_x=36, town_y=20}, dense)
working(dense, 20)
-- An overlapping zone from an old save cannot pull more miners off the patch.
table.insert(dense.rm.danger, {x=17, y=20, t=1000, flee_radius2=64})
M.flee({time=3000, town_x=36, town_y=20}, dense)
working(dense, 20)
-- Several simultaneous hits, then a second alarm after the cooldown.
local hits = {{kind="attacked", unit=1, attacker=501}, {kind="attacked", unit=2, attacker=502}}
M.on_events(dense, hits, 5000)
assert(dense.militia.home_evacuation == 5000 and #dense.rm.danger == 3 and screen == 1)
M.flee({time=5000, town_x=36, town_y=20}, dense)
working(dense, 20)

local original_print, zone = print
print = function(line)
    if line:find("classic_lua militia.zone ", 1, true) == 1 then zone = line end
end
for _, args in ipairs({{23, 2, false, true}, {19, 2}, {20, 1}, {20, 2, true}, {201, 2, false, false, 60}}) do
    local all = raid(table.unpack(args))
    assert(zone == "classic_lua militia.zone at=20,20 source=militia flee=0")
    M.flee({time=2000, town_x=36, town_y=20}, all)
    working(all, args[1])
end

-- A boat hit marks the shore for future jobs but leaves land workers in place.
for _, x in ipairs({27, 28}) do
    local memory = raid(20, 2)
    memory.t.personality.naval_flee = true
    units[901] = {id=901, player=2, x=x, y=20, category="boat"}
    units[902] = {id=902, player=3, x=x, y=15, category="ship"}
    M.on_events(memory, {{kind="attacked", unit=901, attacker=902}}, 2000)
    assert(zone == "classic_lua militia.zone at=" .. x .. ",20 source=naval flee=0")
    M.flee({time=3000, town_x=36, town_y=20}, memory)
    working(memory, 20)
end
print = original_print
print("Classic worker continuity checks passed")
