-- A column owns one naval detachment only until it can cross.
package.path = "data/ai/?.lua;" .. package.path
local B = require("classic_lua.shore_guns")
local G = require("lib.groups")
local c, units, pool, attacks, moves, release, stopped
local memory, group, other, shore, view, visible
local ships = {heavy={domain="sea", speed=100, attack=100, reload=4000},
               transport={domain="sea", speed=100, attack=100, reload=1000, is_transport=true},
               tower={attack=80, reload=4000, hp=1750, range=500}}
ai = {
    me=function() return 1 end, time=function() return view.time end,
    keys=function(t)
        local ids={}
        for id in pairs(t) do ids[#ids+1]=id end
        table.sort(ids)
        return ids
    end,
    class=function(name) return ships[name] end,
    unit=function(id) return units[id] end,
    units=function(q) assert(q.category=="ship" and q.held=="engine") return pool end,
    seen=function(q) assert(q.enemy and q.category=="citizen") return {27,28,29} end,
    tile=function(x,y) return {sea=y<0 and 3 or 1, terrain=1, visible=visible} end,
    shore=function() return 20,10 end,
    can_hurt=function(name) return name=="heavy" end,
    damage=function(_,target) return target=="tower" and 40 or 100 end,
    take=function(ids) for _,id in ipairs(ids) do assert(units[id].player==1) end end,
    attack=function(ids,target)
        if target==20 and not units[target] then return "refused" end
        for _,id in ipairs(ids) do
            assert(not attacks[id], "ship given conflicting orders")
            attacks[id], units[id].target = target, target
        end
        return "ok"
    end,
    move=function(ids,x,y,opts)
        assert(opts.forced and (opts.formation or #ids==1))
        moves[#moves+1]={n=#ids,x=x,y=y}
        for _,id in ipairs(ids) do units[id].action="move" end
        return "ok"
    end,
    stop=function(ids) stopped=#ids end,
    release=function(ids) release=#ids end,
}

local function start()
    view, memory = {time=30000}, {army={}}
    group = G.create(memory.army,{role="army", task="attack", manual=true})
    other = G.create(memory.army,{role="army", task="attack", manual=true})
    c = {t=0}
    group.crossing, other.crossing = c, {t=view.time}
    shore = {blocker={id=20, x=20, y=10, sea=1, type="tower"}, site_x=20, site_y=9}
    c.fire = shore
    units, pool, attacks, moves, stopped, release, visible = {}, {1,2,3,4,5,6}, {}, {}, nil, nil, true
    for id=1,8 do
        units[id]={id=id, type="heavy", x=8, y=10, hp=1200, player=1, range=800}
    end
    units[3].type, units[4].y, units[5].player, units[6].inside = "transport", -9, 2, 31
    local fleet = G.create(memory.army,{role="army"})
    fleet.sea, fleet.units, fleet.wonder_id=true,{7},93
    local aid = G.create(memory.army,{role="army"})
    aid.sea, aid.units, aid.mission=true,{8},3
    units[20]={id=20, type="tower", x=20, y=10, hp=1750, hp_max=1750, range=500}
    for id=27,29 do
        units[id]={id=id, type="citizen", x=20, y=10, hp=100, action="repair", target=20}
    end
    units[27].action, units[28].target = "busy", 21
end

local function step(ms)
    view.time, attacks = view.time + (ms or 3000), {}
    return B.bombard(view,memory,group,shore)
end

start()
assert(step() and #moves==0 and attacks[1]==20 and attacks[2]==20)
local wing=G.get(memory.army,memory.army.shore_guns)
assert(#wing.units==2 and wing.manual)
assert(not B.bombard(view,memory,other,shore))
units[1].x, units[2].x, units[20].hp = 12, 12, 1500
assert(step() and attacks[1]==29 and units[2].target==20)
assert(step() and not next(attacks))
units[29].action, units[1].action="busy","move"
assert(step() and attacks[1]==20)
units[29].action, units[29].x="repair",21
assert(step() and not next(attacks))
B.release(memory)
assert(not release)
group.crossing=nil
B.release(memory)
assert(stopped==2 and release==2 and not memory.army.shore_guns and not G.get(memory.army,wing.id))

-- A lost sighting can be approached, but visible empty ground cannot.
start()
units[20], visible=nil,false
assert(step() and #moves==1 and moves[1].n==2)
assert(step() and #moves==1)
units[21]={id=21, type="tower", hp=1750, hp_max=1750, range=500}
shore.blocker.id, visible=21,true
assert(step() and attacks[1]==21 and attacks[2]==21)
start()
units[20]=nil
assert(not step() and #moves==0)

-- A last shot can remove the tower just before the coast list
-- updates. Give the beach planner one review, including the case
-- where the next tower, rather than empty ground, comes into view.
local function last_shot()
    start()
    assert(step())
    units[20], units[1].target, units[2].target = nil, nil, nil
    assert(step() and not next(attacks) and #moves==0)
end
last_shot()
assert(not step() and #moves==0)
last_shot()
units[21]={id=21, type="tower", hp=1750, hp_max=1750, range=500}
shore.blocker.id=21
assert(step() and attacks[1]==21 and attacks[2]==21)

-- Insufficient damage, a different sea and military aid never start a sortie.
start()
units[1].hp, units[2].hp, units[1].range, units[2].range=100,100,400,400
assert(not step() and not memory.army.shore_guns)
start()
group.mission=3
assert(not step() and not memory.army.shore_guns)

-- Avoid the group's automatic assembly move. Only the ships that
-- have yet to reach the selected water should receive a move order.
start()
units[2].x=1
assert(step() and #moves==1 and moves[1].n==1 and not next(attacks))
assert(math.type(G.get(memory.army,memory.army.shore_guns).distance)=="integer")
assert(not step(101000) and not next(attacks))
start()
units[2].x=1
assert(step())
units[2].x=9
assert(step() and attacks[1]==20 and attacks[2]==20)

-- Record the actual loss. A remembered attacker on its own is
-- insufficient. Move only the ship that just crossed half health.
start()
assert(step())
local lead=units[1]
lead.attacker, lead.hp_max, lead.hp, lead.x=20,1200,610,14
assert(step() and #moves==0)
lead.hp, units[20].hp, units[2].x=600,1500,13
assert(step() and #moves==1 and moves[1].n==1 and moves[1].x==13)
assert(not attacks[1] and units[2].target==20)
units[29].action="busy"
lead.target=nil
assert(step() and not attacks[1])
lead.action=nil
assert(step() and attacks[1]==20)
assert(step() and #moves==1)
lead.hp, lead.attacker=550,21
assert(step() and #moves==1)
lead.hp, lead.attacker, lead.range=520,20,500
assert(step() and #moves==1)
lead.hp, lead.range, units[20].hp=490,800,300
assert(step() and #moves==1)

-- A long voyage with real progress may continue. Stopping short
-- of the meeting point cannot keep the column waiting indefinitely.
start()
units[2].x=1
assert(step())
units[2].x=2
assert(step(101000) and not next(attacks))
assert(not step(36000) and not next(attacks))

-- Two ships out of three can start after a long wait. A single
-- vessel still cannot make that decision on behalf of the rest.
start()
units[4].y, units[4].x, units[20].hp=10,1,2100
assert(step() and not next(attacks))
assert(step(101000) and attacks[1]==20 and attacks[2]==20)

-- Seeing the same damage after a repair must not buy more time.
start()
assert(B.deadline(c,300000)==300000 and step())
assert(B.deadline(c,300000)==333000)
units[20].hp=1100
assert(step(280000) and B.deadline(c,300000)==373000)
units[20].hp=1300
assert(step() and B.deadline(c,300000)==373000)
units[20].hp=1200
assert(step() and B.deadline(c,300000)==373000)
units[20].hp=1000
assert(step(300000) and B.deadline(c,300000)==633000)
print("Shore bombardment passed")
