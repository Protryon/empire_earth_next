-- A military target is a desired mix, not a population deficit.
-- Exercise the real subgroup split and the ordinary payment queue.
package.path = "data/ai/?.lua;" .. package.path
local A = require("classic_lua.army")
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local ERA = require("lib.era")
local function upvalue(f, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end
local create = upvalue(A.attack_player, "create_group")
local types = {
    frigate={domain="sea"}, sub={domain="sea", ai_kind=0x15},
    corvette={domain="space",pop=2}, fighter={domain="space",planet_spaceship=true},
    transport={domain="space",is_transport=true}, infantry={domain="land"},
}
local memory, view, paid, orders, stock, dock, enabled, accepted
ai = {
    time=function() return view.time end,
    me=function() return view.player end,
    unit=function(id)
        assert(id == 17)
        return {id=id,player=1,type="frigate",x=1,y=1,hp=100,attack=10}
    end,
    take=function() end,
    move=function() return "ok" end,
    keys=function(t)
        local out = {}
        for id in pairs(t) do out[#out+1]=id end
        table.sort(out)
        return out
    end,
    stock=function() return stock end,
    get=function() return {} end,
    units=function(q) return q.category == "citizen" and {1,2,3,4} or {} end,
    delete=function() error("fleet demand must never delete a worker") end,
}
function R.class_of(c) return assert(types[c], c) end
function U.workers() return 4 end
function U.count() return 0 end
function U.class_tech() return {epoch=14,producible=enabled} end
local citizen = require("classic_lua.tune").C.citizen
function U.cost(name)
    return name == citizen and {food=50} or {gold=100}
end
function U.production(_, name) return paid[name] or 0 end
function U.producers()
    return dock and {{id=9,queue=0}} or {}
end
function ai.train(id, name, n)
    assert(id == 9 and n == 1)
    if not accepted then return "refused","producer",0 end
    assert(stock.gold >= 100)
    stock.gold = stock.gold - 100
    orders[#orders+1] = name
    paid[name] = (paid[name] or 0) + 1
    return "ok","none",1
end

local function reset(pop)
    orders, paid, dock, enabled, accepted = {}, {}, true, true, true
    stock = {food=1000,wood=500,gold=500,stone=0,iron=500}
    memory = {t={epoch_count=15,island=true,personality={demand_split=true},
        behavior={citizen_percentage_k=450},cheats={}}}
    view = {time=5000,era=ERA.space,epoch=14,player=1,town_x=10,town_y=5,
        stock=stock,population=pop or 10,population_cap=10,receipts={refused=0},deferred={},
        army_count=4,threat_strength=0,needs={fleet={size=7,have=1}}}
    R.begin_step(view)
end
local function subgroup(why, slots, held)
    return create(view,memory,5,1,2,why,1,nil,
        {held=held or {},slots=slots,count=#slots,strength=0,sea_k=1000})
end
local function request(name, n, kind)
    local um = U.state(memory)
    table.insert(um.req[15],{class=name,n=n,purpose=kind or "defense"})
    um.waiting[name] = n
end
local function train()
    assert(view.needs.fleet.size == 7 and view.needs.fleet.have == 1)
    P.population(view,memory,view.needs)
    P.train_units(view,memory)
end

reset()
subgroup("naval",{"sub","sub","infantry"},{ {id=17,type="frigate"} })
local need = view.needs.fleet_slots
assert(need.sub == 2 and not need.frigate and not need.infantry)
request("infantry",8)
request("sub",9)
train()
assert(#orders == 2 and orders[1] == "sub" and orders[2] == "sub")
assert(U.state(memory).waiting.sub == 7 and view.receipts.defense == 2)
train()
assert(#orders == 2, "already paid submarines must count")

reset()
subgroup("space",{"corvette","fighter","transport"})
need = view.needs.fleet_slots
assert(need.corvette == 1 and need.fighter == 1 and not need.transport)
request("corvette",1)
request("fighter",1)
train()
assert(#orders == 1 and orders[1] == "corvette")
assert(U.state(memory).waiting.fighter == 1)

for _, rule in ipairs({
    function() paid.frigate = 1 end,
    function() enabled = false end,
    function() dock = false end,
    function() stock.gold = 0 end,
    function() accepted = false end,
    function() view.receipts.retire = 1 end,
    function() view.population_cap = 0 end,
    function() view.needs.fleet_slots = nil end,
}) do
    reset()
    subgroup("naval",{"frigate"})
    request("frigate",1)
    rule()
    train()
    assert(#orders == 0 and U.state(memory).waiting.frigate == 1)
end

reset()
subgroup("naval",{"infantry"})
subgroup("defend",{"frigate"})
assert(not view.needs.fleet_slots)
request("infantry",2)
train()
assert(#orders == 0)
reset()
subgroup("space",{"corvette"})
request("corvette",1,"raid")
train()
assert(#orders == 0)
reset(9)
subgroup("naval",{"sub","sub"})
request("sub",2)
train()
assert(#orders == 1 and view.receipts.defense == 1, "ordinary payment already queued a ship")
reset()
subgroup("naval",{"sub","sub"})
subgroup("space",{"fighter"})
request("sub",2)
request("fighter",1)
stock.gold = 100
train()
assert(#orders == 1 and orders[1] == "sub" and stock.gold == 0)
assert(U.state(memory).waiting.sub == 1 and U.state(memory).waiting.fighter == 1)
reset(7)
subgroup("space",{"corvette"})
request("corvette",1)
train()
assert(#orders == 1 and view.receipts.defense == 1)

-- Planet fighters appear among soldiers even while parked. Ordinary
-- passengers and already assigned aircraft stay out of the free pool.
local free = upvalue(upvalue(create, "select_units"), "free_pool")
types.fighter.speed, types.infantry.speed, types.corvette.speed = 1, 1, 1
local reports = {
    army_own = {
        {id=1, type="infantry", held="engine", inside=14},
        {id=2, type="fighter", held="engine", inside=17},
        {id=3, type="fighter", held="lua", inside=17},
        {id=4, type="corvette", held="engine", inside=17},
    },
    army_ships = {},
    army_air = {{id=5, type="fighter", held="engine", inside=19}},
}
function R.memo(key) return assert(reports[key],key) end
local pool, ids = free()
assert(#ids == 2 and pool[2] and pool[5], "only parked planes are available")
print("Fleet maintenance and population checks passed")
