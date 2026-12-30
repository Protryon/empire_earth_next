-- Check the ten-second assignment pass with three cutters and a mining vacancy.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local E = require("classic_lua.econ")
local R = require("classic_lua.resource")
local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local assign = helper(E.update, "assign_gatherers")
local view, memory, rm, units, ids, orders, stop, available, safe, accept
ai = {get = dofile("tools/classic_ai/unit_columns.lua")}
function ai.unit(id) return units[id] end
function ai.units(filter)
    if filter.category ~= "citizen" then return {} end
    return {table.unpack(ids)}
end
function ai.gatherers() return {[81]=3}, {[1]=81,[2]=81,[3]=81} end
function ai.gather(group, target)
    assert(#group==1 and target==82)
    orders[#orders+1] = group[1]
    if not accept then return "refused", "busy", 0 end
    return "ok", "none", 1
end
function ai.stop(group)
    stop[#stop+1] = group[1]
    return "ok", "none", #group
end
function ai.explore() error("a busy cutter became a scout") end
function R.find_resource_target(_, _, kind)
    if available and kind=="iron" then return units[82] end
end
function R.find_forest_target() error("an available cutter was told to restart a tree") end
function R.travel_clear() return safe end
local function start()
    view = {time=50000, epoch=2, era=ERA.copper}
    R.begin_step(view)
    memory = {spears={}, t={personality={moves_per_cycle=3,demand_split=true},behavior={mining_limit=6}}}
    memory.ferry = {next_island=600000}
    rm = R.state(memory)
    rm.lists.wood, rm.wanted.wood, rm.wanted.iron = {1,2,3}, 1, 1
    rm.cutting = {[3]={tree=81, time=3000}}
    ids, orders, stop = {1,2,3}, {}, {}
    units = {[81]={id=81,kind="wood"}, [82]={id=82,kind="iron"}}
    for _, id in ipairs(ids) do
        units[id]={id=id,category="citizen",x=1,y=2,action="gather",target=81,gathers="wood"}
    end
    available, safe, accept = true, true, true
end
for _, failure in ipairs({"missing","unsafe","refused"}) do
    start()
    available, safe, accept = failure~="missing", failure~="unsafe", failure~="refused"
    assign(view, memory)
    assert(#stop==0 and #orders==(failure=="refused" and 1 or 0))
    assert(R.gatherers(81)==3 and R.gatherers(82)==0)
    assert(#rm.lists.idle==0 and table.concat(rm.lists.wood,",")=="1,2,3")
    assert(rm.cutting[3].time==3000)
end
start()
rm.wanted.iron = 4
assign(view, memory)
assert(#stop==0 and #orders==1 and orders[1]==3)
assert(#rm.lists.wood==2 and rm.lists.iron[1]==3)
assert(R.gatherers(81)==2 and R.gatherers(82)==1 and not rm.cutting[3])
assert(rm.mine_orders[3]==82)
start()
ids[4] = 4
units[4] = {id=4,category="citizen",action="idle",x=1,y=2}
assign(view, memory)
assert(#orders==1 and orders[1]==4 and #stop==0)
assert(R.gatherers(81)==3 and R.gatherers(82)==1)
start()
rm.ashore = {[3]=view.time+R.SHORE_REST_MS}
assign(view, memory)
assert(#orders==1 and orders[1]==2 and #stop==0)
start()
rm.wanted.iron, rm.wanted.wood = 3, 0
memory.t.personality.moves_per_cycle = 1
assign(view, memory)
assert(#orders==1 and orders[1]==3 and #stop==0)
for _, mode in ipairs({"stone","island","planets","deathmatch","waiting"}) do
    start()
    if mode=="stone" then view.era = ERA.stone
    elseif mode=="waiting" then units[3].waiting=true
    else memory.t[mode]=true end
    assign(view, memory)
    assert(#stop==1 and stop[1]==3 and orders[1]==3)
end
print("Classic cutter transfer checks passed")
