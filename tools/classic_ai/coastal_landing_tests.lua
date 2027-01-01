-- Sightings on a real approach can arrive after the plan was created.
package.path = "data/ai/?.lua;" .. package.path
local coast = require("classic_lua.coast")
local army = require("classic_lua.army")
local guns = {}
local clock, scans = 50000, 0
local units = {[9]={id=9, type="transport", player=1}}
local L = {ships={9}, tx=45, ty=30, sea=6, state="board", state_t=43000, order_t=48000,
           board_x=12,board_y=35,board_wx=13,board_wy=35,site_x=40,site_y=30,water_x=39,water_y=30}
ai = {
    time=function() return clock end,
    unit=function(id) return units[id] end,
    class=function(name)
        return {range=name=="guard" and 920 or 1800, attack=33}
    end,
    can_hurt=function(name,target)
        assert(target=="transport")
        return name=="guard"
    end,
    memory=function(q)
        if q.near then return {} end
        assert(q.enemy and q.armed and q.buildings)
        return guns
    end,
    tile=function(x,y)
        if x>=40 then return {continent=5,sea=0,terrain=0} end
        return {continent=0,sea=6,terrain=1}
    end,
    area=function() return {category=1,id=17} end,
    shore=function(x,y,q)
        scans=scans+1
        assert(q.land==5 and q.sea==6)
        return 40,y
    end,
}

-- AA guns are harmless to transports. The old plan stands.
guns={{id=22,type="aa",x=41,y=29}}
assert(not coast.check(L,clock,1) and scans==0)
-- The scouting report covers both the shore and the ship's footprint.
-- Round up a 9.2-tile range before adding a margin. Of the other
-- discovered beaches only the one sixteen tiles south is clear.
guns[#guns+1]={id=23,type="guard",x=40,y=27}
assert(not coast.check(L,clock+500,1) and scans==0)
assert(coast.check(L,clock+3000,1)=="divert")
assert(L.site_x==40 and L.site_y==46 and L.water_x==39 and L.water_y==46)
assert(L.state=="board" and L.state_t==43000 and L.order_t==48000)

-- A new sighting during the voyage replaces the waypoint straight
-- away. The existing sailing deadline and reservation still apply.
L.state="sail"
guns[2].y=43
assert(coast.check(L,clock+6000,1)=="divert")
assert(L.site_y==22 and L.water_y==22 and L.ships[1]==9)
assert(L.state_t==43000 and not L.order_t)
guns[#guns+1]={id=24,type="guard",x=40,y=20}
assert(coast.check(L,clock+9000,1)=="blocked")
assert(L.site_y==22)
-- Once unloading has begun the soldiers ashore still need the rest.
L.state="unload"
assert(not coast.check(L,clock+12000,1))
L.state="sail"
local cross = {L=L}
army.cross_back(cross,{id=4},"guarded")
assert(cross.home and L.site_x==12 and L.site_y==35 and L.water_x==13 and L.water_y==35)
assert(L.state_t==clock and L.order_t==0)
print("Coastal landing checks passed")
