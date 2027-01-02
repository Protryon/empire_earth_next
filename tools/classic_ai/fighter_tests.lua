-- Exercise an actual fighter task with a newly spotted missile tower.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local Army = require("classic_lua.army")
local functions, visited = {}, {}
local function visit(fn)
    if type(fn) ~= "function" or visited[fn] then return end
    visited[fn] = true
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        if not key then break end
        if type(value) == "function" then
            functions[key] = value
            visit(value)
        end
    end
end
for _, fn in pairs(Army) do visit(fn) end
local step, valid = assert(functions.air_step), assert(functions.air_task_valid)
local classes = {
    fighter={ai_kind=0xc,flight_time=10}, carrier={ai_kind=0x17,flight_time=5},
    bomber={ai_kind=0xe,flight_time=10}, helicopter={ai_kind=0xc,flight_time=0},
    missile={range=801}, cannon={range=1600}, scout={}
}
local fleet = {
    [1]={type="fighter",id=1,inside=8,x=-10000,y=-10000,action="inside"},
    [2]={type="fighter",id=2,base=8,x=24,y=30,action="idle"},
    [8]={type="airport",id=8,player=1,x=9,y=8},
    [12]={id=12,type="scout",x=62,y=30,category="air",armed=true}
}
local tower = {type="missile",x=80,y=30,id=30}
local known = {tower,{id=31,type="cannon",x=50,y=30}}
local moves, seen, attacks, scans = {}, {}, {}, 0
ai = {
    me=function() return 1 end,
    unit=function(id) return fleet[id] end,
    class=function(name) return classes[name] end,
    keys=function(t)
        local keys={}
        for id in pairs(t) do keys[#keys+1]=id end
        table.sort(keys)
        return keys
    end,
    memory=function(q)
        assert(q.buildings and q.armed and q.enemy)
        scans = scans + 1
        return known
    end,
    can_hurt=function(name) return name~="cannon" end,
    seen=function() return seen end,
    attack=function(ids,target) attacks[target]=ids end,
    move=function(ids,x,y,opts)
        assert(opts.forced)
        for _,id in ipairs(ids) do moves[id]={x,y} end
        return "ok"
    end
}
R.bind_classes({})
local view={time=1000,town_x=14,town_y=15}
local g={id=4,task="attack",x=62,y=30,enemy=2,units={1,2},aims={},task_check=15000}
local function run(t)
    moves, attacks, view.time = {}, {}, t
    R.begin_step(view)
    step(view,{},g)
end
-- Both planes share a scan. The tower has nine tiles of range and
-- another nine for turning. Only the plane outside receives an order.
run(1000)
assert(scans==1 and g.air_blocked==2 and not moves[1] and moves[2][1]==9)
assert(valid(view,{},g))
run(2000)
assert(not next(moves))
run(15000)
assert(moves[2] and not valid(view,{},g), "choose a different mission at review")
-- A safe destination can still have a target inside the gun's reach.
g.x, seen = 61, {12}
run(16000)
assert(not next(moves) and g.air_blocked==2 and not next(g.aims))
-- The tower disappears from memory. The next step can intercept.
known = {known[2]}
run(17000)
assert(moves[1][1]==62 and moves[2][1]==62 and not g.air_blocked)
assert(g.aims[1]==12 and g.aims[2]==12)
-- On the return leg only the exposed plane is recalled, even though
-- it had a target. Do not force movement to an exposed airfield.
known, seen, fleet[2].x = {tower}, {}, 64
g.sent["2"], g.task_check = 40000, 50000
run(30000)
assert(g.air_blocked==1 and moves[2][1]==9 and not g.aims[2])
-- The first evasive order overrides the previous resend delay. Hold
-- off chasing a safe contact again once the plane has turned around.
fleet[2].x, fleet[12].x, seen = 45, 50, {12}
run(31000)
assert(g.air_blocked==1 and moves[1] and not moves[2] and not g.aims[2])
fleet[12].x, seen = 62, {}
fleet[8].x, fleet[8].y = 63,30
run(41000)
assert(not moves[2])
fleet[8] = nil
run(42000)
assert(moves[2][1]==14 and moves[2][2]==15)
g.task_check = 92000
run(50000)
assert(not g.air_blocked, "the next review should release the returning fighter")
-- Carrier fighters obey the same restriction. Bombers keep their
-- deliberate attack order and a mixed flight can finish its task.
g.x, seen = 62, {12}
fleet[1].type, fleet[2].type = "carrier","bomber"
run(53000)
assert(g.air_blocked==1 and not moves[1] and attacks[12][1]==2)
assert(g.state=="fighting")
-- Preserve existing missions for space fighters, defensive flights
-- and helicopters without a fuel clock.
g.units={1}
fleet[1].type="helicopter"
run(54000)
assert(not g.air_blocked and moves[1])
fleet[1].type, g.space="fighter",true
run(55000)
assert(not g.air_blocked and moves[1])
g.space,g.task=false,"defend"
run(56000)
assert(not g.air_blocked and moves[1])
