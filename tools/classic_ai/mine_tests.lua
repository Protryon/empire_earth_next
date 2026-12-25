-- Run with Lua 5.5 from the repository root.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local M = require("classic_lua.militia")
local units, orders, m, foe, helpers, blocked, count, refused
local towers, raid
ai = {
    unit = function(id) return units[id] end,
    units = function(q)
        assert(q.near[1] == 10 and q.near[2] == 10 and q.near[3] == 9)
        if q.category == "building" then
            assert(q.built)
            return towers
        end
        assert(q.category == "soldier")
        return helpers
    end,
    seen = function(q)
        assert(q.enemy and q.armed and q.category == "soldier")
        if q.near[3] == 10 then
            assert(q.near[1] == 10 and q.near[2] == 10)
            return raid
        end
        assert(q.near[3] == 4)
        return foe and {4} or {}
    end,
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    can_hurt = function(a, b) return (a == "spear" or a == "guard_tower") and b == "sword" end,
    reach = function() return blocked ~= "land" end,
    tile = function() return {continent=blocked == "water" and 0 or 1} end,
    gatherers = function() return {[3]=count} end,
    gather = function(ids, mine)
        assert(#ids == 1 and ids[1] == 1 and mine == 3)
        orders[#orders+1] = "gather"
        return "ok", nil, 1
    end,
    move = function(ids, x, y, options)
        assert(#ids == 1 and ids[1] == 1 and options.forced)
        local u = units[1]
        assert(R.d2(u.x, u.y, x, y) > 0 and R.d2(u.x, u.y, x, y) <= 4)
        assert(R.d2(10, 10, x, y) <= 9 and (x ~= 10 or y ~= 10))
        if refused then return "error", nil, 0 end
        orders[#orders+1] = "move"
        u.tx, u.ty, u.action, u.target = x, y, "move", nil
        return "ok", nil, 1
    end,
}

local function setup()
    units = {
        [1]={id=1, category="citizen", player=1, x=9, y=10, held="lua", action="move", tx=5, ty=10},
        [2]={id=2, category="citizen", player=1, x=10, y=9, held="lua", action="gather", target=3},
        [3]={id=3, kind="gold", player=0, x=10, y=10, amount=2500},
        [4]={id=4, category="soldier", player=2, x=8, y=10, type="sword", range=100, attack=40},
        [5]={id=5, category="soldier", player=1, x=15, y=12, type="spear", attack=30, speed=7, hp=200},
        [6]={id=6, category="building", player=1, x=11, y=14, type="guard_tower", attack=50, range=500},
    }
    towers, raid = {}, {4}
    orders, blocked, count, foe, helpers, refused = {}, nil, 5, true, {5}, false
    m = {me=1, militia={}, t={personality={militia=true},behavior={mining_limit=6}}, cp={era=ERA.bronze}}
    R.state(m).mine_orders = {[1]=3, [2]=3}
end

local function hit(time)
    R.begin_step{time=time}
    -- Keep the independent four-second local army assessment out of this fixture.
    m.militia.last = time
    M.on_events(m, {{kind="attacked", unit=1, attacker=4}}, time)
end

local function step(time)
    R.begin_step{time=time}
    M.flee({time=time}, m)
end

-- The engine can already have replaced gather with move when Lua sees
-- the damage. Only the interrupted worker receives an order.
setup()
step(0)
assert(#orders == 0)
hit(1000)
assert(#orders == 1 and orders[1] == "move" and m.militia.dodging[1].mine == 3)
hit(1050)
step(1850)
assert(#orders == 1)
foe = false
step(2000)
assert(#orders == 2 and orders[2] == "gather" and not m.militia.dodging)
assert(m.rm.mine_orders[1] == 3 and m.rm.mine_orders[2] == 3 and R.gatherers(3) == 6)

-- Never recruit a bystander, a worker with a different job, or an
-- ally. The step needs a live mine, a reachable guard and safe land.
for _, change in ipairs({
    function() m.rm.mine_orders[1] = nil end,
    function() m.allies = {[2]=true} end,
    function() m.t.personality.militia = false end,
    function() units[1].held = "human" end,
    function() units[1].inside = 10 end,
    function() units[1].action = "build" end,
    function() units[1].action, units[1].target = "gather", 99 end,
    function() units[1].player = 3 end,
    function() units[3].amount = 0 end,
    function() units[3].x = 13 end,
    function() units[4].range = 500 end,
    function() units[4].x = 6 end,
    function() helpers = {} end,
    function() units[5].x = 20 end,
    function() units[5].speed = 0 end,
    function() units[5].type = "medic" end,
    function() units[5].inside = 9 end,
    function() blocked = "land" end,
    function() blocked = "water" end,
    function() m.worker_towers = {{x=10,y=10,radius=5,until_ms=9999}} end,
    function() refused = true end,
}) do
    setup()
    change()
    hit(1000)
    assert(#orders == 0 and not m.militia.dodging)
end

-- The tower can reach both the mine and an attacker exactly on its range
-- boundary. Recheck how many enemies are visible before taking another step.
setup()
helpers, towers, raid = {}, {6}, {4,7,8,9}
hit(1000)
assert(#orders == 1 and orders[1] == "move")
raid[5] = 10
step(2000)
assert(#orders == 1)
foe = false
step(3000)
assert(#orders == 2 and orders[2] == "gather" and not m.militia.dodging)

for _, change in ipairs({
    function() units[6] = nil end,
    function() units[6].type = "barracks" end,
    function() units[6].attack = 0 end,
    function() units[6].range = nil end,
    function() units[6].range = 499 end, -- mine only
    function() units[6].x = 6 end,      -- enemy only
    function() units[6].x = 16 end,
    function() units[4].type = "immune" end,
    function() raid = {4,7,8,9,10} end,
}) do
    setup()
    helpers, towers = {}, {6}
    change()
    hit(1000)
    assert(#orders == 0 and not m.militia.dodging)
end

-- A soldier in reach retains priority even during a larger fight.
setup()
towers, raid = {6}, {4,7,8,9,10}
hit(1000)
assert(#orders == 1 and orders[1] == "move")

-- Stop instead of interrupting newer orders or refilling a full patch.
for _, change in ipairs({
    function() units[1] = nil end,
    function() units[1].tx = 40 end,
    function() units[1].action = "build" end,
    function() units[1].player = 2 end,
    function() units[1].held = "human" end,
    function() units[3].amount = 0 end,
    function() m.rm.mine_orders[1] = 9 end,
    function() count = 6 end,
}) do
    setup()
    hit(1000)
    change()
    foe = false
    step(2000)
    assert(#orders == 1 and not m.militia.dodging)
end

setup()
units[1].action, units[1].target = "gather", 3
hit(1000)
helpers = {}
step(2500)
assert(#orders == 1)
step(16000)
assert(#orders == 1 and not m.militia.dodging)
print("Local mine defense checks passed")
