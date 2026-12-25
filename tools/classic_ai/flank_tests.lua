-- Test the militia through its normal entry point. The real engagement
-- harness separately checks movement, sight and damage in the simulator.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local types = {
    foot = {domain="land", ai_kind=4, family=13},
    cavalry = {domain="land", ai_kind=4, family=15},
    bow = {domain="land", ai_kind=4, family=14},
    catapult = {domain="land", ai_kind=20, family=10},
    boat = {domain="water", ai_kind=4, family=15},
}
local units, guards, seen, orders, memory, view, route, accept
local R = {
    d2=function(x,y,a,b) return (x-a)^2+(y-b)^2 end,
    unit=function(id) return units[id] end,
    town=function(v) return v.town_x, v.town_y end,
    class_of=function(c) return assert(types[c]) end,
}
package.loaded["classic_lua.resource"] = R
local defense = dofile(arg[1] or "data/ai/classic_lua/militia.lua")

ai = {}
function ai.keys(t)
    local ids = {}
    for k in pairs(t) do ids[#ids+1] = k end
    table.sort(ids)
    return ids
end
function ai.units(q) assert(q.category == "soldier") return guards end
function ai.seen(q) assert(q.enemy and q.armed) return seen end
function ai.reach(x, y, a, b) return route(x, y, a, b) end
function ai.tile(x, y) return {explored = route(x, y, x, y)} end
function ai.can_hurt() return true end
function ai.move(ids, a, b, opts)
    assert(#ids == 1 and opts.forced)
    if not accept then return "blocked" end
    orders[ids[1]] = {x=a, y=b}
    return "ok"
end
function ai.attack(ids, target)
    for _, id in ipairs(ids) do orders[id] = {target=target} end
    return "ok", nil, #ids
end

local function add(id, owner, kind, x, y)
    units[id] = {player=owner, id=id, x=x, y=y, type=kind, category="soldier", hp=100, attack=10,
                 speed=60, range=(kind=="catapult" or kind=="bow") and 600 or 80}
end
local function reset(riders, foot)
    view = {time=0, epoch=3, era=ERA.bronze, town_x=30, town_y=30}
    memory = {me=1, army={groups={}}}
    units, guards, seen, route, accept = {}, {}, {}, function() return true end, true
    for i=1,riders+foot do
        guards[i] = i
        add(i,1,i<=riders and "cavalry" or "foot",30,27+i)
    end
    for i=1,3 do
        seen[i] = i+30
        add(i+30,2,"foot",40,28+i)
    end
    add(40,2,"catapult",45,32)
end
local function step(time)
    view.time, orders = time, {}
    defense.counter_siege(view, memory)
    return #ai.keys(orders)
end

-- Only stage after the column remains on approach through two checks.
reset(7,7)
assert(step(0)==0 and step(2999)==0 and step(3000)==6)
for id, o in pairs(orders) do
    assert(id<=7 and o.y>33 and o.x>30 and memory.militia.fight[id]>6000)
end
seen[4] = 40
assert(step(6000)==6)
for id, o in pairs(orders) do assert(o.target==40) end
local ids = ai.keys(orders)
units[ids[1]].player = 2
units[ids[2]].inside = 900
units[ids[3]] = nil
units[ids[4]].x = 49
units[ids[5]].action, units[ids[5]].target = "attack", 40
assert(step(9000)==2)
assert(orders[ids[4]].x==30 and orders[ids[6]].target==40)
seen[4] = nil
assert(step(12000)==2 and not memory.siege_flank, "return only riders still in the pursuit")

reset(6,4)
assert(step(0)==0 and step(3000)==6)
assert(step(24000)==0 and not memory.siege_flank, "a false alarm releases the guard without forcing it through the fight")
assert(step(30000)==0 and step(33000)==0, "do not repeat immediately")
reset(6,4)
seen[4] = 40
assert(step(0)==2 and not memory.siege_flank, "a visible gun already gets a direct response")
for _, distance in ipairs({16,19}) do
    reset(6,4)
    assert(step(0)==0 and step(3000)==6)
    seen[4], units[40].x = 40,30+distance
    if distance == 16 then units[40].range = 80 end
    assert(step(6000)==2 and not memory.siege_flank, "hand a ram or distant gun to direct defense immediately")
    for _, o in pairs(orders) do assert(o.target==40) end
end
reset(6,4)
assert(step(0)==0 and step(3000)==6)
seen[4] = 40
assert(step(6000)==6 and step(65000)==6 and not memory.siege_flank, "end even an active chase")
local back = 0
for _, o in pairs(orders) do
    if o.x==30 and o.y==30 then back=back+1 else assert(o.target==40) end
end
assert(back==4, "the normal two-rider response can resume on the same check")

reset(4,8)
step(0)
for _, id in ipairs(seen) do units[id].x = 20 end
assert(step(3000)==0, "check the same side twice")
for _, id in ipairs(seen) do units[id].x = 26 end
assert(step(6000)==0, "a fast raid already inside town needs direct defense")
reset(5,7)
step(0)
assert(step(9000)==0, "do not reuse a stale approach")
reset(3,7)
view.era = ERA.copper
assert(step(0)==0 and step(3000)==0)
reset(3,6)
assert(step(0)==0 and step(3000)==0, "need a home guard")
reset(2,12)
assert(step(0)==0 and step(3000)==0, "do not spend the only two riders")

reset(6,9)
memory.army.groups = {
    {units={1}, mission=2}, {units={2}, role="raid"}, {units={3}, role="push"},
    {units={4}, mission=1, x=60, y=55},
}
assert(step(0)==0 and step(3000)==0, "keep commitments elsewhere")
reset(6,9)
memory.militia = {fight={[1]=15000}}
units[2].type, units[2].range = "bow",600
units[3].action, units[3].target = "attack",31
units[31].x, units[31].y = units[3].x+1, units[3].y
units[4].inside = 90
assert(step(0)==0 and step(3000)==0, "respect local fights, garrisons and missile troops")
reset(6,8)
route = function(x,y,a,b) return x==a and y==b or x==30 and y==30 end
assert(step(0)==0 and step(3000)==0, "no reachable flank for three")
reset(6,8)
accept = false
assert(step(0)==0 and step(3000)==0 and not memory.siege_flank and not memory.next_flank)
reset(6,8)
units[31].type = "boat"
assert(step(0)==0 and step(3000)==0, "count land contacts only")
print("Classic siege flank checks passed")
