-- A settlement consumes its crew for promotion. Exercise the same
-- dispatch used both when choosing the site and every two seconds.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local Civ = require("classic_lua.civ")
local P = require("classic_lua.purchasing")
local function helper(name)
    for i = 1, math.huge do
        local key, fn = debug.getupvalue(P.upkeep, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local fill, choose = helper("fill_garrison"), helper("choose_garrison")

local view, memory, units, available, orders, grants, hostile, result
ai = {
    unit = function(id) return units[id] end,
    units = function(q)
        assert(q.category == "citizen" and q.near[3] == 60)
        return available
    end,
    class = function() return {garrison=5} end,
    reach = function() return true end,
    enemy_near = function(x, y) return hostile and x == 50 and y == 10 end,
    garrison = function(ids, target)
        assert(target == 1)
        orders[#orders+1] = table.concat(ids, ",")
        if result == "partial" then return "ok", "none", 1 end
        if result then return "refused", result, 0 end
        return "ok", "none", #ids
    end,
    garrison_fill = function(id, n)
        grants[#grants+1] = n
        local u = units[id]
        u.garrisoned = 2 * u.garrisoned + n
        assert(u.garrisoned < 5, "the arriving crew needs space")
        return true
    end,
}
R.sees_all = true
local function reset()
    view = {time=60000, era=ERA.bronze}
    memory = {t={fills_garrison=true, personality={demand_split=true}},
              civ={garrison=1, garrison_t=view.time}}
    units = {[1]={id=1, type=C.settlement, x=50, y=10, garrisoned=0}}
    available, orders, grants, hostile, result = {2,3,4}, {}, {}, false, nil
    for _, id in ipairs(available) do
        units[id] = {id=id, type=C.citizen, category="citizen", x=10, y=10, action="gather"}
        R.add_gatherer(R.state(memory), id, "iron")
    end
    R.begin_step(view)
end
local function route()
    view.time = view.time + 2000
    R.begin_step(view)
    fill(view, memory, 1)
end

-- The Standard island spear opening pays with real workers even
-- when the manifest allows a free top-up. Other starts are unchanged.
for _, mode in ipairs({"opening", "planet", "deathmatch", "legacy"}) do
    reset()
    memory.t.island = true
    memory.t.planets = mode == "planet"
    memory.t.deathmatch = mode == "deathmatch"
    if mode ~= "legacy" then memory.spears = {} end
    route()
    assert(#orders == 1 and orders[1] == "2,3,4", mode)
    assert(#grants == (mode == "opening" and 0 or 1), mode)
    if mode == "opening" then
        assert(units[1].garrisoned == 0)
        for _, id in ipairs(available) do units[id].action = "garrison" end
        route()
        assert(#orders == 1 and #grants == 0, "a walking crew cannot fill the empty seats")
    end
end

-- One citizen can take many routing passes to arrive. The other
-- gatherers stay at work even when an idle replacement appears.
reset()
fill(view, memory, 1)
fill(view, memory, 1)
assert(#orders == 1 and orders[1] == "2" and #grants == 1 and grants[1] == 4)
units[2].action, units[3].action = "garrison", "idle"
for i = 1, 30 do route() end
assert(#orders == 1 and #memory.rm.lists.iron == 2)
units[2], available = nil, {3,4}
route()
assert(#orders == 2 and orders[2] == "3" and #grants == 1, "replace a missing worker once")
units[3].action = "build"
route()
assert(#orders == 3 and orders[3] == "4", "release a changed job")

-- Partial progress leaves room for exactly the remaining crew. With
-- no grant the replacement count must also include the citizens inside.
reset()
memory.t.fills_garrison = false
for _, id in ipairs(available) do units[id].action = "idle" end
route()
assert(orders[1] == "2,3,4")
units[1].garrisoned, units[2] = 1, nil
units[3].action, units[4].action = "garrison", "garrison"
available = {5,6,7}
for _, id in ipairs(available) do units[id] = {id=id, x=46, y=10, action="idle"} end
route()
assert(orders[2] == "5,6" and #grants == 0)
reset()
units[1].garrisoned = 1
route()
assert(grants[1] == 2 and units[1].garrisoned == 4)

-- An attacked destination or an unsafe order releases the training
-- hold and leaves the home gatherers in their existing jobs.
for _, why in ipairs({"enemy", "recent", "crossing", "unsafe_dispatch"}) do
    reset()
    if why == "enemy" then hostile = true
    elseif why == "recent" then memory.rm.danger = {{x=50,y=11}}
    elseif why == "crossing" then memory.worker_towers = {{x=30,y=10,radius=6,until_ms=80000}}
    else result = why end
    route()
    assert(not memory.civ.garrison and not memory.civ.garrison_t, why)
    assert(#orders == (result and 1 or 0) and #grants == 0 and #memory.rm.lists.iron == 3, why)
end
reset()
route()
hostile, units[2].action = true, "garrison"
route()
assert(#orders == 1 and not memory.civ.garrison and not memory.civ.settlement_crew,
    "release an attacked site even with a crew in transit")
for _, action in ipairs({"idle", "gather"}) do
    reset()
    memory.worker_towers = {{x=30,y=10,radius=6,until_ms=80000}}
    units[2].action, units[3].action, units[3].x = action, action, 48
    route()
    assert(orders[1] == "3" and grants[1] == 4, "select a safe local worker")
end
for _, why in ipairs({"refused", "partial"}) do
    reset()
    view.era = ERA.stone
    units[2].waiting, units[3].waiting, result = true, true, why
    route()
    assert(#memory.rm.lists.iron == 3 and #grants == 0, why)
    if why == "partial" then units[2].action = "garrison" end
    result = nil
    route()
    assert(#orders == 2 and #grants == 1 and grants[1] == 3, why)
end

-- Both buildings are clear. A tower covers only the road to the
-- first choice. The nearer site can still promote on this check.
local citizens = ai.units
function ai.units(q)
    if q.type == C.town_center then return {10} end
    if q.type == C.capitol then return {} end
    if q.type == C.settlement then return {1,8} end
    return citizens(q)
end
function ai.resources() return {} end
-- An order for the second seat repeatedly starts and fails. Preserve
-- its reservation while walking, but restart the timeout only when
-- someone actually arrives.
reset()
memory.t.fills_garrison = false
units[1].garrisoned = 3
units[2].x, units[2].action, units[3].x = 48, "idle", 49
for i = 1, 60 do
    units[3].action = i % 2 == 0 and "garrison" or "idle"
    route()
    assert(orders[i] == (i % 2 == 0 and "2" or "2,3"))
end
route()
assert(#orders == 60 and memory.civ.settlement_trip.room == 2)
units[3].action = "idle"
route()
assert(#orders == 60, "a lost order cannot restart a blocked attempt")
units[1].garrisoned, units[3].inside = 4, 1
route()
assert(#orders == 61 and orders[61] == "2" and memory.civ.settlement_trip.first == view.time)
units[2].action = "garrison"
route()
assert(#orders == 61, "the last seat is still reserved")

function U.is_requested() return false end
function U.workers() return 24 end
for _, held in ipairs({false, true}) do
    reset()
    if not held then memory.civ = {} end
    view.town_x, view.town_y = 10, 10
    units[8] = {id=8, type=C.settlement, x=12, y=10, garrisoned=0}
    memory.worker_towers = {{x=30,y=10,radius=6,until_ms=80000}}
    local draws = 0
    function ai.random(lo, hi)
        assert(lo == 1 and hi == (held and 1 or 2))
        draws = draws + 1
        return lo
    end
    function ai.garrison(ids, target)
        assert(target == 8 and #ids == 1)
        return "ok", "none", 1
    end
    choose(view, memory)
    assert(draws == 1 and memory.civ.garrison == 8 and units[8].garrisoned == 4)
end
print("Settlement crew, routing, danger, grants and replacement checks passed")
