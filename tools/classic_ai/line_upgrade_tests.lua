-- Conversion orders spend at a live producer. Exercise the real budget and receipt paths.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local RS = require("classic_lua.research")
local ERA = require("lib.era")
local V = require("lib.view")
local tower, boat, pike, frigate, spear = 4061, 4009, 6082, 4084, 4082
local tree, view, memory, rs, paid, own, denied, refused
local function add(id, epoch, from, to, cost)
    local t = {id=id, epoch=epoch, kind=7, conversions={{from=from,to=to}}, name=to.."_upgrade",
               cost=cost, producers={"producer"}, plain_producer=true, producible=true, available=true}
    tree.byId[id] = t
    table.insert(tree.lines, 1, t)
    return t
end
local function reset()
    tree = {lines={}, byClass={}, byId={}}
    paid, denied, refused = {}, {}, false
    own = {producer={18}, wall={1,2}, old_boat={3,4,5,6}, spearman={7,8,9,10,11}}
    memory = {cp={}, t={epoch_count=15, cheats={}, personality={}, behavior={}}}
    view = {time=10000, epoch=3, era=ERA.bronze, boats=4, army_count=20,
            stock={food=500,wood=600,stone=100,gold=150,iron=200},
            income={food=400,wood=200,stone=40,gold=120,iron=100}}
    rs = RS.state(memory)
    add(boat, 3, "old_boat", T.fishing_boat_class(3), {wood=100, iron=50})
    local guard = add(tower, 3, "wall", "new_wall", {stone=100})
    guard.conversions[2] = {from=T.tower_class(2), to=T.tower_class(3)}
    add(spear, 3, "spearman", "inf04_phalanx", {iron=55, gold=55})
    add(frigate, 3, "raft", "frigate", {wood=25})
    add(pike, 5, "inf04_phalanx", "inf06_pikeman", {gold=80, iron=80})
end
function U.tree() return tree end
function U.workers() return 40 end
function P.reserve_share() return 0, nil end
function R.of_type(class) return own[class] or {} end
function R.unit(id) return {id=id, built=true, action="idle"} end
ai = {
    units=function(query) return R.of_type(query.type) end,
    tech_allowed=function(id) return not denied[id] end,
    research=function(uid,id)
        assert(uid == 18 and not denied[id])
        if refused then return "failed", "busy", 0 end
        paid[#paid+1] = id
        denied[id] = true
        return "ok", "none", 1
    end
}
local function run(after)
    view.time = view.time + (after or 0)
    view.line_cost = nil
    R.begin_step(view)
    P.upgrade_lines(view, memory)
end

-- A combined tower and wall order goes first. An idle fleet line doesn't crowd out active troops.
reset()
run()
assert(paid[1] == tower and R.state(memory).needs.stone == 100)
run(4999)
assert(#paid == 1)
run(1)
run(5000)
run(5000)
assert(#paid == 3 and paid[2] == spear and paid[3] == boat)
U.state(memory).req[4] = {{class="frigate", n=1}}
run(5000)
assert(paid[4] == frigate)

-- Follow a standing order through an earlier age's prerequisite.
reset()
own.spearman, own.old_boat, denied[tower] = nil, nil, true
view.epoch, view.era, tree.byId[pike].available = 5, ERA.middle, false
run()
assert(#paid == 1 and paid[1] == spear)
tree.byId[pike].available = true
run(5000)
assert(paid[2] == pike)

-- Keep earlier prerequisites of a longer requested chain.
reset()
view.epoch, view.era = 7, ERA.imperial
own.spearman, own.old_boat, denied[tower] = nil, nil, true
tree.byId[pike].available = false
local halberd = add(8080, 7, "inf06_pikeman", "halberd", {gold=105, iron=105})
halberd.available = false
U.state(memory).req[8] = {{class="halberd", n=1}}
run()
assert(#paid == 1 and paid[1] == spear)

-- No money, queue, or receipt gets recorded for a missing or refusing producer.
reset()
own.producer = nil
run()
assert(not view.line_cost and #paid == 0)
own.producer, refused = {18}, true
run(5000)
assert(#paid == 0 and R.state(memory).needs.stone == 0)
refused = false
run(5000)
assert(#paid == 1 and paid[1] == tower)

-- Protect standing defenses during an alert. Release even this hold after eight minutes.
reset()
view.stock.stone, view.income.stone = 5, 15
memory.dispatch = {time=view.time, alert=view.time+600000}
run()
assert(view.line_cost.stone == 100 and paid[1] == spear)
run(1000)
assert(view.line_cost.stone == 100)
view.income.stone = 0
run(45000)
assert(view.line_cost.stone == 100)
run(434000)
assert(not view.line_cost)

-- A bounded hold is per resource. It can coexist with a noncompeting purchase.
reset()
own.wall = nil
view.stock.stone = 50
run()
assert(paid[1] == spear and view.line_cost.stone == 100)
assert(not P.can_afford(view, memory, {stone=5}, 1))
assert(P.can_afford(view, memory, {food=20}, 1))
run(89999)
assert(view.line_cost)
run(1)
assert(not view.line_cost and P.can_afford(view, memory, {stone=5}, 1))
view.stock.stone = 100
run(5000)
assert(paid[#paid] == tower)
for _, why in ipairs({"alert","income","distant","queued","unavailable","researched","obsolete","disabled"}) do
    reset()
    own.wall, view.stock.stone = nil, 50
    if why == "alert" then memory.dispatch = {time=view.time, alert=view.time+1}
    elseif why == "income" then view.income.stone = 0
    elseif why == "distant" then view.income.stone = 32
    elseif why == "queued" then rs.ids[4] = {tower}
    elseif why == "unavailable" then tree.byId[tower].available = false
    elseif why == "researched" then tree.byId[tower].researched = true
    elseif why == "obsolete" then tree.byId[tower].obsolete = true
    else denied[tower] = true end
    run()
    assert(not view.line_cost and paid[1] == spear, why)
end
-- The old class remains usable until completion. Favor the newest live class even when ages share it.
reset()
local classes = tree.byClass
for _, at in ipairs({T.tower_class, T.fishing_boat_class}) do
    classes[at(2)], classes[at(3)] = {available=true}, {available=false}
end
U.active_lines(view, memory.cp)
assert(T.guard(view) == T.tower_class(2) and memory.cp.guard_class == T.guard(view))
assert(T.boat(view) == T.fishing_boat_class(2))
classes[T.tower_class(3)].available, classes[T.fishing_boat_class(3)].available = true, true
view.era = ERA.dark
U.active_lines(view, memory.cp)
assert(T.guard(view) == T.tower_class(3) and T.boat(view) == T.fishing_boat_class(3))

-- Boom and Age of AI have a separate tower buyer. Only count units a live conversion affects.
assert(V.upgrade_count(tree.byId[tower]) == 0)
assert(V.upgrade_count(tree.byId[boat]) == 4)
assert(V.upgrade_count(tree.byId[frigate]) == 0)
denied[boat] = true
assert(V.upgrade_count(tree.byId[boat]) == 0)
-- Reproduce an Imperial town that is holding all its iron for
-- Industrial while training and losing more Arquebusiers.
local reserve
function P.reserve_share() return 1000, reserve end
local function guns(age, from, to, id, price)
    reset()
    memory.t.personality.demand_split = true
    view.epoch, view.era = age, age
    reserve = {iron=3000}
    own = {producer={18}, [from]={101,102,103}}
    tree.lines, tree.byId = {}, {}
    add(id, age, from, to, {food=price,iron=price})
end
local function imperial()
    guns(ERA.imperial, "inf07_arquebus", "inf08_musketeer", 8082, 70)
end
imperial()
memory.dispatch = {time=view.time, alert=view.time+60000}
view.stock.iron = 69
run()
assert(#paid==0, "the upgrade still needs all its iron")
view.stock.iron = 70
refused = true
run(5000)
assert(#paid==0 and R.state(memory).needs.iron==0, "a refusal spends nothing")
refused = false
run(5000)
run(5000)
assert(#paid==1 and paid[1]==8082 and R.state(memory).needs.iron==70)
guns(ERA.industrial, "inf08_musketeer", "inf09_grenadier", 9080, 80)
reserve={food=3000}
run()
assert(#paid==1 and paid[1]==9080)
-- A small trickle of iron can pay for one soldier at a time and
-- never reach the price of converting the line during a long siege.
imperial()
memory.dispatch = {time=view.time, alert=view.time+120000}
view.stock.iron, view.income.iron = 10, 40
run()
assert(view.line_cost and view.line_cost.iron==70 and #paid==0)
local _, blocked = P.can_afford(view, memory, {iron=5}, 1)
assert(blocked=="line", "keep the next delivery for the fielded line")
view.income.iron=0
run(89999)
assert(view.line_cost and view.line_cost.iron==70)
run(1)
assert(not view.line_cost and #paid==0, "the same order cannot keep renewing its wait")
run(5000)
assert(not view.line_cost)
imperial()
memory.dispatch = {time=view.time, alert=view.time+120000}
view.stock.iron, view.income.iron = 10, 0
run()
assert(not view.line_cost, "do not wait for missing income during an attack")
view.income.iron=80
run(5000)
assert(view.line_cost and #paid==0)
view.stock.iron=70
run(5000)
assert(not view.line_cost and paid[1]==8082, "use the delivery at the next review")
for _, reason in ipairs({"empty","disabled","queued","missing","other","mode","farm"}) do
    imperial()
    if reason=="empty" then own.inf07_arquebus=nil
    elseif reason=="disabled" then denied[8082]=true
    elseif reason=="queued" then rs.ids[ERA.imperial+1]={8082}
    elseif reason=="missing" then own.producer=nil
    elseif reason=="other" then tree.byId[8082].conversions[1].to="ship"
    elseif reason=="mode" then memory.t.deathmatch=true
    else view.irrigation_cost={food=500} end
    run()
    assert(#paid==0, reason)
end
local function battery()
    guns(ERA.middle, "gun_siege04_catapult", "gun_siege06_trebuchet", 6090, 70)
    own.gun_siege04_catapult = {101,102}
    tree.byId[6090].cost = {wood=70, gold=70}
    reserve = {gold=3000}
    view.income.gold, view.stock.gold, view.stock.wood = 70, 70, 70
end
battery()
refused = true
run()
assert(#paid == 0 and R.state(memory).needs.gold == 0)
refused = false
run(5000)
run(5000)
assert(#paid == 1 and paid[1] == 6090)
assert(R.state(memory).needs.gold == 70 and R.state(memory).needs.wood == 70)
for _, reason in ipairs({"one","income","rate","gold","wood","other","earlier","later",
        "mode","island","planets","normal","disabled","farm","queued","producer"}) do
    battery()
    if reason=="one" then own.gun_siege04_catapult[2] = nil
    elseif reason=="income" then view.income.gold = nil
    elseif reason=="rate" then view.income.gold = 69
    elseif reason=="gold" then view.stock.gold = 69
    elseif reason=="wood" then view.stock.wood = 69
    elseif reason=="other" then tree.byId[6090].conversions[1].to = "ship"
    elseif reason=="earlier" then view.era = ERA.dark
    elseif reason=="later" then view.era = ERA.renaissance
    elseif reason=="mode" then memory.t.deathmatch = true
    elseif reason=="island" then memory.t.island = true
    elseif reason=="planets" then memory.t.planets = true
    elseif reason=="normal" then memory.t.personality.demand_split = false
    elseif reason=="disabled" then denied[6090] = true
    elseif reason=="farm" then view.irrigation_cost = {wood=70}
    elseif reason=="queued" then rs.ids[ERA.middle+1] = {6090}
    else own.producer = nil end
    run()
    assert(#paid == 0 and R.state(memory).needs.gold == 0, reason)
end
-- Cover both costs at the edge of a minute's income. The discount
-- from having a large escort is per unit and never changes the bill.
local function escort()
    guns(ERA.middle, "inf04_phalanx", "inf06_pikeman", pike, 80)
    own.inf04_phalanx = {101,102,103,104,105,106,107,108}
    view.stock.iron, view.income.iron = 80, 80
    view.stock.food, view.income.food = 80, 80
end
for _, resource in ipairs({"iron", "food"}) do
    escort()
    reserve = {[resource]=3000}
    refused = true
    run()
    assert(#paid == 0 and R.state(memory).needs.iron == 0)
    refused = false
    run(5000)
    run(5000)
    assert(#paid == 1 and paid[1] == pike)
    assert(R.state(memory).needs.food == 80 and R.state(memory).needs.iron == 80)
end
for _, reason in ipairs({"small","food","iron","stock","late","early","other","mode",
        "no_rate","queued","disabled","irrigation","pending","island"}) do
    escort()
    if reason=="small" then own.inf04_phalanx[8] = nil
    elseif reason=="food" then view.income.food = 79
    elseif reason=="iron" then view.income.iron = 79
    elseif reason=="stock" then view.stock.iron = 79
    elseif reason=="late" then view.era, view.epoch = ERA.renaissance, ERA.renaissance
    elseif reason=="early" then view.era = ERA.dark
    elseif reason=="other" then tree.byId[pike].conversions[1].to = "ship"
    elseif reason=="mode" then memory.t.deathmatch = true
    elseif reason=="no_rate" then view.income.food = nil
    elseif reason=="queued" then rs.ids[ERA.middle+1] = {pike}
    elseif reason=="disabled" then denied[pike] = true
    elseif reason=="irrigation" then view.irrigation_cost = {food=80}
    elseif reason=="pending" then own.producer = nil
    else memory.t.island = true end
    run()
    assert(#paid == 0 and R.state(memory).needs.food == 0, reason)
end

-- A paid conversion upgrades the whole line on the field. Test the
-- gold hold separately from actual stock, farm reserves and admission.
local function archers(age, flaming)
    local dark = age == ERA.dark
    local from = dark and "arch03_simple_bowman" or "arch05_composite_bow"
    local to = dark and "arch05_composite_bow" or "arch06_long_bow"
    local id = dark and 5080 or 6080
    if flaming then
        id = dark and 5081 or 6078
        from, to = from.."_flaming", to.."_flaming"
    end
    local cost = dark and 65 or 55
    guns(age, from, to, id, cost)
    own[from][4] = 104
    tree.byId[id].cost = {wood=cost, gold=cost}
    view.stock.wood, view.stock.gold = cost, cost
    memory.dispatch = {time=view.time, alert=view.time+60000}
    reserve = {gold=3000}
    return from, id, cost
end
for _, age in ipairs({ERA.dark, ERA.middle}) do
    local _, id, cost = archers(age)
    refused = true
    run()
    assert(#paid==0 and R.state(memory).needs.gold==0)
    refused = false
    run(5000)
    run(5000)
    assert(#paid==1 and paid[1]==id)
    assert(R.state(memory).needs.gold==cost and R.state(memory).needs.wood==cost)
end
for _, age in ipairs({ERA.dark, ERA.middle}) do
    local _, id, cost = archers(age, true)
    run()
    assert(#paid==1 and paid[1]==id)
    assert(R.state(memory).needs.gold==cost and R.state(memory).needs.wood==cost)
end
for _, reason in ipairs({"three","quiet","expired","gold","wood","producer","queued","farm",
        "disabled","island","deathmatch","planets","normal","other","earlier","later"}) do
    local from, id = archers(ERA.dark)
    if reason=="three" then own[from][4]=nil
    elseif reason=="quiet" then memory.dispatch=nil
    elseif reason=="expired" then memory.dispatch.alert=memory.dispatch.time
    elseif reason=="gold" then view.stock.gold=64
    elseif reason=="wood" then view.stock.wood=64
    elseif reason=="producer" then own.producer=nil
    elseif reason=="queued" then rs.ids[ERA.dark+1]={id}
    elseif reason=="farm" then view.irrigation_cost={wood=65}
    elseif reason=="disabled" then denied[id]=true
    elseif reason=="normal" then memory.t.personality.demand_split=false
    elseif reason=="other" then tree.byId[id].conversions[1].to="ship"
    elseif reason=="earlier" then view.era=ERA.bronze
    elseif reason=="later" then view.era=ERA.renaissance
    else memory.t[reason]=true end
    run()
    assert(#paid==0 and R.state(memory).needs.gold==0, reason)
end
-- The producer exposes only the waiting list in queued. The active
-- unit has paid for progress already and cannot be cancelled.
local function requeue(reason)
    reset()
    function P.reserve_share() return 0, nil end
    memory.t.personality.demand_split = true
    denied[boat], denied[tower], denied[frigate] = true,true,true
    local waiting = {17,17,17,17,17,17,17}
    local attempted, restored, receipts = 0,0,0
    if reason=="mixed" then waiting[4]=29 end
    if reason=="active" then waiting={} end
    if reason=="island" then memory.t.island=true end
    if reason=="poor" then view.stock.iron=0 end
    function R.unit(id)
        return {id=id, built=true, action="production", producing=17, queue=1+#waiting,
            queued={table.unpack(waiting)}}
    end
    function U.class_tech(_,name)
        assert(name=="spearman")
        return {id=17,producible=reason~="retired"}
    end
    function ai.cancel(id,tech)
        assert(id==18 and tech==17 and receipts==0 and #waiting>0)
        attempted=attempted+1
        if reason~="partial" or attempted<=2 then table.remove(waiting,1) end
        return "ok","none",1
    end
    function ai.research(id,tech)
        assert(id==18 and tech==spear and receipts==0)
        receipts=receipts+1
        if reason=="refused" then return "refused","busy",0 end
        waiting[#waiting+1]=tech
        return "ok","none",1
    end
    function ai.train(id,name,n)
        assert(id==18 and name=="spearman" and receipts==1 and n>0 and n<=5)
        n=math.min(n,3)
        restored=restored+n
        for _=1,n do waiting[#waiting+1]=17 end
        return "ok","none",n
    end
    run()
    if reason=="poor" then
        assert(attempted==0 and receipts==0 and restored==0)
    elseif reason=="refused" then
        assert(restored==7 and #waiting==7 and R.state(memory).needs.iron==0)
    elseif reason=="full" then
        assert(restored==7 and #waiting==8 and waiting[1]==spear and waiting[8]==17)
        assert(R.state(memory).needs.iron==55)
    elseif reason=="partial" then
        assert(attempted==7 and restored==2 and #waiting==8 and waiting[6]==spear)
    else
        assert(attempted==0 and restored==0 and waiting[#waiting]==spear)
    end
end
for _,reason in ipairs({"full","mixed","poor","retired","island","active","refused","partial"}) do
    requeue(reason)
end
-- A larger town can have no idle barracks for the whole battle.
-- Prefer an idle producer, then the shortest working queue. Leave
-- mixed lines intact and wait if the ordinary budget still refuses.
local function barracks(reason)
    escort()
    own.producer = {17,18,19}
    local first, moved, booked = nil,0,0
    local queue = {4102,4102}
    if reason=="mixed" then queue[1]=4292 end
    if reason=="poor" then view.stock.food=79 end
    if reason=="small" then own.inf04_phalanx={101,102,103} end
    if reason=="island" then memory.t.island=true end
    if reason=="disabled" then denied[pike]=true end
    if reason=="refused" then refused=true end
    function R.unit(id)
        local idle = id==19 and reason=="idle"
        return {id=id, built=id~=19 or idle, action=idle and "idle" or "production",
            queue=id==17 and 6 or id==18 and 1+#queue or 1, queued={table.unpack(queue)}}
    end
    function U.class_tech(_,name)
        assert(name=="inf04_phalanx")
        return {id=4102,producible=true}
    end
    function ai.cancel(id,tech)
        assert(id==18 and tech==4102 and not first)
        moved=moved+1
        table.remove(queue,1)
        return "ok","none",1
    end
    function ai.research(id,tech)
        assert(tech==pike and not first)
        first=id
        if refused then return "failed","busy",0 end
        queue[#queue+1]=tech
        return "ok","none",1
    end
    function ai.train(id,name,n)
        assert(id==18 and first==18 and name=="inf04_phalanx")
        booked=booked+n
        for _=1,n do queue[#queue+1]=4102 end
        return "ok","none",n
    end
    run()
    if reason=="short" then
        assert(first==18 and queue[1]==pike and moved==2 and booked==2 and #queue==3)
    elseif reason=="refused" then
        assert(first==18 and moved==2 and booked==2 and #queue==2 and R.state(memory).needs.iron==0)
    elseif reason=="idle" then
        assert(first==19 and moved==0)
    elseif reason=="mixed" then
        assert(first==18 and moved==0 and queue[3]==pike)
    else
        assert(not first and moved==0,reason)
    end
end
for _,reason in ipairs({"short","refused","idle","mixed","poor","small","disabled","island"}) do
    barracks(reason)
end
print("Paid line upgrade tests passed")
