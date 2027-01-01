-- Route choice uses the player's sightings. The lab supplies the
-- hardware, while a real match also has to afford it and get it there.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.lift")
local N = require("lib.navy")
local now, seen, enemies, stopped = 0, true, {}
local home, zone = {x=10,y=20}, {x=50,y=20}
local types = {
    tank={can_board_sea=true, can_board_air=true, transport_size=2},
    foot={can_board_sea=true, can_board_air=true, transport_size=1},
    cannon={can_board_sea=true, can_board_air=false, transport_size=1},
    scout={can_board_sea=false, can_board_air=true, transport_size=1},
    outpost={can_board_sea=false, can_board_air=false},
    escort={category="ship", range=1000},
    fighter={category="air", range=600},
    aa={category="building", range=750},
    sub={category="ship", range=800},
}
local units = {}
for i, k in ipairs({"tank","foot","cannon","scout","outpost","tank","tank"}) do
    units[i]={type=k,player=1}
end
units[55] = {player=1,type="escort",x=43,y=20}
units[56] = {player=1,type="fighter",x=44,y=20}
units[57] = {player=2,type="fighter"}
units[59] = {player=1,type="aa"}
units[88] = {player=1,cargo=1,x=42,y=20}
ai = {
    me=function() return 1 end,
    time=function() return now end,
    units=function(spec)
        assert(spec.armed and spec.near[1]==50 and spec.near[3]==14)
        return {55,56,57,59}
    end,
    unit=function(id) return units[id] end,
    class=function(k) return types[k] end,
    tile=function(x) return {visible=seen,continent=1,terrain=0,sea=0} end,
    area=function(x) return {category=1,id=x>56 and 3 or 2} end,
    reach=function() return true end,
    memory=function(s) assert(s.enemy and s.armed) return enemies end,
    can_hurt=function(attacker,target)
        if target=="ship" then return attacker=="sub" end
        return attacker=="aa" or attacker=="fighter" or attacker=="escort"
    end,
    stop=function(ids) stopped=table.concat(ids,",") end,
}
local function assess() return R.survey(home,zone,"ship","heli") end
assert(assess().air and assess().sea)
assert(not R.swept(assess()))
units[55].x=46
assert(R.swept(assess())=="close")
seen=false
assert(not assess().air and assess().sea)
seen=true
units[56].inside=800
assert(assess().cover==1 and not assess().air)
units[56].inside=nil
enemies={{type="sub",x=25,y=32}, {type="fighter",x=50,y=39}}
assert(assess().air and not assess().sea and assess().gun=="sub")
assert(R.swept(assess())=="contact")
enemies={{type="aa",x=38,y=32}, {type="sub",x=63,y=20}}
assert(not assess().air and assess().aa=="aa" and assess().sea)
-- A threat behind the embarkation point or past the beach counts
-- only when it can actually reach the end of the segment.
enemies={{type="sub",x=-3,y=20},{type="aa",x=62,y=20}}
assert(assess().sea and not assess().air)
assert(not R.survey(zone,zone,"ship","heli").air)
assert(R.zone(50,20,70,20).rx==56, "ignore misleading reach across a strait")

local all, sea, air = {sea=true,air=true}, {sea=true}, {air=true}
local ships, planes = {{id=30,cap=2}}, {{id=88,cap=4}}
local a,b = R.routes({1}, ships, planes, all)
assert(a and not b)
a,b = R.routes({1,2}, ships, planes, all)
assert(not a and b and #b.units==2)
a,b = R.routes({2,3,1,4}, ships, planes, all)
assert(table.concat(a.units,",")=="2,3" and table.concat(b.units,",")=="1,4")
local small = {{id=33,cap=6,cargo=1},{id=34,cap=3},{id=35,cap=3}}
a,b = R.routes({1,6,7}, small, {{id=88,cap=2}}, all)
assert(#a.units==2 and #b.units==1 and a.ships[1].id==34 and b.units[1]==7)
for _,case in ipairs({{{1,2},sea},{{3},air},{{4},sea},{{1,5},all},{{1},{}},{{1,1},all},{{},all}}) do
    a,b = R.routes(case[1], ships, planes, case[2])
    assert(not a and not b)
end

local function trip()
    return {state="board",home=home,zone=zone,aircraft={{id=88}}},
        {state="board",board_x=10,board_y=20,board_wx=11,board_wy=20,soldiers={1,2,57,100}}
end
local function order(f,L,abort) now=now+3000 return R.orders(f,L,"ship","heli",abort) end
local flight, boat=trip()
enemies={}
assert(order(flight,boat)=="hold" and boat.hold=="airlift")
flight.state="ready"
assert(order(flight,boat)=="hold" and not boat.hold)
boat.state="sail"
assert(order(flight,boat)=="go")
flight.state="fly"
units[56].inside=800
assert(order(flight,boat)=="go", "finish over a visible safe beach")
units[88].x=41
assert(order(flight,boat)=="go", "one covering fighter can finish a short approach")
units[88].x=35
local command,back=order(flight,boat)
assert(command=="recall" and not back)
units[56].inside=nil
assert(order(flight,boat)=="recall", "do not relaunch a recalled flight")
flight, boat=trip()
enemies={{type="sub",x=25,y=20}}
command,back=order(flight,boat)
assert(command=="recall" and back)
units[2].inside=34
N.return_home(boat)
assert(stopped=="1" and boat.state=="sail" and boat.water_x==11 and boat.site_x==10 and not boat.hold)
flight, boat=trip()
enemies={}
command,back=order(flight,boat,true)
assert(command=="recall" and back)
flight, boat=trip()
flight.state="fly"
units[88].x=50
enemies={{type="aa",x=50,y=20}}
assert(order(flight)=="recall", "local AA overrides an imminent drop")
enemies={}
assert(not R.finish_drop({state="board"}, {cover=1,visible=true}))
units[88].x=41
assert(not R.finish_drop(flight,{cover=0,visible=true}))
assert(not R.finish_drop(flight,{cover=1,visible=false}))
units[88].x=42
assert(R.finish_drop(flight,{cover=0,visible=true}))

-- Both transports must wait at home for replacement cover. A new
-- threat, a home alert or a prolonged gap ends the whole attempt.
flight, boat = trip()
units[56].inside = 800
assert(order(flight,boat) == "hold" and flight.gap and boat.hold == "airlift")
flight.state = "ready"
assert(order(flight,boat) == "hold" and boat.hold == "airlift")
units[56].inside = nil
assert(order(flight,boat) == "hold" and not flight.gap and not boat.hold)
boat.state = "sail"
assert(order(flight,boat) == "go")
units[56].inside = 800
flight, boat = trip()
assert(order(flight,boat) == "hold")
enemies = {{type="aa",x=50,y=20}}
command, back = order(flight,boat)
assert(command == "recall" and back)
enemies = {}
flight = trip()
assert(order(flight) == "hold")
now = now + 90000
assert(order(flight) == "recall")
units[56].inside = nil

-- A submarine along the straight flight path is behind a peninsula.
-- While loading, check the ship's actual course on every review.
flight, boat = trip()
boat.expedition, boat.water_x, boat.water_y = true, 49, 20
ai.route = function(bx, by, wx, wy, options)
    assert(bx == 11 and by == 20 and wx == 49 and wy == 20 and options.sea)
    return {{11, 42}, {49, 42}}
end
enemies = {{type="sub", x=30, y=20}}
assert(order(flight, boat) == "hold")
flight.state = "ready"
assert(order(flight, boat) == "hold" and not boat.hold)
enemies = {{type="sub", x=30, y=42}}
command, back = order(flight, boat)
assert(command == "recall" and back and flight.warning == "sub")
enemies = {}
boat.blocker = {type="gun"}
assert(R.channel(boat, "ship", now) == "gun")
boat.blocker = nil
assert(not R.channel(boat, "ship", now))
print("Island route checks passed")
