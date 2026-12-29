-- Exercise the actual research manager with a low gold balance and a hard epoch reserve.
package.path = "data/ai/?.lua;" .. package.path
local paid, allowed, data = {}, true, {}
local queued = arg[2] == "queued"
local named = arg[2] == "named" or queued
local jobs = true
local names = {[4091]="metal_working_tech", [4092]="hardened_chisel_tech",
               [6050]="amalgamation_tech", [6093]="shaft_mining_tech"}
local function tech(id, age)
    data[id] = {id=id, name=names[id], kind=0, epoch=age, producers={"town"}, plain_producer=true,
                available=true, producible=true, cost={food=150, wood=100}}
end
tech(4091,3)
tech(4092,3)
tech(6050,5)
tech(6093,5)
package.loaded["classic_lua.units"] = {
    hire_for_jobs=function() return jobs end,
    tree=function() return {byId=data} end,
    count=function() return 1 end,
    can_afford=function() return allowed end
}
package.loaded["classic_lua.tune"] = {C={town_center="town"}}
package.loaded["classic_lua.resource"] = {
    state=function(m) return m.rm end, add_costs=function() end, touch=function() end,
    of_type=function() return {11} end,
    unit=function(id) return {id=id,built=true,action="idle"} end
}
ai = {
    tech_allowed=function(id) return data[id] ~= nil end,
    research=function(uid, id)
        assert(uid == 11)
        paid[#paid+1] = id
        return "ok"
    end,
    random=function() error("unexpected random choice") end
}
if arg[1]:match("purchasing.lua$") then
    for _, module in ipairs({"build", "econ", "walls", "civ", "dispatch"}) do
        package.loaded["classic_lua." .. module] = {}
    end
end
local M = dofile(assert(arg[1]))
if M.request_research then
    local P = M
    P.can_afford = function() return allowed end
    P.add_costs = function(...) return package.loaded["classic_lua.resource"].add_costs(...) end
    M = {state=require("classic_lua.research").state, update=P.research, research=P.request_research}
end
local function fixture(gold, iron, age)
    local list = {gold={}, iron={}, wood={}}
    for i=1,gold do list.gold[i]=i end
    for i=1,iron do list.iron[i]=gold+i end
    local m = {rm={lists=list}, t={epoch_count=15}}
    local rs = M.state(m)
    rs.enabled,rs.started,rs.epoch,rs.next_time=false,true,age,9000000
    rs.candidates = age == 5 and {6050,6093} or {4091,4092}
    local stock = {gold=0,iron=0,stone=0,food=300,wood=200}
    if queued then ai.stock = function() return stock end end
    return {time=100000,epoch=age,era=age,stock=stock},m,rs
end

if arg[2] == "payment" or arg[2] == "joint-payment" then
    local axe = arg[2] == "joint-payment"
    local id, age = axe and 3061 or 4091, axe and 2 or 3
    local view, m, rs = fixture(8,0,age)
    if axe then
        names[id] = "hand_axe_tech_from_town_center"
        tech(id,age)
        data[id].cost.food = 100
        for i=1,16 do m.rm.lists.wood[i]=i end
        rs.candidates = {id}
    end
    local current, calls = nil, 0
    ai.stock = function()
        calls = calls + 1
        return current
    end
    M.update(view,m)
    assert(calls == 0 and rs.ids[age+1][1] == id)
    local needed = data[id].cost.food + 150
    for i=1,4 do
        if i == 2 then current = {wood=199,food=needed} end
        if i == 3 then current = {wood=200,food=needed-1} end
        if i == 4 then current = {wood=200,food=needed} end
        view.time = view.time + 1000
        M.update(view,m)
        assert(calls == i and view.stock.wood == 200 and view.stock.food == 300)
        if i < 4 then
            assert(#paid == 0 and rs.ids[age+1][1] == id)
        else
            assert(#paid == 1 and paid[1] == id and not rs.axe_request)
            assert(not rs.mining_request or not rs.mining_request[id])
        end
    end
    print("Live payment check passed", id)
    return
end

if arg[2] == "combined" then
    names[3061] = "hand_axe_tech_from_town_center"
    tech(3061,2)
    data[3061].cost.food = 100
    local v,m,q = fixture(8,12,2)
    for i=1,16 do m.rm.lists.wood[i]=i end
    q.candidates = {3061}
    M.update(v,m)
    assert(q.axe_request == 3061 and not q.mining_request)
    -- The older job can be unpaid at the change of age.
    v.time, v.epoch, v.era, q.epoch = 101000, 3, 3, 3
    q.candidates, v.stock.wood = {4091,4092}, 199
    M.update(v,m)
    assert(#paid == 0 and not q.mining_request and q.axe_request == 3061)
    v.stock.wood, v.time = 200, 131000
    M.update(v,m)
    assert(#paid == 1 and paid[1] == 3061 and not q.axe_request and q.mining_request[4092])
    v.stock.food, v.time = 299, 132000
    M.update(v,m)
    assert(#paid == 1 and q.mining_request[4092])
    v.stock.food, v.time = 300, 133000
    M.update(v,m)
    assert(#paid == 2 and paid[2] == 4092 and not q.mining_request[4092])
    print("Hand Axe and mining queue checks passed")
    return
end

if arg[2] == "axe" then
    names[3061] = "hand_axe_tech_from_town_center"
    tech(3061,2)
    data[3061].cost.food = 100
    for _, args in ipairs({{15,2,250,true}, {16,3,250,true}, {16,2,249,true}, {16,2,250,false}, {16,2,250,true}}) do
        local cutters, age, food, regular = table.unpack(args)
        local view, m, rs = fixture(0,0,age)
        jobs = regular
        m.rm.lists.wood = {}
        for i=1,cutters do m.rm.lists.wood[i]=i end
        view.stock.food, rs.candidates = food, {3061}
        M.update(view,m)
        if cutters == 16 and age == 2 and food == 250 and regular then
            assert(rs.ids[3][1] == 3061 and rs.axe_request == 3061 and #paid == 0)
            view.time, view.stock.wood = 101000,199
            M.update(view,m)
            assert(#paid == 0 and rs.axe_request == 3061)
            view.time, view.stock.wood = 102000,200
            M.update(view,m)
            assert(#paid == 1 and paid[1] == 3061 and not rs.axe_request)
        else
            assert(not rs.axe_request and #paid == 0)
        end
    end
    print("Hand Axe checks passed")
    return
end

-- Nothing before Bronze, without eight miners or against the budget.
for _, args in ipairs({{8,8,2}, {7,7,3}, {10,10,3}}) do
    local view,m,rs=fixture(table.unpack(args))
    allowed=args[1]~=10
    M.update(view,m)
    assert(#paid==0 and #rs.ids[4]==0)
end
allowed=true
local view,m,rs=fixture(8,11,3)
view.stock.wood=199
M.update(view,m)
assert(#rs.ids[4]==0 and rs.next_mining==130000)
view.time, view.stock.wood=130000,200
M.update(view,m)
assert(rs.ids[4][1]==4092 and rs.mining_request[4092] and rs.next_mining==430000)
assert(rs.next_time==9000000)
-- If a previous order spent the surplus, defer the upgrade alone.
view.time,view.stock.food=131000,299
rs.ids[4][2]=4091
M.update(view,m)
assert(#paid==1 and paid[1]==4091 and rs.ids[4][1]==4092)
view.time,view.stock.food=132000,300
M.update(view,m)
assert(#paid==2 and paid[2]==4092 and not rs.mining_request[4092])
local later,state,queue=fixture(8,7,5)
M.update(later,state)
assert(queue.ids[6][1]==6050)
if named then
    -- Other modes and custom techs reusing one of the original IDs keep ordinary research.
    local a,b,c=fixture(12,0,3)
    jobs=false
    M.update(a,b)
    assert(#c.ids[4]==0)
    jobs=true
    a,b,c=fixture(12,0,3)
    data[4091].name="alternative_gold"
    M.update(a,b)
    assert(#c.ids[4]==0)
    -- An added epoch has shifted the numeric IDs and the Bronze transition.
    a,b,c=fixture(12,0,4)
    a.era=2
    tech(5091,4)
    data[5091].name="metal_working_tech"
    c.candidates={5091}
    M.update(a,b)
    assert(#c.ids[5]==0)
    a.era=3
    M.update(a,b)
    assert(c.ids[5][1]==5091)
end
if queued then
    -- Keep the ordinary shuffle intact on a new epoch. The pending request
    -- must neither double the queued cost nor lose its live payment guard.
    data[4091].name = "metal_working_tech"
    ai.techs = function() return {data[4091],data[4092]} end
    local charges = 0
    package.loaded["classic_lua.resource"].add_costs = function() charges = charges + 1 end
    local v, m, state = fixture(8,0,3)
    local live = {food=299,wood=200}
    ai.stock = function() return live end
    M.update(v,m)
    assert(charges == 1 and state.mining_request[4091])
    v.time, v.epoch, v.era = 402000, 4, 4
    M.update(v,m)
    assert(#state.candidates == 2 and state.candidates[1] == 4091 and state.candidates[2] == 4092)
    assert(#state.ids[4] == 1 and state.ids[4][1] == 4091 and charges == 1)
    M.research(v,m,4091)
    assert(#state.ids[4] == 1 and charges == 1)
    live.food = 300
    ai.research = function() return "denied" end
    v.time = 403000
    M.update(v,m)
    assert(state.mining_request[4091] and #state.ids[4] == 1)
    ai.research = function(uid,id) assert(uid == 11 and id == 4091) return "ok" end
    v.time = 404000
    M.update(v,m)
    assert(not state.mining_request[4091] and #state.ids[4] == 0 and charges == 1)

    -- Queue an ordinary order first. A failed dispatch must not convert
    -- it to a special request or prevent the other eligible upgrade.
    v,m,state = fixture(12,8,3)
    M.research(v,m,4091)
    ai.research = function() return "denied" end
    M.update(v,m)
    assert(not state.mining_request[4091] and state.mining_request[4092])
    assert(#state.ids[4] == 2 and state.ids[4][1] == 4091 and state.ids[4][2] == 4092)
    assert(charges == 3)

    local upgrades = {
        gold={"metal_working_tech","amalgamation_tech","steam_engine_tech",
              "hydraulic_mining_tech","atom_manipulation_tech"},
        iron={"hardened_chisel_tech","shaft_mining_tech","mining_explosives_tech",
              "oxygen_furnace_tech","core_mining_tech"}
    }
    local id = 12000
    for _,resource in ipairs({"gold","iron"}) do
        for _,name in ipairs(upgrades[resource]) do
            id = id + 1
            tech(id,5)
            data[id].name = name
            for _,metal in ipairs({"gold","iron"}) do
                v,m,state = fixture(metal=="gold" and 8 or 7,metal=="iron" and 8 or 7,5)
                state.candidates = {id}
                M.update(v,m)
                if metal == resource then
                    assert(#state.ids[6] == 1 and state.ids[6][1] == id, name)
                else
                    assert(#state.ids[6] == 0, name)
                end
            end
        end
    end
end
print("Mining selection and payment checks passed")
