-- Exercise the purchasing pass and the existing sea task chooser.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local Army = require("classic_lua.army")
local Sea = require("classic_lua.sea")

local function get(f, name)
    for i=1,math.huge do
        local key, value = debug.getupvalue(f, i)
        assert(key, name)
        if key==name then return value end
    end
end

local fund = get(P.train_units, "fund")
local view = {time=10000, boats=8, army_count=12, era=ERA.bronze,
    stock={wood=500, iron=150, food=500, gold=100, stone=0},
    income={wood=100, iron=100, gold=100}, receipts={refused=0}}
local m = {t={personality={demand_split=true}, epoch_count=15}}
local ship = {domain="sea", category="ship", attack=5}
local classes = {galley=ship, soldier={domain="land", category="soldier", attack=5},
    fishing={domain="sea", category="boat", attack=0},
    transport={domain="sea", category="ship", attack=5, is_transport=true}}
local goal = {gold=400, iron=400}
local price = {wood=100, iron=50}
local live, paid, queue, reason, share = {}, {}, 0, "reserve_iron", 1000
local refused, starts = false, 0
ai = {}
function ai.units(q)
    if q.category=="ship" then assert(q.limit==3) return live end
    assert(q.category=="building" and q.built)
    return {80}
end
function ai.get()
    return {producing={paid[1]}, queued={{paid[2]}}}
end
function ai.train(site, name, n)
    assert(site==80 and name=="galley" and n==1)
    if refused then return "failed","busy",0 end
    starts=starts+1
    paid[#paid+1]=1
    return "ok","none",1
end
function R.class_of(name) return assert(classes[name]) end
function U.class_tech() return {producers={}} end
function U.cost() return price end
function U.tree() return {byId={{makes="galley"},{makes="soldier"},{makes="fishing"}}} end
function U.retired() return false end
function U.producers() return {{id=80,queue=queue}} end
function P.reserve_share() return share,goal end
function P.can_afford() return false,reason end
local function order(n, name)
    local before=starts
    local q={class=name or "galley", n=3, purpose="patrol"}
    local room=fund(view,m,{{order=q,n=3}},6,false)
    assert(starts==before+n and room==6-n and q.n==3-n)
end
R.begin_step(view)
-- Three minutes to gold. The last 50 iron fits exactly.
live={7,8}
order(1)
assert(view.receipts.patrol==1)
order(0) -- paid in this pass
live,paid={7},{1,1}
order(0) -- one at the head and a second queued
paid={2,3}
order(1) -- the soldier and fishing boat do not count
paid={}
queue=1; order(0); queue=0
refused=true; order(0); refused=false
assert(view.receipts.refused==1)
view.income.iron=99; order(0); view.income.iron=100
view.stock.gold=101; order(0); view.stock.gold=100
price.wood=500; goal.wood=400; order(0); price.wood=100; goal.wood=nil
view.army_count=11; order(0); view.army_count=12
view.boats=7; order(0); view.boats=8
view.era=ERA.copper; order(0); view.era=ERA.bronze
m.t.island=true; order(0); m.t.island=false
share=500; order(0); share=1000
order(0,"soldier")
order(0,"fishing")
order(0,"transport")
for _,r in ipairs({"iron","factory","reserve_gold","reserve_food"}) do
    reason=r
    order(0)
end

local task = get(get(Army.update_groups, "assign_task"), "assign_sea_task")
local x, pick, work, target = 99, 500, 0
local boats={2,3,4,5,39,40,41,42}
function ai.time() return view.time end
function ai.random(lo) return lo==0 and pick or lo end
function ai.area(px) return {id=px>80 and 2 or 1,category=2} end
function ai.area_point(body) assert(body==1) return x,2 end
function ai.memory() return {{x=66,y=2}} end
function ai.used() return work,1000 end
function ai.units(q)
    assert(q.category=="boat" and q.limit==24)
    return boats
end
function ai.get(ids)
    assert(ids==boats)
    return {x=boats,y={2,2,2,2,2,2,2,2}}
end
function Sea.fishing_place() return target,2 end
local function patrol(px, kind, extra)
    local g={id=7,units={1,2,3},cx=45,cy=2,mission=1,enemy=2,sea=true}
    for k,v in pairs(extra or {}) do g[k]=v end
    task(view,m,g)
    assert(g.x==px and g.y==2 and g.task==kind, g.x)
    if kind=="defend" then assert(g.radius==12) end
    return g
end
patrol(42,"defend") -- nearest member of the closer of two equal clusters
x=54; patrol(54,"defend"); x=99 -- the chosen point already covers it
patrol(99,"defend",{units={1,2,3,4}})
function ai.unit(id) assert(id==1) return {type="submarine"} end
local memory=ai.memory
local guns={}
function ai.memory(q)
    assert(q.buildings and q.armed and q.enemy)
    return guns
end
function ai.class(t) assert(t=="tower") return {range=800} end
local dangerous=false
function ai.can_hurt(t,u) assert(t=="tower" and u=="submarine") return dangerous end
assert(not patrol(99,"defend",{sub=true}).route)
guns={{id=81,type="tower",x=72,y=4}}
assert(not patrol(99,"defend",{sub=true}).route)
dangerous=true
assert(not patrol(99,"defend",{units={1,2,3,4}}).route)
local sub=patrol(99,"defend",{sub=true})
assert(sub.route and sub.route_avoid==12)
local move=get(get(require("lib.groups").step,"group_step"),"move")
local calls,orders=0,{}
function ai.route(cx,cy,tx,ty,q)
    assert(tx==99 and ty==2)
    calls=calls+1
    if calls==3 then assert(not q.sea and q.avoid==8) return nil end
    assert(q.sea and q.avoid==12)
    if calls==1 then return {{46,2},{72,18},{99,2}} end
end
function ai.move(ids,tx,ty)
    assert(ids[1]==1)
    orders[#orders+1]={tx,ty}
end
move(sub,45,2,99,2,false)
assert(calls==1 and orders[1][1]==72 and orders[1][2]==18)
move(sub,72,18,99,2,false)
assert(calls==1 and orders[2][1]==99)
view.time=view.time+31000
move(sub,72,18,99,2,false)
assert(calls==2 and orders[3][1]==99) -- fallback when no water path was returned
move({units={1},route=true,way_t=0},90,2,99,2,false)
assert(calls==3 and orders[4][1]==99) -- land routes keep their original options
ai.memory=memory
work=851; patrol(99,"defend"); work=0
view.era=ERA.atomic_ww1; patrol(99,"defend"); view.era=ERA.bronze
pick=20; patrol(66,"attack") -- remembered enemy
target=62; patrol(62,"attack"); target=nil; pick=500 -- fishing raid
boats={2,3,4,85,86,87,88,89}
patrol(99,"defend") -- only three on this water
boats[4]=5
patrol(5,"defend")
print("Classic fishery cover and spending checks passed")
