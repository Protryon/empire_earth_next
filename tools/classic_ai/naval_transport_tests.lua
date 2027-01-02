-- Docks provide sea transports. Mixed fleets can also have aircraft
-- and spacecraft, which cannot follow a voyage between two shores.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local N = require("lib.navy")
local Ferry = require("classic_lua.ferry")
local R = require("classic_lua.resource")
local Dispatch = require("classic_lua.dispatch")
local Army = require("classic_lua.army")

local function get(f, name)
    for i=1,math.huge do
        local k, v = debug.getupvalue(f, i)
        assert(k, name)
        if k == name then return v end
    end
end

local list = {1,2,3,4,5,6,7,8}
local classes = {
    helicopter = {domain="land", transport_domain="air", transport=10},
    passenger = {domain="land", transport_size=1,can_board_sea=true},
    tank = {domain="land", transport_size=2,can_board_sea=true},
    space = {domain="space", transport=30},
    ship = {domain="sea", transport=14},
    empty = {domain="sea", transport=0},
}
local units = {
    {type="helicopter"}, {type="space"}, {type="ship", inside=77},
    {type="ship", cargo=1}, {type="ship"}, {type="empty"}, {type="ship"},
    {type="unknown"},
}
units[100],units[101]={type="passenger",player=1},{type="passenger",player=1}
ai = {
    me=function() return 1 end,
    class=function(k) return classes[k] end,
    unit=function(id) return units[id] end,
    units=function(q)
        if q.type=="b_dock" then return {90} end
        assert(q.category=="transport")
        return list
    end,
    keys=function(t)
        local keys={}
        for k in pairs(t) do keys[#keys+1]=k end
        return keys
    end,
}
local ship
N.plan = function(target, ids, ships)
    assert(#ships == 1)
    if target.player == 0 then
        assert(#ids==2 and table.concat(ships[1].seats,",")=="100,101")
    end
    ship = ships[1].id
    return {ships={ship},soldiers=ids}
end
local function view()
    return {time=20000, era=ERA.atomic_modern, enemies={{player=2}}}
end
local function memory()
    return {ferry={next_island=0}, army={groups={[12]={crossing={L={ships={5}}}}}},
        t={behavior={island_expansion_timer_medium=1},difficulty=1}}
end

-- A ferry must skip both busy ships as well as the non-naval units.
local citizens = {{id=100},{id=101}}
local patch = {id=10, kind="iron", x=38, y=25}
local m = memory()
assert(Ferry.request(view(), m, citizens, patch))
assert(ship==7, "non-naval ferry")
assert(Ferry.busy(m, 100))
assert(not Dispatch.can_join(100,"repair",32))
assert(not Dispatch.can_join(101,"garrison",18))
R.begin_step(view())
assert(#N.transports()==5) -- shared API also supports callers without a domain
local boats = N.transports("sea")
assert(#boats==3 and boats[1].cargo==1 and boats[3].cap==14)
assert(#N.transports("air")==1 and N.transports("air")[1].id==1)
assert(#N.transports("space")==1 and N.transports("space")[1].id==2)

-- A raid cannot steal the ferry. A free ship can take the crossing.
local free = Dispatch.free_transports
assert(#free(m)==0)
local available = free(memory())
assert(#available==1 and available[1].id==7)
local cross = get(Army.update_groups, "cross_step")
local function group()
    return {id=25, units={100,101}, enemy=2, x=40, y=70}
end
local g = group()
ship = nil
cross(view(), {}, g)
assert(ship==5 and g.crossing.L.ships[1]==5)

-- A crossing cannot take the vessel already assigned to a sea raid.
local other = {sea={raid={phase="out",L={ships={5}}}}}
ship=nil
cross(view(),other,group())
assert(ship==7)

-- The army reserves its ship at the end of one step. The ferry
-- can ask first next step, while the deck is still empty. Neither
-- the ferry nor a naval raid may use that hull. No cached list of
-- ships from the previous step is needed, including after a load.
do
    local state, army = memory(), group()
    state.army.groups[25] = army
    cross(view(),state,army)
    assert(army.crossing.L.ships[1]==7)
    assert(#free(state)==0)
    assert(not Ferry.request(view(),state,citizens,patch))
    army.crossing=nil
    assert(Ferry.request(view(),state,citizens,patch) and ship==7)
    assert(#free(state)==0)
    state.ferry.trip=nil
    R.begin_step(view())
    state.sea={raid={phase="back",L={ships={7}}}}
    assert(#free(state)==0)
    state.sea.raid.phase="raid"
    assert(#free(state)==1)
    -- A remembered hull can have been replaced by an upgrade.
    units[17]={id=7, type="ship"}
    army.crossing={L={ships={17}}}
    assert(#free(state)==0)
    units[17]=nil
end

-- Eight tanks need two ships even though their head count fits in
-- one. Keep the group together until all sixteen places are ready.
local tanks=group()
tanks.units={}
for i=111,118 do
    units[i]={type="tank",player=1}
    tanks.units[#tanks.units+1]=i
end
local waiting=view()
ship=nil
cross(waiting,other,tanks)
assert(not ship and not tanks.crossing.L and waiting.needs.crossing==2)
local planned=N.plan
N.plan=function(_,ids,ships)
    assert(#ids==8 and #ships==2)
    assert(#ships[1].seats==7 and #ships[2].seats==1)
    return {ships={ships[1].id,ships[2].id}}
end
other.sea.raid.phase="raid"
cross(view(),other,tanks)
assert(#tanks.crossing.L.ships==2)
N.plan=planned

-- The transports seat 28. An army of forty can establish a beachhead
-- without sending a lone ship. An unsafe site never splits the army.
do
    local stop, release, clock = ai.stop, ai.release, ai.time
    ai.time = function() return 20000 end
    local stopped, released
    ai.stop = function(ids) stopped=table.concat(ids,",") end
    ai.release = function(ids) released=table.concat(ids,",") end
    local function force()
        local f=group()
        f.units, f.aims = {}, {}
        for i=201,240 do
            units[i]={type="passenger",player=1}
            f.units[#f.units+1]=i
            f.aims[i]=5
        end
        return f
    end
    local function wait(opts, setup)
        local f=force()
        if setup then setup(f) end
        local v=view()
        cross(v,opts,f)
        assert(not f.crossing.L and v.needs.crossing>0 and #f.units==40 and not released)
    end
    local island={t={island=true}}
    wait({})
    wait({t={island=true,deathmatch=true}})
    wait({t=island.t, dispatch={time=3,alert=5}})
    wait({t=island.t,sea={raid={phase="out",L={ships={5}}}}})
    wait(island,function(f) f.mission=3 end)
    wait(island,function(f) f.wonder_id=18 end)
    local blocked=force()
    blocked.goto_x, blocked.goto_y=12,15
    N.plan=function() return nil,"no_shore" end
    cross(view(),island,blocked)
    assert(not blocked.crossing and #blocked.units==40 and not released)
    local launch=force()
    N.plan=function(_,ids,ships)
        assert(#ids==28 and #ships==2 and #ships[1].seats==14 and #ships[2].seats==14)
        return {ships={ships[1].id,ships[2].id}}
    end
    cross(view(),island,launch)
    assert(#launch.units==28 and launch.aims[228]==5 and not launch.aims[229])
    assert(stopped==released and released=="229,230,231,232,233,234,235,236,237,238,239,240")
    ai.stop, ai.release, ai.time, N.plan=stop,release,clock,planned
end

-- Mixed units do not all need berths. An Apache flies alongside.
-- A dead, captured or already garrisoned member cannot block a trip.
classes.apache={category="air",domain="land",can_board_sea=false}
classes.jet={category="air",domain="air",can_board_sea=false}
units[40]={type="apache",player=1,x=9,y=10}
units[41]={type="jet",player=1}
units[42]={type="tank",player=2}
units[43]={type="tank",player=1,inside=92}
local ground, air = Ferry.passengers({40,41,42,43,44,100})
assert(table.concat(ground,",")=="41,100" and table.concat(air,",")=="40")
local mixed=group()
mixed.units={40,42,43,44,100,101}
N.plan=function(_,ids,ships)
    assert(table.concat(ids,",")=="100,101" and #ships==1)
    return {ships={ships[1].id}}
end
cross(view(),{},mixed)
assert(table.concat(mixed.crossing.L.screen,",")=="40")
units[5].x,units[5].y,units[5].cargo,units[5].player=24,31,2,1
local target, moved, attacked
ai.seen=function(q)
    assert(q.enemy and q.near[1]==24 and q.near[2]==31)
    return target and {target} or {}
end
ai.move=function(ids,x,y,opts) moved={table.concat(ids,","),x,y,opts.forced} end
ai.attack=function(ids,id) attacked={ids[1],id} end
ai.can_hurt=function(a,b) return a=="apache" and b=="sub" or a=="sub" and b=="ship" end
Ferry.escort(mixed.crossing.L,40000)
assert(moved[1]=="40" and moved[2]==24 and moved[3]==31 and moved[4])
units[97],target={type="sub",player=2,id=97},97
Ferry.escort(mixed.crossing.L,43000)
assert(attacked[1]==40 and attacked[2]==97)
units[40].action, units[40].target, attacked = "attack", 97, nil
Ferry.escort(mixed.crossing.L,46000)
assert(not attacked)
units[5].cargo=0
N.plan=planned

-- Only empty ships and walkers that are still far away should move.
-- Loading must wait for a distant ship to reach the boarding shore.
local test = {state="board", state_t=50000, board_x=11, board_y=10,
    board_wx=12, board_wy=10, ships={5,51,52,53}, soldiers={101,102,42,43}}
units[51] = {x=16,y=10,player=1,cargo=0}
units[52] = {x=32,y=30,player=1,cargo=1}
units[53] = {x=32,y=30,player=2,cargo=0}
units[101].x,units[101].y = 13,10
units[102] = {x=2,y=4,player=1}
local moves={}
ai.move=function(ids,x,y,opts)
    assert(opts.forced and y==10)
    moves[#moves+1] = table.concat(ids,",") .. "@" .. x
end
assert(Ferry.muster(test,50000) and Ferry.muster(test,52000))
assert(table.concat(moves," ")=="5@12 102@11")
units[5].x,units[5].y=12,11
assert(not Ferry.muster(test,54000) and test.mustered)
units[5].y=31
assert(not Ferry.muster(test,55000))
test.mustered=nil
assert(not Ferry.muster(test,110000) and #moves==2)

-- No ship available. Both callers report the unmet lift to purchasing.
list = {1,2,3,4,6,8}
local v = view()
ship = nil
assert(not Ferry.request(v, memory(), citizens, patch))
assert(v.needs.stranded==2 and not ship)
assert(#free(memory())==0)
cross(v, {}, group())
assert(v.needs.crossing==2 and not ship)

-- Timing out on an occupied ship must not strand the passengers.
local returning = group()
local loaded = {ships={5},state="unload",aboard=2,unloading={[5]={x=51,y=40}},
    board_x=15,board_y=17,board_wx=16,board_wy=17,site_x=51,site_y=40}
returning.crossing = {L=loaded}
N.landing_step = function() return "aborted", "unload_timeout" end
ai.time = function() return 20000 end
cross(view(),{},returning)
assert(returning.crossing.home and loaded.state=="sail" and not loaded.unloading)
assert(loaded.water_x==16 and loaded.water_y==17 and loaded.site_x==15 and loaded.site_y==17)

-- A reported land mass can change beneath a target building.
-- The landed group should keep walking to its existing objective.
local need = get(Army.update_groups, "needs_crossing")
ai.tile = function() return {explored=false} end
local forces = group()
local town = memory()
town.t.island = true
forces.task, forces.aims = "attack", {}
units[100].x, units[100].y = 30,48
units[101].x, units[101].y = 32,48
ai.time = function() return 20000 end
ai.reach = function() return true end
N.landing_step = function() return "landed", {100,101} end
forces.crossing = {L={ships={5}, site_x=28, site_y=49, state="unload"}}
cross(view(), town, forces)
assert(not forces.crossing and forces.landing and forces.landing.sx == 28)
ai.reach = function(x,y,tx,ty) return tx == 28 and ty == 49 end
assert(not need(view(),town,forces))
-- A new target or a group cut off from the beach needs a new plan.
forces.y = 78
assert(need(view(),town,forces))
forces.y = 70
ai.reach = function() return false end
assert(need(view(),town,forces))
-- A shipyard shares a region with a land building. The yard's
-- lower id must not hide the building from the ground force.
local regions = get(get(Army.update_groups, "assign_task"), "target_regions")
local file={next=90000, buildings={
    {x=59,y=65,id=1,influence=5}, {x=60,y=65,id=2,influence=7},
    {x=43,y=58,id=3,influence=11}}}
local intel = {army={files={[2]=file}}}
ai.tile=function(x) return {terrain=x==59 and 1 or x==43 and 10 or 0} end
local ground_targets, flight_targets = regions(intel,2,true), regions(intel,2)
assert(#ground_targets==1 and ground_targets[1].id==2 and ground_targets[1].score==23)
assert(#flight_targets==2 and flight_targets[1].id==1 and flight_targets[2].id==3)
-- A hull may be much larger than the number of jobs on one patch.
-- Respect the actual mining limit on both sides of the crossing.
do
    local R = require("classic_lua.resource")
    local state = memory()
    list = {7}
    state.t.island, state.t.behavior.mining_limit = true, 6
    local assigned = 6
    R.gatherers = function(id) assert(id==10) return assigned end
    local mine = {id=10, kind="gold", x=38, y=25, amount=800}
    local idle = {}
    R.unit = function(id) return id==10 and mine or units[id] end
    R.tower_risk = function() return false end
    R.add_idle = function(_,id) idle[#idle+1]=id end
    R.send_to_gather = function(_,id,site)
        assert(site==mine and id==100)
        assigned = assigned+1
        return true
    end
    local passengers
    N.plan = function(_,ids,ships)
        passengers=ids
        return {ships={ships[1].id},soldiers=ids}
    end
    local function crossing() return Ferry.request(view(),state,citizens,mine) end
    R.begin_step(view())
    assert(not crossing() and not state.ferry.trip)
    assigned=5
    state.army.groups[13]={crossing={L={ships={7}}}}
    local request=view()
    assert(not Ferry.request(request,state,citizens,mine))
    assert(request.needs.stranded==1, "price the available job only")
    state.army.groups[13]=nil
    assert(crossing() and #passengers==1 and passengers[1]==100)
    assert(not Ferry.busy(state,101))
    N.landing_step = function() return "landed", passengers end
    assigned=6
    R.begin_step(view())
    Ferry.step(view(),state)
    assert(not Dispatch.can_join(100,"repair",32))
    assert(assigned==6 and idle[1]==100 and not Ferry.busy(state,100))
    assigned=4
    R.begin_step(view())
    assert(crossing() and #passengers==2)
    assigned=5
    R.begin_step(view())
    Ferry.step(view(),state)
    assert(assigned==6 and #idle==2 and idle[2]==101)
    state.t.planets=true
    R.begin_step(view())
    assert(crossing() and #passengers==2, "planetary expeditions are separate")
    state.ferry.trip=nil
    R.begin_step(view())
    Dispatch.claim_crew({100},"build",23)
    assert(crossing() and #passengers==1 and passengers[1]==101)
    assert(Dispatch.can_join(100,"repair",23))
    state.ferry.trip=nil
    local no_crew=view()
    assert(not Ferry.request(no_crew,state,citizens,mine))
    assert(not (no_crew.needs and no_crew.needs.stranded))
end
print("naval transport tests passed")
