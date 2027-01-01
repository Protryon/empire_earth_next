-- Strategy owns the ships, the air orders and the bill. Exercise the
-- real transport manifests, group ownership and payment receipts.
package.path = "data/ai/?.lua;" .. package.path
local S = require("classic_lua.strategy")
local A = require("classic_lua.army")
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local G = require("lib.groups")
local N = require("lib.navy")
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local view = {era=ERA.atomic_modern, time=10000, town_x=8, town_y=5, army_count=20,
    stock={food=5000, wood=2100, stone=1000, gold=2200, iron=2200}}
local army, roster, memories, guards, carriers, moves, attacks = {}, {}, {}, {}, {}, {}, {}
local m = {army=army, t={island=true, deathmatch=true}}
local c1, c2 = "s10_cruiser", "s13_sagitarian_cruiser"
local gun = "s12_trident_submarine"
local jet, heli = "a_fighter12_f_15", "a_helicopterxprt12_chinook_transport_12"
local kinds = {
    [jet]={category="air"}, [heli]={transport_domain="air",transport=8},
    [c1]={category="ship"}, [c2]={category="ship"}, [gun]={category="ship"},
    soldier={can_board_sea=true,can_board_air=true,transport_size=1},
    boat={transport_domain="sea",transport=8},
    nautilus={category="ship",range=600,ai_kind=0x15},
    tower={category="building",attack=9,range=400}, aa={category="building",range=600},
}
local function add(id, name, x, y, base)
    roster[id] = {id=id,type=name,player=1,x=x,y=y,hp=100,inside=base,held="engine",cargo=0}
end
ai = {
    keys=function(t)
        local out={}
        for k in pairs(t) do out[#out+1]=k end
        table.sort(out)
        return out
    end,
    me=function() return 1 end,
    time=function() return view.time end,
    class=function(name) return kinds[name] end,
    unit=function(id) return roster[id] end,
    area=function(x) return {id=x<20 and 1 or 2, category=1} end,
    tile=function(x,y)
        if y==4 then return {sea=1,terrain=1} end
        return {visible=true,terrain=2,continent=x<20 and 1 or 2,sea=0}
    end,
    units=function(q)
        if q.armed then return guards end
        if q.category=="transport" then return carriers end
        local ids={}
        for id,u in pairs(roster) do
            if u.type==q.type and (not q.held or u.held==q.held) then ids[#ids+1]=id end
        end
        table.sort(ids)
        return ids
    end,
    memory=function() return memories end,
    seen=function() return {} end,
    route=function() return {} end,
    can_hurt=function(a,b)
        if a=="aa" then return b==heli end
        if a=="nautilus" then return b=="boat" or b==c1 end
        return a==gun and b=="tower" or (a==jet or a==c1 or a==c2) and b==jet
    end,
    take=function(ids) for _,id in ipairs(ids) do roster[id].held="lua" end end,
    release=function(ids) for _,id in ipairs(ids) do roster[id].held="engine" end end,
    stop=function() end,
    move=function(ids,x,y)
        moves[#moves+1]={ids={table.unpack(ids)},x=x,y=y}
        return "ok","none",#ids
    end,
    attack=function(ids,target) attacks[#attacks+1]=target return "ok" end,
}

local function party(first,n)
    local g=G.create(army,{role="army",task="attack",x=60,y=5})
    g.phase, g.state, g.cx, g.cy, g.enemy, g.crossing = "task","attack",8,5,2,{t=view.time}
    for id=first,first+n-1 do
        add(id,"soldier",8,5)
        g.units[#g.units+1]=id
    end
    return g
end
local function time()
    view.time, view.voyage, view.embark = view.time+6100, nil, nil
end
local function decide()
    time()
    S.assemble_crossing(view,m)
    return view.voyage or {}
end
local large, small = party(1,21),party(30,8)
add(80,"boat",8,4)
add(81,heli,8,5)
add(82,jet,49,5)
add(83,jet,49,5)
add(84,jet,10,5,90)
add(85,jet,10,5,90)
carriers, guards = {80,81}, {82,83}
local sweeps = 0
function A.ready_fighters() sweeps=sweeps+1 return {84,85} end
function N.plan(g,foot,ships)
    return {state="board",sea=1,ships={ships[1].id},board_wx=8,board_wy=4,
        water_x=49,water_y=4,site_x=49,site_y=5,tx=g.x,ty=g.y}
end

-- An oversized army cannot block an entire second group. A known
-- anti-air battery rules out flight, but leaves the channel open.
memories={{id=100,x=32,y=5,type="aa"}}
local plan=decide()
assert(view.embark==small.id and plan.sea and #plan.sea.units==8 and not plan.air)
local beach = N.beach
function N.beach(g,_,open)
    assert(not open(49,5))
    if open(51,35) then return 51,35 end
end
local alternate = require("classic_lua.lift").air_beach({x=8,y=5}, small, heli)
assert(alternate.x==51 and alternate.y==35)
N.beach=beach
assert(not decide().air and sweeps==0)
memories={{id=101,x=33,y=4,type="nautilus"}}
plan=decide()
assert(view.embark==small.id and plan.air and not plan.sea)
guards={}
assert(not decide().air and not view.embark and sweeps==1)
assert(G.role(army,"landing_patrol").objective==small.id)
assert(not decide().air and sweeps==1, "do not keep launching the first pair")
guards, memories = {82,83}, {}
for i=38,41 do add(i,"soldier",8,5) small.units[#small.units+1]=i end
plan=decide()
assert(view.embark==small.id and #plan.sea.units==8 and #plan.air.units==4)
m.dispatch={time=view.time,alert=view.time+15000}
assert(not decide().sea and not view.embark and not G.role(army,"landing_patrol"))
m.dispatch=nil
m.t.deathmatch=false
decide()
assert(view.embark==nil, "preserve ordinary ferry service")
m.t.deathmatch=true

-- A smaller group can join another on the same island for the same
-- objective. An unrelated group keeps its orders and people.
G.disband(army,large)
G.disband(army,small)
local first, second, other=party(1,5),party(7,3),party(12,4)
other.x=70
plan=decide()
assert(view.embark==first.id and #plan.sea.units==8 and #second.units==0 and #other.units==4)

-- Reassign ships from the same sea only. Once the Trident's target
-- leaves memory there is no order to attack the old ID.
local L=first.crossing.approach
local tower={id=200,x=61,y=5,type="tower",sea=1}
add(101,gun,47,4)
roster[101].range=2400
add(102,c2,45,4)
add(103,c1,48,4)
add(104,c1,11,5)
local fleet=G.create(army,{role="fleet",task="defend",units={102}})
L.blocker=tower
memories={tower}
time()
local escort=S.landing_cover(view,m,first)
assert(escort and #escort.units==2 and #fleet.units==0 and roster[104].held=="engine")
assert(attacks[1]==tower.id and G.role(army,"landing_guns"))
first.crossing.flight={zone={x=49,y=5}}
memories={{id=1011,x=25,y=4,type="nautilus"}}
time()
assert(not S.landing_cover(view,m,first))
assert(not G.role(army,"landing_guns") and not L.blocker and #attacks==1)
assert(roster[101].held=="engine" and roster[102].held=="engine")
first.crossing.flight=nil

-- A new ship sighting before departure aborts embarkation. Returning
-- ships are ordered to the boarding beach just once.
L.board_x,L.board_y,L.soldiers=8,5,first.units
local c={L=L,ship_type="boat",expedition=true}
local stepped=false
function N.landing_step(state) assert(state.state=="sail") stepped=true end
time()
A.landing_step(view,m,first,c)
assert(c.home and stepped and L.site_x==8 and L.water_x==8)

-- Do not issue the usual inland rally into tower fire.
memories={tower}
local zone={x=50,y=5,dx=1,dy=0,rx=61,ry=5}
A.coast.rally(zone)
assert(zone.rx==51 and zone.ry==5)

-- Pay once for the request, only after acceptance. A blocked
-- port can still launch an operation from the airport.
local money={gold=100,iron=100}
local tech, bill, spent, refused, queue={},nil,0,false,0
local um={req={{}},waiting={}}
local function available(id,name)
    local t={id=id,makes=name,producible=true,epoch=0}
    tech[id],tech[name]=t,t
end
available(12001,jet)
available(12004,heli)
available(91,c1)
available(92,c2)
local function request(name)
    local q={class=name,n=1}
    um.req[1]={q}
    um.waiting[name]=1
    return q
end
function U.state() return um end
function U.tree() return {byId=tech} end
function U.class_tech(_,name) return tech[name] end
function U.producers() return {{id=90,queue=queue}} end
function U.ledger_cost() return money end
function U.cost() return money end
function U.retired() return false end
function U.is_military_class() return true end
function P.can_afford(_,_,cost,n) assert(n==1 and cost==money) return true end
function P.add_costs(_,cost,n) assert(n==1 and cost==money) spent=spent+1 end
function ai.train(id,name,n)
    assert(n==1 and id==90)
    if refused then return "refused","busy",0 end
    bill=name
    return "ok","none",n
end
R.begin_step(view)
for id=80,85 do roster[id]=nil end
add(90,C.airport,8,5)
carriers={}
local req=request(jet)
local function spend(room)
    bill=nil
    local result=P.prepare_landing(view,m,room or 2)
    assert((bill~=nil)==(not not result))
    return bill
end
refused=true
assert(not spend() and req.n==1 and um.waiting[jet]==1 and spent==0)
refused,queue=false,2
assert(not spend() and req.n==1 and spent==0)
queue=1
assert(not spend(1))
m.dispatch={time=0,alert=100}
assert(not spend())
m.dispatch=nil
assert(spend()==jet and req.n==0 and spent==0 and um.waiting[jet]==0)
add(82,jet,9,5,90)
add(83,jet,9,5,90)
assert(spend()==heli and spent==1)
kinds[heli]=nil
assert(not spend())
add(91,C.dock,9,5)
tech[c1].obsolete=true
view.transport_class="boat"
add(80,"boat",7,4)
carriers={80}
roster[102],roster[103],roster[104]=nil,nil,nil
assert(spend()==c2 and spent==2)
m.t.deathmatch=false
assert(not spend())
print("Expedition checks passed")
