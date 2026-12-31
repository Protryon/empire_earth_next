-- A surplus cutter is still working until another job is accepted.
-- Use the entire assignment pass so a missing job reaches fallback.
package.path = "data/ai/?.lua;" .. package.path
local E = require("classic_lua.econ")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local assign
for i=1,100 do
    local name, f = debug.getupvalue(E.update,i)
    if name=="assign_gatherers" then assign=f; break end
end
assert(assign)
local option, moves
local tree={id=80,kind="wood",x=18,y=18}
local metal={id=81,kind="gold",x=15,y=15}
ai={}
function ai.units(q)
    if q.category=="citizen" then
        if option=="idle" then return {1,2,3,4,5} end
        return {1,2,3,4}
    end
    return {}
end
function ai.get()
    return {id={1,2,3,4,5},action={"gather","gather","gather","gather","idle"},
            target={80,80,80,80},gathers={"wood","wood","wood","wood"},inside={},waiting={},
            x={17,17,17,17,14},y={18,18,18,18,14},
            category={"citizen","citizen","citizen","citizen","citizen"}}
end
function ai.unit(id) if id==80 then return tree elseif id==81 then return metal end end
function ai.gatherers() return {[80]=4},{80,80,80,80} end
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
for _,name in ipairs({"missing","unsafe","refused","open","idle","two","shore"}) do
    option,moves=name,{}
    local memory={spears={},t={behavior={mining_limit=6},personality={demand_split=true,moves_per_cycle=3}}}
    local view={time=5000,era=ERA.bronze,stock={wood=750}}
    R.begin_step(view)
    local rm=R.state(memory)
    rm.lists.wood={1,2,3,4}
    rm.wanted.wood=1
    rm.wanted.gold=name=="two" and 4 or 1
    if name=="idle" then rm.lists.idle={5} end
    if name=="shore" then rm.ashore={[4]=view.time+R.SHORE_REST_MS} end
    assign(view,memory)
    local expected=({open="4",idle="4",two="4,3",shore="3",refused="4"})[name]or""
    assert(table.concat(moves,",")==expected,name)
    local placed=name=="refused" and 0 or #moves
    local left=4-placed
    assert(#rm.lists.wood==left and #rm.lists.gold==placed and #rm.lists.idle==(name=="idle" and 1 or 0),name)
    assert(R.gatherers(80)==left and R.gatherers(81)==placed,name)
end
print("Classic surplus cutter assignment checks passed")
