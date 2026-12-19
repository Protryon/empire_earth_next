-- Run from the repository root with Lua 5.5.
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

local m = start()
hit(m, 0, 100, "run 1")
hit(m, 4000, 25, "")
hit(m, 8000, 40, "fight 1")
hit(m, 12000, 100, "run 1")

m = start()
hit(m, 0, 100, "run 1")
hit(m, 8000, 60, "")
hit(m, 12000, 60, "fight 1")

m = start()
hit(m, 0, 100, "run 1")
residents = {1, 2}
hit(m, 4000, 60, "fight 2")

-- A second real retreat resets the hold. A fresh assessment with favorable
-- odds must not interrupt that hold.
m = start()
hit(m, 0, 100, "run 1")
hit(m, 4000, 100, "run 1")
hit(m, 8000, 25, "")
hit(m, 12000, 40, "fight 1")

m = start()
m.rm = {danger={{x=1,y=1}}, lists={food={1}}}
package.loaded["classic_lua.resource"].RES = {"food"}
M.flee({time=100, town_x=30, town_y=1}, m)
hit(m, 4100, 25, "")
hit(m, 8100, 25, "fight 1")

-- The two equally near soldiers arrive in reverse ID order. Only
-- dispatched soldiers should be withheld from regular group orders.
soldiers = {6, 5, 4}
for _, id in ipairs(soldiers) do
    units[id] = {id=id, player=2, category="soldier", hp=100, attack=1,
        x=id == 6 and 9 or 2, y=1}
end
m = start()
m.cp = {epoch=2}
hit(m, 0, 100, "fight 4,5")
assert(m.militia.fight[4] == 20000 and m.militia.fight[5] == 20000)
assert(m.militia.fight[6] == nil)
hit(m, 4000, 300, "fight 4,5,6")
assert(m.militia.fight[6] == 24000)

m = start()
m.cp = {epoch=1}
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
        memory.cp = {epoch=epoch}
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
