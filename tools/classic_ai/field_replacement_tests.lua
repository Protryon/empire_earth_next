-- Run real affordability, queue accounting and command receipts.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")

local function fund(...)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(P.train_units, i)
        assert(key, "fund")
        if key == "fund" then return fn(...) end
    end
end

local view = {time=3000, boats=0, army_count=38, era=ERA.dark, population_cap=250, population=150,
    stock={wood=500, iron=150, food=500, gold=100, stone=0},
    income={food=80, wood=100, iron=100, gold=100}, receipts={refused=0}}
local m = {t={personality={demand_split=true}, cheats={}, epoch_count=15}, spears={}, rs={pending=5}}
local goal = {gold=400, iron=400}
local cost = {food=50, iron=50}
local classes = {foot={category="soldier",domain="land",attack=5},
    civilian={category="citizen",domain="land",attack=0},
    hull={category="ship",domain="sea",attack=5}, plane={category="air",domain="air",attack=5}}
local paid, starts, busy, refuse, workers = {}, 0, false, false, 100
ai = {}
function ai.epoch(n) assert(n==m.rs.pending) return {cost=goal} end
function ai.units(q) assert(q.category=="building" and q.built) return {80} end
function ai.get() return {producing={paid[1]},queued={{paid[2]}}} end
function ai.train(building, name, n)
    assert(building==80 and name=="foot" and n==1)
    if refuse then return "failed","busy",0 end
    starts=starts+1
    paid[#paid+1]=1
    return "ok","none",1
end
function R.class_of(name) return assert(classes[name]) end
function U.class_tech() return {producers={}} end
function U.cost(name) return name=="citizen" and {food=50} or cost end
function U.tree() return {byId={{makes="foot"},{makes="hull"}}} end
function U.retired() return false end
function U.producers() return {{id=80,queue=busy and 1 or 0}} end
function U.workers() return workers end
R.begin_step(view)
local function order(expected, name, room, hiring, gun)
    local n = room or 3
    local q = {class=name or "foot", purpose="line", n=3}
    local before = starts
    local left = fund(view, m, {{order=q, n=q.n}}, n, hiring, gun, "iron")
    assert(starts-before==expected and left==n-expected and q.n==3-expected)
end

-- Gold takes three minutes. Replacing the iron for one soldier fits exactly.
local ok, reason = P.can_afford(view, m, cost, 1, "foot")
assert(not ok and reason=="reserve_iron")
order(1)
assert(view.receipts.line==1)
order(1)
order(0) -- one training and one queued make forty troops
paid={2}
order(1) -- ship construction does not fill a land role
paid={}
view.army_count=40; order(0); view.army_count=38
view.population_cap=152; order(0); view.population_cap=250
view.income.iron=99; order(0); view.income.iron=100
view.stock.gold=101; order(0); view.stock.gold=100
view.stock.food=149; order(0); view.stock.food=500
cost.food=501; order(0); cost.food=50
goal.food=700; view.income.food=82; order(0); goal.food=nil
view.era=ERA.bronze; order(0); view.era=ERA.industrial
view.irrigation_cost={iron=150}; order(0); view.irrigation_cost=nil
order(0,nil,0)
order(0,nil,1,false,"catapult")
workers=65; order(0,nil,1,true); workers=100
order(0,"civilian")
order(0,"hull")
order(0,"plane")
busy=true; order(0); busy=false
refuse=true; order(0); refuse=false
assert(view.receipts.refused==1)
-- When iron is the slower resource, leave it alone and buy the gold unit.
view.stock.iron,view.stock.gold=100,150
cost={gold=50,food=50}
order(1)
cost.iron=1
order(0)
-- Both requests fit on their own. The second sees the balance
-- after paying the first and must leave the bottleneck unchanged.
cost.iron=nil
paid={}
ai.stock=function()
    return {wood=500, iron=100, food=450, gold=100, stone=0}
end
local q, r = {class="foot", n=1}, {class="foot", n=1}
assert(fund(view, m, {{order=q,n=1},{order=r,n=1}}, 2, false)==1)
assert(q.n==0 and r.n==1 and view.stock.gold==100)
print("Land replacement budget checks passed")
