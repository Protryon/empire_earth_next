-- A surplus cutter is still working until another job is accepted.
-- Use the entire assignment pass so a missing job reaches fallback.
package.path = "data/ai/?.lua;" .. package.path
local E = require("classic_lua.econ")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local F = require("classic_lua.ferry")
local ERA = require("lib.era")
local assign
for i=1,100 do
    local name, f = debug.getupvalue(E.update,i)
    if name=="assign_gatherers" then assign=f; break end
end
assert(assign)
local option, moves, walking, active, reads
local tree={id=80,kind="wood",x=18,y=18}
local metal={id=81,kind="gold",x=15,y=15}
ai={}
function ai.units(q)
    if q.category=="citizen" then
        if option=="idle" or option=="builder" or option=="ferry" then return {1,2,3,4,5} end
        return {1,2,3,4}
    end
    return {}
end
function ai.get()
    local snapshot = {id={1,2,3,4,5},action={"gather","gather","gather","gather","idle"},
            target={80,80,80,80},gathers={"wood","wood","wood","wood"},inside={},waiting={},
            x={17,17,17,17,14},y={18,18,18,18,14},
            category={"citizen","citizen","citizen","citizen","citizen"}}
    if walking then
        -- A temporary move hides the gather target. Cargo may be stale.
        snapshot.action[4], snapshot.target[4], snapshot.gathers[4] = "move", nil, "food"
    end
    return snapshot
end
function ai.unit(id) if id==80 then return tree elseif id==81 then return metal end end
function ai.gatherers(with_jobs)
    assert(with_jobs)
    reads = reads + 1
    local counts = {[80]=3}
    if active then counts[active]=(counts[active] or 0)+1 end
    return counts, {80,80,80,active}
end
function ai.stop() error("a cutter should keep working") end
function ai.gather(ids,id)
    assert(id==81 and #ids==1)
    moves[#moves+1]=ids[1]
    if option=="refused" then return "failed","invalid_target",0 end
    return "ok","none",1
end
function R.find_resource_target(_,_,r)
    if option=="idle" and #moves>0 then return end
    if option~="missing" and r=="gold" then return metal end
end
function R.find_forest_target() return nil,true end
function R.travel_clear() return option~="unsafe" end
local function town(name)
    option,moves=name,{}
    walking,active,reads=false,80,0
    local memory={spears={},t={behavior={mining_limit=6},personality={demand_split=true,moves_per_cycle=3}}}
    local view={time=5000,era=ERA.copper,stock={wood=750}}
    R.begin_step(view)
    local rm=R.state(memory)
    rm.lists.wood={1,2,3,4}
    rm.wanted.wood=1
    if name=="idle" or name=="builder" or name=="ferry" then rm.lists.idle={5} end
    return view, memory, rm
end
for _,name in ipairs({"missing","unsafe","refused","open","idle","two","shore"}) do
    local view,memory,rm=town(name)
    rm.wanted.gold=name=="two" and 4 or 1
    if name=="shore" then rm.ashore={[4]=view.time+R.SHORE_REST_MS} end
    assign(view,memory)
    local expected=({open="4",idle="4",two="4,3",shore="3",refused="4"})[name]or""
    assert(table.concat(moves,",")==expected,name)
    local placed=name=="refused" and 0 or #moves
    local left=4-placed
    assert(#rm.lists.wood==left and #rm.lists.gold==placed and #rm.lists.idle==(name=="idle" and 1 or 0),name)
    assert(R.gatherers(80)==left and R.gatherers(81)==placed,name)
end
-- Keep walking to the tree on a missing, unsafe or refused vacancy.
-- A real transfer must release the tree and claim the mine exactly once.
for _,name in ipairs({"missing","unsafe","refused","open","shore"}) do
    local view,memory,rm=town(name)
    view.era,walking,rm.wanted.gold=ERA.bronze,true,1
    if name=="shore" then rm.ashore={[4]=view.time+R.SHORE_REST_MS} end
    assign(view,memory)
    local expected=({open="4",shore="3",refused="4"})[name] or ""
    assert(table.concat(moves,",")==expected,name)
    local placed=name=="refused" and 0 or #moves
    assert(#rm.lists.wood==4-placed and #rm.lists.gold==placed and #rm.lists.idle==0)
    assert(R.gatherers(80)==4-placed and R.gatherers(81)==placed and reads==1)
end

-- A move to another resource or a stale wood entry cannot claim a tree.
for _,site in ipairs({false,81,99}) do
    town("missing")
    active=site
    assert(not R.walking_to_wood(4))
end

-- A field can be finished and unstaffed, or still need a builder.
-- Only the first is a direct transfer out of the tree crew.
function E.coast_boats_wanted() return 0 end
function R.find_farm() end
function R.find_mines() return {} end
function R.farms(_, built)
    if built == (option=="plot") then return {{id=82,x=18,y=17}} end
    return {}
end
function B.builder_clear(_, worker, field)
    assert(worker.id==5 and field.id==82)
    return true
end
function ai.gather(ids, id)
    assert(option=="plot" and #ids==1 and ids[1]==4 and id==82)
    moves[#moves+1]=ids[1]
    return "ok","none",1
end
for _,name in ipairs({"plot","unfinished","builder"}) do
    local view,memory,rm=town(name)
    rm.wanted.food=1
    assign(view,memory)
    local fields=view.needs and view.needs.fields or {}
    if name=="builder" then
        assert(#fields==1 and fields[1].worker==5 and fields[1].field==82)
    else
        assert(#fields==0)
    end
    assert(#moves==(name=="plot" and 1 or 0))
    assert(R.gatherers(80)==4-#moves and R.gatherers(82)==#moves)
    assert(#rm.lists.food==#moves and #rm.lists.wood==4-#moves)
end

-- A remote job can still take an idle citizen on the ferry.
function R.find_resource_target(_,_,kind,u)
    if not u and kind=="gold" then return metal end
end
function R.town() return 1,1 end
function F.water_map() return true end
function ai.reach(x) return x==1 end
local trips=0
function F.request(_,_,people,to)
    trips=trips+1
    assert(#people==1 and people[1].id==5 and to==metal)
    return false
end
local view,memory,rm=town("ferry")
memory.ferry={next_island=view.time+60000}
rm.wanted.gold=1
assign(view,memory)
assert(trips==1 and #rm.lists.wood==4 and R.gatherers(80)==4)
print("Classic surplus cutter assignment checks passed")
