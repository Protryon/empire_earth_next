package.path = "data/ai/?.lua;" .. package.path
local T = require("classic_lua.tune")
local C = T.C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")

local function find(fn, name, stub)
    for i = 1, math.huge do
        local key, f = debug.getupvalue(fn, i)
        assert(key, name)
        if name == key then
            if stub then debug.setupvalue(fn, i, stub) end
            return f
        end
    end
end

local start = find(P.construct, "start_building")
local site = B.field_tower_site
local view = {era=ERA.bronze}
local tower = T.tower_class(view.era)
local memory = {t={behavior={tower_spacing_k=1000}}}
local objects = {[1] = {id=1, x=20, y=20, built=true}}
local plots, busy = {}, {}
for dx=-2,2,2 do
    for dy=-2,2,2 do
        if dx~=0 or dy~=0 then
            local id = #plots+2
            plots[#plots+1] = id
            objects[id] = {id=id,x=20+dx,y=20+dy,built=true}
        end
    end
end
ai = {
    class=function() return {size=2, base_range=4*100, range=5*100} end,
    units=function(d) assert(d.type==C.farm);return plots end,
    reach=function() return true end,
    find_site=function(_,x,y,o) assert(o.max==0 and not o.margin);return x,y end,
}
R.town = function() return 10,20 end
R.of_type = function(t) assert(t==C.granary);return {1} end
R.unit = function(id) return objects[id] end
R.gatherers = function(id) return busy[id] or 0 end
R.class_of = function(t) return {size=2,base_range=600,range=800} end
R.in_claim = function() return true end
R.danger_at = function() return false end
R.enemy_near = function() return false end
B.stalled_site = function() return false end
B.tower_near = function() return false end
local function locate() return site(view,memory,tower) end
assert(not locate())
for id=2,4 do busy[id]=1 end
assert(not locate())
busy[5]=1
assert(not locate())
local army = require("classic_lua.army")
memory.me = 2
memory.allies = {[3]=true}
local victim = {category="citizen", x=32, y=20}
local source = {player=1}
ai.unit = function(id)
    if id==51 then return victim end
    if id==52 then return source end
end
ai.keys = function(t)
    local result = {}
    for id in pairs(t) do result[#result+1] = id end
    return result
end
local function damage(player, amount)
    source.player = player
    army.on_events(view, memory, {{kind="attacked", unit=51, attacker=52, damage=amount}})
end
view.time = 1000
-- The battle harness needs incoming damage even without an economy.
local battle = {me=2}
army.on_events(view, battle, {{kind="attacked", unit=51, attacker=52, damage=17}})
assert(battle.army.damage[1]==17 and not battle.army.field_alarm)
damage(0,1)
damage(1,0)
damage(2,1)
damage(3,1)
assert(not locate())
victim.x = 33
damage(1,10)
victim.x = 32
objects[1].built = false
damage(1,10)
objects[1].built = true
view.era = ERA.stone
damage(1,10)
view.era = ERA.bronze
assert(not locate())
damage(1,10)
view.time = 900999
assert(locate())
view.time = 901000
assert(not locate())
damage(1,1)
assert(locate())
view.time = 1860000
army.on_events(view, memory, {})
assert(not memory.army.field_alarm[1] and not locate())
damage(1,1)
local x,y=locate()
assert(x and (x-20)^2+(y-20)^2 <= 16)
assert(not site(view,memory,C.barracks))
for _, k in ipairs({"deathmatch","island","planets"}) do
    memory.t[k] = true
    assert(not locate())
    memory.t[k] = false
end
view.era = ERA.stone
assert(not site(view,memory,T.tower_class(view.era)))
view.era = ERA.bronze
objects[5].built = false
assert(not locate())
objects[5].built = true
objects[5].y = 23
assert(not locate())
objects[5].y = 18
objects[1].built=false
assert(not locate())
objects[1].built=true
B.tower_near = function() return true end
assert(not locate())
B.tower_near = function() return false end
R.danger_at = function() return true end
assert(not locate())
R.danger_at = function() return false end
ai.reach=function() return false end
assert(not locate())
ai.reach=function() return true end
ai.find_site=function() return nil end
assert(not locate())
ai.find_site = function(_,x,y) return x,y end
R.in_claim = function() return false end
assert(not locate())
R.in_claim = function() return true end
R.enemy_near = function(x,y) return x ~= 20 or y ~= 20 end
assert(not locate())
R.enemy_near = function() return false end
B.stalled_site = function() return true end
assert(not locate())
B.stalled_site = function() return false end
for id=2,9 do busy[id] = 1 end
-- Upgraded reach can protect more plots. Leave tower spacing at
-- its base radius so earlier upgrades don't thin the defensive line.
local spacing, reach
B.tower_near = function(_,x,y,r2)
    if x==20 and y==20 then reach = r2 else spacing = r2 end
    return false
end
assert(locate())
assert(spacing==16 and reach==25)
memory.civ = {farm_type=C.robotic_farm}
ai.units = function(d) assert(d.type==C.robotic_farm);return plots end
assert(locate())
memory.civ = nil
ai.units = function() return plots end

-- Cover farms only after a booked tower fails to find a site.
memory.bm = {}
memory.t.personality = {}
ai.keys = function() return {} end
local crew, gate, routine, placed
function B.crew_tower_site() if crew then return 6,8 end end
function B.exposed_gate() if gate then return 9,10 end end
B.available_citizens = function() return {{id=21, x=21, y=21}} end
B.find_builder = function() return {id=21} end
B.find_site = function() if routine then return 7,9 end end
ai.build = function(ids,class,bx,by)
    assert(ids[1]==21 and class==tower)
    placed={bx,by}
    return "ok", "none", #ids, 31
end
local function order(guard,x,y)
    R.begin_step(view)
    placed=nil
    assert(start(view,memory,{class=tower, x=x or 0, y=y or 0, guard=guard},1))
    return placed[1],placed[2]
end
local function check(expected_x,expected_y,...)
    local bx,by=order(...)
    assert(bx==expected_x and by==expected_y)
end
crew,gate,routine=true,true,true
check(4,7,nil,4,7)
check(6,8,17)
crew=false
check(9,10)
check(7,9,17)
gate=false
check(7,9)
routine=false
assert(not start(view,memory,{class=tower, x=0, y=0, guard=17},1))
local fx,fy=locate()
check(fx,fy)
local help = B.help_tower
objects[50]={id=50,type=C.farm}
objects[51]={id=51,type=C.iron}
B.available_citizens=function()
    return {{id=21,x=20,y=20, action="idle"},{id=22,x=19,y=20, action="gather",target=50},
       {id=23,x=20,y=20, action="gather",target=51},{id=24,x=26,y=20, action="idle"},
       {id=25,x=27,y=20, action="idle"},{id=26,x=22,y=20, action="gather",target=50}}
end
assert(table.concat(help(view,memory,20,20,21,2),",") == "21,24,22")
assert(table.concat(help(view,memory,20,20,21,1),",") == "21,24")

-- The same request must not charge the town for a second tower or
-- leave its builders available for another job on this update.
local candidates = B.available_citizens()
R.begin_step(view)
B.available_citizens = function() return candidates end
local orders = 0
ai.build = function(ids, class, bx, by)
    orders = orders + 1
    assert(class == tower and bx == fx and by == fy)
    assert(table.concat(ids, ",") == "21,22,26")
    return "ok", "none", #ids, 32
end
assert(start(view, memory, {class=tower, x=0, y=0}, 1))
assert(orders == 1 and #candidates == 3)
assert(candidates[1].id == 23 and candidates[2].id == 24 and candidates[3].id == 25)
-- Outposts use the actual tower range and the live crew. An occupied
-- mine and nearby storage can lie outside the town's initial claim.
do
    local target = {id=71, kind="gold", amount=4000, x=36, y=20}
    local second = {id=72, kind="iron", amount=3000, x=10, y=53}
    objects[71], objects[72] = target, second
    objects[73] = {id=73, x=29, y=19, range=500}
    R.state(memory).centres = {{active=true, u={72,71}}}
    R.of_type = function(c) assert(c==tower); return {73} end
    R.gatherers = function(id) return id == 71 and 6 or 2 end
    R.drop_near = function() return true end
    R.enemy_near, R.danger_at = function() return false end, function() return false end
    R.in_claim = function() return false end
    B.tower_near = function() return false end
    ai.find_site = function(_,x,y,o) assert(o.max==0 and o.margin); return x,y end
    view.enemies={{town_x=92,town_y=20}}
    local function choose() return B.outpost_site(view,memory,tower) end
    do
        assert(not B.claim_site(view,memory,tower,target), "crew already working")
        local prev=R.gatherers
        R.gatherers=function()return 0 end
        assert(B.claim_site(view,memory,tower,target))
        B.tower_near=function()return true end
        assert(not B.claim_site(view,memory,tower,target), "avoid a second foundation")
        B.tower_near=function()return false end
        R.gatherers=prev
    end
    local x, y, id = choose()
    assert(id==71 and x==38 and y==19, "cover the nearest front from the enemy side")
    do
        local find, class=ai.find_site,R.class_of
        local tries=0
        ai.find_site=function(_,sx,sy,o)
            assert(o.max==0)
            tries=tries+1
            if sx==39 and sy==19 then assert(not o.margin);return sx,sy end
        end
        x,y,id=choose()
        assert(x==39 and y==19 and id==71 and tries==9)
        R.class_of=function()return {size=2,range=300}end
        assert(not choose(),"the outer site must be in range")
        R.class_of=class
        local outer=0
        ai.find_site=function(_,sx,sy,o)
            if not o.margin then
                outer=outer+1
                local d=(sx+1-target.x)^2 + (sy+1-target.y)^2
                assert(d==13 or d==16, "only the first patch gets a wider search")
            end
        end
        assert(not choose(),"blocked sites stay blocked")
        assert(outer==12)
        ai.find_site=find
    end
    memory.spears, memory.t.personality.demand_split = {}, true
    ai.build = function(ids, class, bx, by)
        assert(class==tower and #ids==1)
        placed={bx,by}
        return "ok","none",1,77
    end
    local function next_order(...)
        R.begin_step(view)
        check(...)
    end
    crew=true
    next_order(38,19,17)
    next_order(4,7,nil,4,7)
    memory.t.deathmatch=true
    next_order(6,8,17)
    memory.t.deathmatch=false
    local prior=R.of_type
    R.of_type=function() return {} end
    next_order(6,8,17)
    R.of_type=prior
    objects[73].range = 600
    x,y,id=choose()
    assert(id==72, "a range improvement now reaches the gold")
    local function spare() return B.outpost_site(view,memory,tower,true) end
    assert(select(3,spare())==72, "cover other crews before doubling up")
    second.amount=0
    assert(not choose() and select(4,spare())==1, "reinforce when the reserve can afford it")
    local U = require("classic_lua.units")
    local old, stock = U.cost, view.stock
    U.cost = function() return {stone=100} end
    view.stock = {stone=200}
    next_order(6,8,17) -- keep an existing crew order
    crew,gate,routine=false,true,true
    next_order(9,10)
    gate=false
    next_order(7,9,17)
    routine=false
    next_order(38,19,17)
    view.stock.stone=199
    assert(not start(view,memory,{class=tower,x=0,y=0,guard=17},1))
    U.cost,view.stock,crew=old,stock,true
    view.enemies={{town_x=1,town_y=20}}
    assert(not spare(), "one tower suffices in the rear")
    memory.army.deaths={[4002]=2}
    assert(select(3,spare())==71, "repeated attacks on a rear patch")
    R.of_type=function() return {73,74} end
    objects[74]={id=74, x=38,y=19,range=500}
    assert(not spare(), "two already cover it")
    R.of_type=prior
    memory.army.deaths=nil
    second.amount=3000
    view.enemies={}
    x,y,id=choose()
    assert(id==72 and x==9 and y==55, "before contact prefer the far side of the mine")
    R.danger_at=function(_,_,sy) return sy==53 end
    assert(not choose(), "no builders at an active fight")
    objects[73].range, target.amount = 500, 0
    assert(not choose(), "depleted mine")
    target.amount=3000
    R.drop_near=function() return false end
    assert(not choose(), "no outpost yet")
end
print("Classic staffed farm and metal tower site checks passed")
