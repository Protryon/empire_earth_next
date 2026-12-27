-- Run from the repository root with Lua 5.5. Exercise the live modules.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(root .. "units.lua")
local M = dofile(root .. "militia.lua")
package.loaded["classic_lua.units"] = U
local P = require("classic_lua.purchasing")
local bronze = {food=2640, gold=1320, iron=1320}
local view, memory, rm, people, lines, share
local output = print
print = function(line) lines[#lines + 1] = line end
function U.workers() return 150 end
function P.reserve_share() return share, bronze end
ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    unit = function(id) return people[id] end,
    units = function(q) return q.category == "citizen" and {1, 2} or {} end,
    reach = function() return true end,
    seen = function() return {99} end,
    move = function(ids, x, y, flags)
        assert(x == view.town_x and y == view.town_y and flags.forced)
        print("move " .. table.concat(ids, ","))
        return "ok", nil, #ids
    end,
}

local function start(count, kind)
    lines, people, share = {}, {}, 1000
    view = {epoch=2, era=ERA.copper, time=5000, town_x=32, town_y=33,
            stock={food=3553, wood=38, stone=70, gold=1306, iron=1221}}
    R.begin_step(view)
    memory = {cp={epoch=2, era=ERA.copper}, civ={advancing=true}, me=2, town_x=32, town_y=33,
              t={personality={claim_needed=true, militia=true}, cheats={}}}
    rm = R.state(memory)
    rm.danger, rm.mine_orders = {{x=9, y=11, t=view.time}}, {}
    for i = 1, count do
        people[i] = {id=i, x=9, y=11, category="citizen", player=2, action="gather", hp=10, attack=1}
        R.add_gatherer(rm, i, kind or "iron")
        rm.mine_orders[i] = 88
    end
    people[99] = {id=99, x=9, y=12, category="soldier", player=3, hp=500, attack=80}
end

-- A warning cannot release the Bronze reserve by pulling every miner
-- off iron. Losing the whole crew can still force a release.
start(12)
R.add_gatherer(rm, 20, "gold")
people[20] = {id=20, x=31, y=30, category="citizen", player=2}
M.flee(view, memory)
assert(#lines == 0 and #rm.lists.iron == 12 and #rm.lists.idle == 0)
for i = 1, 12 do assert(rm.mine_orders[i] == 88) end
local function can(cost, class, n)
    return P.can_afford(view, memory, cost, n or 1, class)
end
assert(not can({food=914}, "soldier") and not can({food=50, gold=125}, "priest", 2))
R.add_idle_batch(rm, {1,2,3,4,5,6,7,8,9,10,11,12})
assert(#rm.lists.idle == 12 and rm.lists.gold[1] == 20 and not next(rm.mine_orders))
assert(can({food=913}, "soldier") and can({wood=1}, "ship"))
assert(can({food=914}, T.C.citizen) and can({food=914}, T.C.female_citizen))
assert(not can({gold=1307}, "priest") and #lines == 0)
assert(can({food=50, gold=125}, "priest", 2))
assert(lines[1] == "classic_lua reserve.release kind=iron share=1000 pending=1 gold=1 iron=0"
    .. " need=99 draw=gold class=priest n=2")
assert(can({food=914}, "soldier") and #lines == 1)
R.begin_step(view)
assert(can({food=914}) and #lines == 2)
assert(lines[2]:find("need=99 draw=food class=tech n=1", 1, true))
R.add_gatherer(rm, 21, "iron")
assert(not can({food=914}, "soldier") and can({food=913}, "soldier"))

-- Danger leaves the crew intact. A blocked route under an enemy tower
-- preserves the receipt and its reason as consecutive log entries.
start(2, "gold")
people[2].x = 25
view.stock.iron = 1320
M.flee(view, memory)
assert(#lines == 0 and rm.mine_orders[1] == 88 and rm.mine_orders[2] == 88)
assert(not can({gold=1}, "priest"))
people[2].x = 10
memory.worker_towers = {{x=9, y=11, radius=4, until_ms=8000}}
M.flee(view, memory)
assert(lines[1] == "move 1,2" and lines[2] == "classic_lua tower.recall gather=2 build=0 other=0")
assert(lines[3] == "classic_lua reserve.empty source=tower gold=2/0 iron=0/0 pending=1")
assert(can({gold=1}, "priest") and lines[4]:find("kind=gold", 1, true))

start(2)
M.on_events(memory, {{kind="attacked", unit=1, attacker=99}}, view.time)
assert(not table.concat(lines, "\n"):find("move ", 1, true))
assert(#rm.lists.iron == 2 and #rm.lists.idle == 0 and rm.mine_orders[1] and rm.mine_orders[2])
for _, reason in ipairs({"epoch", "share", "pending", "disabled"}) do
    start(2)
    view.stock.gold = 1320
    if reason == "epoch" then
        memory.cp.epoch, memory.cp.era = 3, ERA.bronze
        view.epoch, view.era = 3, ERA.bronze
    end
    if reason == "share" then share = 500 end
    if reason == "pending" then memory.civ.advancing = false end
    if reason == "disabled" then memory.t.personality.claim_needed = false end
    memory.worker_towers = {{x=9, y=11, radius=4, until_ms=8000}}
    M.flee(view, memory)
    local before = #lines
    if reason == "epoch" then assert(before == 2) end
    if reason == "pending" then assert(lines[3]:find("pending=0", 1, true)) end
    assert(can({iron=30}, "soldier") == (reason ~= "disabled"))
    assert(#lines == before)
end
-- One remaining miner still has a job. Only a distant advance and
-- superior pressure justify another order against that reserve.
local in_production
function ai.class(name)
    return {category=name == "catapult" and "siege" or "soldier", speed=10, attack=5,
            domain=name == "ship" and "sea" or "land", medic=name == "medic"}
end
function U.military_in_production_now() return in_production end
local function emergency(kind)
    start(1, kind)
    memory.t.personality.demand_split = true
    view.epoch, view.era = 3, ERA.bronze
    view.army_count, view.army_strength, view.threat_strength = 13, 20, 21
    view.stock.iron, view.stock.gold = 1400, 1400
    view.stock[kind], view.income = 1221, {[kind]=32}
    in_production = 2
end
for _, kind in ipairs({"iron", "gold"}) do
    emergency(kind)
    assert(can({wood=30}, "soldier") and #lines == 0)
    local cost = {[kind]=30}
    assert(not can(cost) and not can(cost, "medic") and not can(cost, "ship"))
    assert(not can(cost, "catapult") and not can(cost, "soldier", 2))
    assert(not can({[kind]=1222}, "soldier") and #lines == 0)
    assert(can(cost, "soldier") and can(cost, "soldier") and #lines == 1)
    assert(lines[1] == "classic_lua defense.thin metal=" .. kind .. " army=13 class=soldier n=1")
    assert(#rm.lists[kind] == 1 and rm.mine_orders[1] == 88)
    -- Payment in the same step fills the last slot.
    in_production = 3
    assert(not can(cost, "soldier"))
end
for _, change in ipairs({
    function() view.army_count = 16 end,
    function() view.income.iron = 33 end,
    function() view.threat_strength = 20 end,
    function() view.era = ERA.copper end,
    function() memory.t.island = true end,
    function() memory.t.deathmatch = true end,
    function() memory.t.planets = true end,
    function() memory.t.personality.claim_needed = false end,
    function() memory.t.personality.demand_split = false end,
    function() R.add_gatherer(rm, 21, "iron") end,
}) do
    emergency("iron")
    change()
    assert(not can({iron=30}, "soldier") and #lines == 0)
end
print = output
print("Classic Bronze reserve trace checks passed")
