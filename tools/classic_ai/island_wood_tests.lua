-- A lumber shortage at the capital can employ idle workers on a
-- different island. Do not cross water, interrupt another task or
-- count an unbuilt settlement as a place to deliver logs.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local E = require("classic_lua.econ")
local D = require("classic_lua.dispatch")
local ERA = require("lib.era")

local function helper(parent, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return value end
    end
end
local assign = helper(E.update, "assign_gatherers")
local staff = helper(assign, "staff_outposts")
local view, memory, idle, trees, drops, counts, danger, orders, clear, refuse, load
local function reset(n)
    view = {time=600000, era=ERA.copper, income={wood=150}, stock={wood=5000}, town_x=10,town_y=20}
    memory = {spears={},t={island=true,personality={moves_per_cycle=3,demand_split=true}}}
    R.begin_step(view)
    local rm = R.state(memory)
    orders, idle, counts, danger, clear, refuse, load = {}, {}, {}, {}, true, false, 0
    for i=1,n or 1 do
        idle[i]={id=i, x=54, y=20, action="idle", category="citizen"}
        rm.lists.idle[i]=i
    end
    trees = {[91]={id=91,kind="wood",amount=100,x=55,y=19}}
    drops = {{x=51, y=20, built=true, size=3}}
    ai = {
        used=function() return load, 1000 end,
        unit=function(id) return trees[id] or idle[id] end,
        gatherers=function() return counts, {} end,
        reach=function(x, _, u) return (x>=50)==(u>=50) end,
        resources=function(q)
            assert(q.kind=="wood" and q.limit<=16 and q.near[3]<=16)
            return {91,92}
        end,
        gather=function(ids,id)
            assert(#ids==1 and not orders[ids[1]])
            orders[ids[1]]=id
            return refuse and "refused" or "ok"
        end
    }
    R.drops=function(food) assert(not food) return drops end
    R.danger_at=function(_,x,y) return danger[x..","..y] end
    R.travel_clear=function(_,u,tree,kind,inspect)
        assert(u.id and tree.kind=="wood" and kind=="gather" and inspect)
        return clear
    end
    return rm
end
local function run() staff(view,memory,idle) end
local function skip()
    run()
    assert(not next(orders) and #idle==1)
end

local rm=reset()
run()
assert(orders[1]==91 and #idle==0 and #rm.lists.idle==0)
assert(#rm.lists.wood==1 and rm.lists.wood[1]==1 and R.gatherers(91)==1)
assert(not D.can_join(1,"repair",100))

reset() memory.t.island=false skip()
reset() memory.t.deathmatch=true skip()
reset() memory.t.planets=true skip()
reset() view.era=ERA.stone skip()
reset() view.stock.wood=5001 skip()
reset() view.income.wood=151 skip()
reset() view.town_x=-1 skip()
reset() load=560 skip()
reset() idle[1].x=47 skip()
reset() idle[1].action="move" skip()
reset() D.claim_crew({1},"ferry",55) skip()
reset() drops[1].x=49 skip()
reset() drops[1].built=false skip()
reset() drops[1].x=72 skip()
reset() trees[91].x=49 skip()
reset() trees[91].amount=0 skip()
reset() danger["51,20"]=true skip()
reset() danger["54,20"]=true skip()
reset() danger["55,19"]=true skip()
reset() clear=false skip()
reset() counts[91]=3 skip()

rm=reset()
refuse=true
run()
assert(orders[1]==91 and #idle==1 and #rm.lists.wood==0 and R.gatherers(91)==0)
assert(D.can_join(1,"ferry"))

rm=reset(9)
trees[92]={id=92,kind="wood",amount=80,x=56,y=20}
run()
assert(R.gatherers(91)==3 and R.gatherers(92)==3 and #idle==3)
assert(#rm.lists.wood==6 and #rm.lists.idle==3)
print("Classic island wood assignments passed")
