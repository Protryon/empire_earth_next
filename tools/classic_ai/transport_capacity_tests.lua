-- A successful ai.load only acknowledges the command. Use the class
-- limits before boarding and verify each transport on a later step.
package.path = "data/ai/?.lua;" .. package.path
local N = require("lib.navy")
local classes = {
    foot={transport_size=1,can_board_sea=true,can_board_air=true},
    tank={transport_size=2,can_board_sea=true,can_board_air=true},
    mech={transport_size=2,can_board_sea=true,can_board_air=false},
    prophet={transport_size=5,can_board_sea=true,can_board_air=true},
    grounded={transport_size=1,can_board_sea=false},
    old={},
}
local people, loads, now = {}, {}, 60000
local boats={{id=81,cap=10},{id=82,cap=14},{id=83,cap=14,cargo=1}}
people[81]={x=11,y=2,player=1}
people[82]={x=11,y=3,player=1}
people[90]={x=9,y=1}
local function force(...)
    local ids={}
    for i,name in ipairs({...}) do
        people[i]={id=i,type=name,x=9,y=i,player=1}
        ids[i]=i
    end
    return ids
end
ai = {
    me=function() return 1 end,
    time=function() return now end,
    units=function(q) assert(q.type=="b_dock") return {90} end,
    unit=function(id) return people[id] end,
    class=function(t) return classes[t] end,
    tile=function(x,y)
        local water=x>10 and x<40
        return {sea=water and 8 or 0,continent=x<=10 and 1 or 2,terrain=water and 1 or 0}
    end,
    area=function(x) return {id=x<=10 and 20 or 27,category=1} end,
    shore=function() return 10,1,8 end,
    move=function() end,
    load=function(ids,ship)
        assert(not loads[ship])
        loads[ship]=table.concat(ids,",")
    end,
    get=function(ids)
        local out={x={},y={},cargo={},action={}}
        for k,id in ipairs(ids) do
            local u=people[id]
            out.x[k],out.y[k],out.cargo[k],out.action[k]=u.x,u.y,u.cargo or 0,u.action
        end
        return out
    end,
}
local ids=force("tank","tank","tank","tank","tank","tank","tank","tank")
local first=N.manifest(ids,{boats[2]},"sea")
assert(first.missing==2 and #first.units==7 and #first.ships==1)
local all=N.manifest(ids,boats,"sea")
assert(all.missing==0 and #all.units==8 and #all.ships==2)
assert(all.ships[1].id==82 and #all.ships[1].seats==7)
assert(all.ships[2].id==81 and #all.ships[2].seats==1)
assert(not boats[1].seats and not boats[2].seats)
local plan=assert(N.plan({player=2,x=42,y=4},all.units,all.ships,{site_x=40,site_y=1}))
assert(#plan.ships==2) -- eight people, sixteen spaces
-- A land objective needs a different island. A coastal raid can
-- deliberately use ships to reach another part of the home island.
local a = ai.area
ai.area=function(x) return {category=1,id=20} end
local function route(crossing)
    return N.plan({player=2,x=42,y=4},all.units,all.ships,{site_x=40,site_y=1,crossing=crossing})
end
local _, reason = route(true)
assert(reason=="same_island" and route(false))
ai.area=function(x) return {category=1,id=x==10 and 99 or a(x).id} end
_,reason=route(true)
assert(reason=="wrong_shore")
ai.area=a
local other=assert(route(true))
assert(other.origin==20 and other.destination==27)
-- The centre of this force is on a different shore. Skip the
-- passenger in the shallows when choosing the fallback on land.
do
    local old = ai.shore
    people[1].x, people[8].x = 11, 41
    local retries, pickup = 0, 10
    ai.shore = function(x, y, opts)
        if not opts.sea then return old() end
        assert(opts.sea==8 and opts.max==40)
        if x==13 then return 40,4 end
        assert(x==9 and y==2 and opts.land==1)
        retries = retries+1
        return pickup,2
    end
    local retry = assert(route(true))
    assert(retry.origin==20 and retry.board_x==10 and retry.board_y==2)
    assert(retry.board_wx==11 and retry.board_wy==2 and #retry.soldiers==8)
    assert(route(false).board_x==40 and retries==1)
    pickup = nil
    _,reason=route(true)
    assert(reason=="wrong_shore")
    pickup = 7
    _,reason=route(true)
    assert(reason=="no_board_water")
    ai.shore, people[1].x, people[8].x = old, 9, 9
end
N.landing_step(plan)
assert(loads[82]=="1,2,3,4,5,6,7" and loads[81]=="8")
-- Only a late arrival and the last tank still need to board. A
-- second load on the nearly full ship must leave room for the first.
people[82].cargo=6
for i=1,6 do people[i].inside=82 end
now,loads=now+30000,{}
N.landing_step(plan)
assert(plan.state=="board" and loads[82]=="7" and loads[81]=="8")
people[7].inside,people[8].inside=82,81
people[82].cargo,people[81].cargo=7,1
now,loads=now+1000,{}
N.landing_step(plan)
assert(plan.state=="sail" and plan.aboard==8 and not next(loads))

-- A nearby shoreline on the same sea belongs to another island.
local unloads=0
ai.shore=function(_,_,opts)
    assert(opts.land==2 and opts.sea==8)
    return 42,3
end
ai.unload=function(_,x,y)
    assert(x==42 and y==(unloads < 4 and 1 or 3))
    unloads=unloads+1
end
ai.reach=function(x,_,dest) assert(dest==40) return x>=40 end
plan.state="unload"
N.landing_step(plan)
assert(unloads==2)
N.landing_step(plan)
N.landing_step(plan)
assert(unloads==6)
-- Both ships still say "unload". Only the smaller ship's passengers
-- have stopped making progress.
people[81].action,people[82].action="unload","unload"
now=now+4000
people[82].cargo=6
N.landing_step(plan)
assert(unloads==6)
now=now+2000
N.landing_step(plan)
assert(unloads==7 and plan.unloading[81].tries==4 and plan.unloading[82].tries==3)
-- While the larger ship is sailing to the new point, a movement
-- action is still part of unloading. Hold each destination as long
-- as progress continues, then retry the one that stalls.
people[82].action="move"
people[82].x,now=15,now+4000
N.landing_step(plan)
assert(unloads==7)
people[82].x,now=24,now+5000
N.landing_step(plan)
assert(unloads==8 and plan.unloading[82].tries==3)
people[81].cargo,now=0,now+6000
N.landing_step(plan)
assert(unloads==9 and plan.unloading[82].tries==4)
-- One was left at home, one appeared in sight under enemy control.
people[82].cargo,people[81].cargo=0,0
for i=1,8 do
    people[i].inside,people[i].player,people[i].x=nil,i==6 and 2 or 1,i==1 and 5 or 42
end
local result,ashore=N.landing_step(plan)
assert(result=="landed" and table.concat(ashore,",")=="2,3,4,5,7,8")
local g={units=ids,aims={[1]=5,[6]=5}}
local released
ai.stop=function(left) assert(#left==1 and left[1]==1) end
ai.release=function(left) released=table.concat(left,",") end
require("lib.groups").landed(g,ashore)
assert(released=="1" and not next(g.aims) and table.concat(g.units,",")=="2,3,4,5,7,8")
-- The battery upgraded in transit. Its formation and the transport
-- manifest refresh their IDs at different times. Keep the gun either way.
people[101] = {player=1, id=102}
people[102] = people[101]
for _, pair in ipairs({{101,102}, {102,101}}) do
    local team = {units={pair[1], 1, 2}, aims={[1]=5}}
    released = nil
    require("lib.groups").landed(team, {2, pair[2]})
    assert(#team.units == 2 and team.units[2] == 2 and people[team.units[1]].id == 102)
    assert(released == "1" and not next(team.aims))
end
plan.state,plan.soldiers="unload",{1,6}
result,ashore=N.landing_step(plan)
assert(result=="aborted" and ashore=="no_landing")

-- A captured transport still appears in vision. Its passengers and
-- seats must disappear from the next load order even if alive.
people[81].player,people[81].cargo,people[82].cargo=2,5,0
local trip={ships={81,82},soldiers={1,2,6},state="board",state_t=now,
    board_wx=11,board_wy=1,seats={[81]={1},[82]={2,6}}}
loads={}
ai.move=function(ids) assert(#ids==1 and ids[1]==82) end
N.landing_step(trip)
assert(trip.aboard==0 and #trip.soldiers==2 and not loads[81] and loads[82]=="2")
people[82].player=2
result,ashore=N.landing_step(trip)
assert(result=="aborted" and ashore=="no_ships")
people[81].player,people[82].player=1,1
ai.move=function() end

-- A transport cannot be filled to its listed capacity by splitting
-- one tank between two leftover places.
local uneven={{id=81,cap=3},{id=82,cap=3}}
ids=force("tank","tank","tank")
local split=N.manifest(ids,uneven,"sea")
assert(split.missing==2 and #split.units==2)
ids=force("foot","foot","tank","tank")
local mixed=N.manifest(ids,uneven,"sea")
assert(mixed.missing==0 and table.concat(mixed.units,",")=="1,2,3,4")
assert(table.concat(mixed.ships[1].seats,",")=="3,1")
assert(table.concat(mixed.ships[2].seats,",")=="4,2")

-- Eligibility depends on the mode of transport. Leave a mech for
-- the landing craft. A missing passenger must never consume a place.
ids=force("mech","foot","prophet","foot","tank")
people[4].inside=77
ids[#ids+1]=99
local air=N.manifest(ids,{{id=8,cap=10}},"air")
assert(air.excluded==3 and table.concat(air.units,",")=="2,3,5")
local sea=N.manifest(ids,boats,"sea",3)
assert(table.concat(sea.units,",")=="1,2,3" and #sea.ships==1)
assert(#N.manifest(force("grounded"),boats,"sea").units==0)
assert(#N.manifest(force("old"),boats,"sea").units==1)
print("Transport capacity and boarding checks passed")
