-- A worker still idle in the same pocket on two employment scans.
package.path = "data/ai/?.lua;" .. package.path
local E = require("classic_lua.econ")
local D = require("classic_lua.dispatch")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local assign
for i=1,100 do
    local name, f = debug.getupvalue(E.update, i)
    if name == "assign_gatherers" then assign = f break end
end
assert(assign)

local units = {
    [10]={id=10, kind="wood", x=95, y=58, amount=500},
    [11]={id=11, kind="wood", x=94, y=59, amount=500},
    [12]={id=12, kind="wood", x=96, y=59, amount=500},
    [14]={id=14, kind="food", x=95, y=58, amount=500},
    [30]={id=30, x=94, y=60, type="b_town_center", built=true},
}
local option, orders, worker, rally, ids, crew
local searches = 0
ai = {}
function ai.units(q)
    if q.category == "citizen" then return ids end
    if (q.category == "building" or q.type == units[30].type) and option ~= "gap" then return {30} end
    return {}
end
function ai.unit(id) return units[id] end
function ai.class(name) assert(name == "b_town_center" or name == "b_capitol") return {size=2} end
function ai.resources(q)
    if not q.kind then searches = searches + 1 end
    local nearby = ({coast={11}, passage={12,11,13}, open={12,11,14}})[option] or {10,12,11}
    local match = {}
    for _, id in ipairs(nearby) do
        if not q.kind or units[id].kind == q.kind then match[#match+1] = id end
    end
    return match
end
function ai.get()
    local cols = {id=ids, inside={}, waiting={}, gathers={}, category={}, target={}, action={}, x={}, y={}}
    for k, id in ipairs(ids) do
        cols.x[k],cols.y[k] = worker.x,worker.y
        cols.action[k],cols.target[k] = worker.action,worker.target
        cols.category[k] = "citizen"
        if worker.target then cols.gathers[k] = "wood" end
    end
    return cols
end
function ai.tile(x,y)
    if option=="coast" and (x==96 or y==58) then return {continent=1,sea=1} end
    if option=="passage" and y==58 and x~=95 then return {continent=0} end
    if option=="open" then return {continent=1} end
    if y==57 and option=="passage" then return {continent=1} end
    if (x == 93 or y == 57) or (option=="water" and y == 63) then return {continent=0} end
    return {continent=1}
end
function ai.reach() return true end
function ai.rally(who, x, y)
    assert(#who==1 and who[1]==30 and x==95 and y==62)
    rally = rally + 1
    if option=="no_rally" then return "failed","blocked",0 end
    return "ok","none",1
end
function ai.gatherers() return {[option=="coast" and 11 or 12]=crew},{} end
function ai.gather(who, tree)
    assert(#who==1 and not orders[who[1]])
    orders[who[1]] = tree
    if option=="refused" then return "failed","blocked",0 end
    return "ok","none",1
end
function ai.stop() error("interrupted an exit cutter") end
function R.travel_clear() return option ~= "danger" end
function R.find_resource_target() end
local forest = R.find_forest_target
function R.find_forest_target() return nil,true end
function D.explore_idle() end
local function setup(setting)
    option,orders,rally,ids,crew = setting,{},0,{1},0
    units[11].kind = option == "coast" and "iron" or "wood"
    worker = {id=1, action="idle", category="citizen", x=95, y=59}
    local view = {time=10000, era=ERA.copper, stock={wood=750}}
    local memory = {spears={}, t={behavior={mining_limit=6},
        personality={demand_split=true, moves_per_cycle=3}}}
    R.begin_step(view)
    return view, memory, R.state(memory)
end
local function scan(view, memory)
    view.time = view.time + 10000
    R.begin_step(view)
    assign(view, memory)
end

local v, m, rm = setup()
ids={1,2,3,4}
scan(v,m)
assert(rally == 0 and not next(orders))
scan(v,m)
assert(rally == 1 and #rm.lists.wood == 4 and #rm.lists.idle == 0)
assert(orders[4]==12 and orders[3]==12 and orders[2]==12 and orders[1]==10)
assert(searches == 1, "workers on one tile share a single resource query")
for x=1,89 do
    R.clear_exit(m, {id=100+x, x=x, y=60, category="citizen", action="idle"})
end
assert(searches == 1, "a distant idle crew cannot be at a town exit")
assert(not D.can_join(1, "garrison", 33))
worker.action,worker.target = "gather",12
worker.id = 2
assert(R.builder_busy(m,worker))
rm.wanted.gold = 2
-- One of these workers is cutting a second tree. Leave that
-- worker out of the next scan to check the three at the exit.
ids={2,3,4}
scan(v,m)
assert(#rm.lists.wood==3)
R.crew_assigned(m,{2},true)
assert(not R.builder_busy(m,worker))

v, m, rm = setup()
scan(v,m)
worker.x=96
scan(v,m)
assert(rally == 0 and not next(orders))
v, m, rm = setup("gap")
assert(not R.clear_exit(m,worker) and not next(orders))
v, m, rm = setup("open")
assert(not R.clear_exit(m,worker) and rally == 0, "a food patch must not close the passage")
v, m, rm = setup()
units[30].type = "b_capitol"
assert(R.clear_exit(m,worker) == 12 and rally == 1)
units[30].type = "b_town_center"
v, m, rm = setup("water")
assert(R.clear_exit(m,worker)==12 and rally==0)
v, m, rm = setup("refused")
assert(not R.clear_exit(m,worker) and #rm.lists.wood==0 and not rm.cutting)
v, m, rm = setup("danger")
m.dispatch = {}
units[1] = worker
assert(not R.clear_exit(m,worker) and not next(orders) and rally==0)
v, m, rm = setup("no_rally")
assert(R.clear_exit(m,worker)==12 and not rm.exits)
option, orders = nil,{}
assert(R.clear_exit(m,worker)==12 and rally==2 and rm.exits[30])
-- Ordinary open land with a nearby town needs no intervention.
v,m,rm=setup("open")
assert(not R.clear_exit(m,worker) and rally==0 and not next(orders))
-- A coastal mine borders the pocket. Redirect hires even with a
-- full mine, but never send a seventh worker to it.
v,m,rm=setup("coast")
crew=6
assert(not R.clear_exit(m,worker) and rally==1 and not next(orders))
v,m,rm=setup("coast")
crew=5
assert(R.clear_exit(m,worker)==11 and #rm.lists.iron==1)
worker.id=2
assert(not R.clear_exit(m,worker) and not orders[2] and rally==1)
-- A short passage has an open side beyond its far tree.
v,m,rm=setup("passage")
units[13]={id=13,kind="wood",x=95,y=57,amount=500}
crew=3
assert(R.clear_exit(m,worker)==13 and rally==1)
print("Blocked hire, rally point, cutting crew and dispatch checks passed")

-- On 59308 the economy kept sending its crew to a tree with
-- unchanged wood. A worker returned idle on the adjoining tile.
R.find_forest_target = forest
v,m,rm = setup("open")
v.town_x,v.town_y = 94,60
units[1] = worker
scan(v,m)
assert(orders[1] == 12 and not rm.stalled_trees)
orders = {}
scan(v,m)
assert(orders[1] == 11 and rm.stalled_trees[12] == 500)
assert(forest(v,m,1,worker,true).id == 12, "inspecting jobs must leave the evidence intact")
assert(forest(v,m,1,worker).id == 11)
ai.reach = function(_,_,x) return x == 96 end
assert(forest(v,m,1,worker).id == 12, "retry if the alternative is unreachable")
ai.reach = function() return true end
units[12].amount = 485
assert(forest(v,m,1,worker).id == 12 and not rm.stalled_trees[12])
units[12].amount = 500

-- Receipts from older saves have neither the time of the idle
-- scan nor the amount of wood when the order was accepted.
for _, change in ipairs({
    function() rm.idle_tiles[1].time = nil end,
    function() rm.cutting[1].amount = nil end,
    function() rm.cutting[1].reassigned = true end,
    function() rm.cutting[1].exit = true end,
    function() rm.cutting[1].hit = v.time end,
    function() units[12].amount = 470 end,
    function() worker.y = 58 end,
    function() crew = 1 end,
}) do
    v,m,rm = setup("open")
    v.town_x,v.town_y = 94,60
    units[1],units[12].amount = worker,500
    scan(v,m)
    assert(orders[1] == 12)
    change()
    orders = {}
    scan(v,m)
    assert(not rm.stalled_trees and orders[1] == 12)
end
print("Idle cutter reassignment checks passed")
