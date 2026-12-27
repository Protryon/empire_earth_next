-- Use caplocal, "crew" for capready, "direct" for capdirect or "direct trip" for crewtrip.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local civ = dofile(assert(arg[1]))
local update = civ.upkeep or civ.update or require("classic_lua.purchasing").upkeep
local fill
for i = 1, math.huge do
    local name, fn = debug.getupvalue(update, i)
    assert(name, "missing garrison routing")
    if name == "fill_garrison" then fill = fn; break end
end

local view, memory, cache, units, available, grants, removed, orders, result, limit
local function begin(count)
    view = {time=1000, era=ERA.bronze}
    memory = {t={personality={demand_split=true}, fills_garrison=true}}
    units = {
        [1]={type=C.town_center, x=30, y=10, garrisoned=count},
        [2]={type=C.settlement, x=53, y=10, garrisoned=0},
        [3]={type=C.town_center, x=20, y=10, garrisoned=count},
    }
    cache, grants, orders, removed, available = {}, {}, {}, {}, {}
    result, limit = "ok", 12
    for i = 11, 23 do
        units[i] = {id=i, type=C.citizen, x=31, y=11, action="idle"}
        available[#available+1] = i
    end
end
local function advance(ms) cache, view.time = {}, view.time + ms end
R.unit = function(id) return units[id] end
R.class_of = function(k) return {garrison=k == C.town_center and 15 or 5} end
R.memo = function(k, make)
    cache[k] = cache[k] or make()
    return cache[k]
end
R.state = function() return {} end
R.remove_gatherer = function(_, id) removed[#removed+1] = id end
ai = {
    memory = function() return {} end,
    reach = function() return true end,
    units = function(q)
        assert(q.category == "citizen")
        assert(q.near[3] == limit, "unexpected call radius")
        return available
    end,
    garrison = function(ids, target)
        orders[#orders+1] = {id=target, n=#ids}
        return result, "none", result == "ok" and #ids or 0
    end,
    garrison_fill = function(id, n)
        grants[#grants+1] = {id=id, n=n}
        return true
    end,
}

if arg[2] == "direct" then
    -- Preserve the first destination, even with a partial overlap.
    -- A crew still idle at the next check can retry the same building.
    begin(5)
    limit, available = 60, {11,12,13,14,15}
    fill(view, memory, 2)
    advance(2000)
    fill(view, memory, 2)
    assert(#orders == 2 and orders[2].id == 2)
    available = {11,16}
    fill(view, memory, 1)
    if require("classic_lua.dispatch").can_join then
        -- Choose only the worker still free, even if a previous
        -- command was accepted after the worker list was assembled.
        assert(#orders == 3 and orders[3].n == 1 and removed[#removed] == 16)
    else
        assert(#orders == 2)
        available = {16}
        fill(view, memory, 1)
    end
    assert(#orders == 3 and orders[3].id == 1 and #grants == 0)
    advance(2000)
    available = {11}
    fill(view, memory, 1)
    assert(#orders == 4 and orders[4].id == 1)
elseif arg[2] == "crew" then
    -- An accepted batch belongs to one destination for one step.
    begin(5)
    limit, available = 60, {11,12,13,14,15}
    fill(view, memory, 2)
    fill(view, memory, 2)
    fill(view, memory, 1)
    assert(#orders == 1 and orders[1].id == 2 and #removed == 5 and #grants == 0)
    available = {12,16}
    fill(view, memory, 1)
    assert(#orders == 1)
    available = {16,17}
    fill(view, memory, 1)
    assert(#orders == 2 and #removed == 7 and #grants == 0)
    advance(2000)
    available = {11,12,13,14,15}
    fill(view, memory, 1)
    assert(#orders == 3 and orders[3].n == 5 and #grants == 0)
end

if arg[2] == "crew" or arg[2] == "direct" then
    -- A failed selection does not get a grant or take workers away
    -- from gathering. An empty center may still use its normal grant.
    begin(0)
    limit, available, result = 60, {11}, "refused"
    units[11].action = "gather"
    fill(view, memory, 1)
    assert(#grants == 0 and #removed == 0)
    result = "ok"
    fill(view, memory, 1)
    assert(#orders == 2 and #grants == 1 and grants[1].n == 14 and #removed == 1)
    advance(2000)
    memory.t.fills_garrison = false
    units[11].action = "idle"
    fill(view, memory, 3)
    assert(#orders == 3 and #grants == 1 and #removed == 2)
else
    assert(arg[2] == nil)
    -- Four on the road leave six spaces. Count them once even after
    -- two have arrived. Try again after 18 seconds if travel failed.
    begin(5)
    available = {11,12,13,14}
    fill(view, memory, 1)
    assert(#orders == 1 and orders[1].n == 4 and #grants == 0)
    fill(view, memory, 2)
    assert(#orders == 1 and #removed == 4)
    advance(2000)
    units[1].garrisoned = 7
    available = {15,16,17,18,19,20,21}
    fill(view, memory, 1)
    assert(#orders == 2 and orders[2].n == 6 and #removed == 10)
    advance(15999)
    fill(view, memory, 1)
    assert(#orders == 2)
    advance(1)
    fill(view, memory, 1)
    assert(#orders == 3 and orders[3].n == 7 and #grants == 0)

    -- Rejected orders reserve no places or workers. A new centre has
    -- its own capacity even when the previous batch is outstanding.
    begin(5)
    result = "refused"
    fill(view, memory, 1)
    assert(#removed == 0 and #grants == 0 and not memory.civ.capitol_batch)
    result = "ok"
    fill(view, memory, 1)
    assert(#orders == 2 and orders[2].n == 10)
    advance(2000)
    fill(view, memory, 3)
    assert(#orders == 3 and orders[3].n == 10)

    -- Allow the existing manifest grant for a genuinely empty centre.
    begin(0)
    available = {11}
    units[11].action = "gather"
    fill(view, memory, 1)
    assert(#grants == 1 and grants[1].n == 14 and #removed == 1)
    advance(2000)
    units[1].garrisoned = 14
    fill(view, memory, 1)
    assert(#orders == 1)
    begin(5)
    available = {}
    fill(view, memory, 1)
    assert(#orders == 0 and #grants == 0)

    -- Keep the ordinary Settlement rule and guard against a second
    -- destination assigned to the same crew in this step.
    begin(5)
    limit, available = 60, {11,12}
    fill(view, memory, 2)
    assert(#grants == 1 and grants[1].n == 3)
    fill(view, memory, 1)
    assert(#orders == 1 and orders[1].id == 2)
end
for _, mode in ipairs({"deathmatch", "early", "other"}) do
    begin(5)
    limit, available = 60, {11,12,13,14,15}
    if mode == "deathmatch" then memory.t.deathmatch = true
    elseif mode == "early" then view.era = ERA.copper
    else memory.t.personality.demand_split = false end
    fill(view, memory, 1)
    assert(#orders == 1 and #grants == 1 and grants[1].n == 5)
end
if arg[3] == "trip" then
    R.state = function(m) return m.rm end
    begin(5)
    limit, available = 60, {11,12}
    local trips = {[11]={tree=43}, [12]={tree=43}, [13]={tree=44}}
    memory.rm = {cutting=trips}
    result = "refused"
    fill(view, memory, 1)
    assert(trips[11] and trips[12] and trips[13])
    local garrison = ai.garrison
    ai.garrison = function() return "ok", "none", 1 end
    fill(view, memory, 1)
    assert(trips[11] and trips[12] and trips[13], "a partial receipt cannot identify both workers")
    if require("classic_lua.dispatch").can_join then
        assert(#removed == 0 and #grants == 0, "do not release or replace unidentified workers")
    end
    ai.garrison, result = garrison, "ok"
    advance(2000)
    fill(view, memory, 1)
    assert(not trips[11] and not trips[12] and trips[13], "clear only the reassigned woodcutters")
    advance(2000)
    memory.rm.cutting = nil
    fill(view, memory, 1)
    assert(memory.rm.cutting == nil)
end
print("Checked Capitol dispatch, capacity, travel, refusal, grants and scope")
