-- Drive a real group home, then see how many troops the next raid can take.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local G = require("lib.groups")
local ERA = require("lib.era")
package.loaded["classic_lua.army"] = A
local S = require("classic_lua.strategy")
local raid, update = S.raid, S.regroup
local view = {time=3000000, epoch=2, era=ERA.copper, town_x=5, town_y=5, claim_range=16,
    enemies={{player=2, town_x=65, town_y=64}}, threat_strength=0, army_strength=500}
local records, moves, stops, releases = {}, {}, 0, 0
local function spawn(id)
    records[id] = {id=id, type="inf03_maceman", category="soldier", player=1, hp=50, attack=12, x=45, y=45}
    return records[id]
end
ai = {
    time=function() return view.time end, me=function() return 1 end,
    unit=function(id) return records[id] end,
    units=function() return {} end, seen=function() return {} end,
    class=function(name)
        local types={inf02_sampson=20, siege04_ram=20, siege06_heavy_ram=20, gun_siege04_catapult=20,
                     gun_siege06_trebuchet=20, artillery=16}
        return {ai_kind=types[name] or 1}
    end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1]=k end
        table.sort(keys)
        return keys
    end,
    get=function(ids, fields)
        local out={}
        for _, name in ipairs(fields) do
            out[name]={}
            for i,id in ipairs(ids) do out[name][i]=records[id][name] end
        end
        return out
    end,
    take=function() end,
    release=function(ids) releases=releases+#ids end,
    stop=function(ids) stops=stops+#ids end,
    move=function(ids,x,y,opts) moves[#moves+1]={n=#ids,x=x,y=y,forced=opts and opts.forced} end,
    used=function() return 0,1000 end, reach=function() return true end, memory=function() return {} end,
}
local function mission(n)
    local a={hits={},damage={},deaths={},spots_t=view.time}
    local g=G.create(a,{role="army",task="attack",x=66,y=77})
    g.mission,g.phase,g.cx,g.cy,g.enemy,g.slots=2,"task",45,45,2,{}
    for i=1,n do spawn(i) g.units[i]=i end
    return {army=a,me=1,t={personality={}}},a,g
end
local mem,a,g=mission(12)
local function hit() return A.tower_shot(view,mem,g) end
assert(not hit())
local attacker=spawn(99)
attacker.player,attacker.armed=2,true
local events={{kind="attacked",unit=1,attacker=99,damage=20}}
A.on_events(view,mem,events)
assert(not hit())
attacker.category="building"
A.on_events(view,mem,events)
assert(hit()==1)
local settings=mem.t
mem.t=nil
assert(not hit())
mem.t=settings
local town_x=view.town_x
view.town_x=-1
assert(not hit())
view.town_x=town_x
for _, field in ipairs({"deathmatch","island","planets"}) do
    mem.t[field]=true
    assert(not hit())
    mem.t[field]=nil
end
for _, field in ipairs({"air","sea","spaceship","crossing"}) do
    g[field]=true
    assert(not hit())
    g[field]=nil
end
for _, era in ipairs({ERA.stone,ERA.copper,ERA.bronze,ERA.industrial,ERA.atomic_ww1}) do
    view.era=era
    assert((hit()~=nil)==(era>=ERA.copper and era<=ERA.industrial))
end
view.era=ERA.bronze
view.guard_hits={[88]=99}
assert(not hit())
view.guard_hits={[1]=99}
g.cx,g.cy=17,5
assert(not hit())
g.cx,g.cy=45,45
for _, field in ipairs({"mission","phase","task"}) do
    local before=g[field]
    g[field]=nil
    assert(not hit())
    g[field]=before
end
for _,support in ipairs({"inf02_sampson","siege04_ram","siege06_heavy_ram",
                        "gun_siege04_catapult","gun_siege06_trebuchet","artillery"}) do
    records[12].type=support
    assert(not hit())
    records[12].inside=51
    assert(hit()==1)
    records[12].inside,records[12].player=nil,2
    assert(hit()==1)
    records[12].player=1
end
spawn(12)
update(view,mem)
assert(g.phase=="recover" and g.task=="retreat" and g.x==5 and g.y==5)
G.step(view,a)
assert(#moves==1 and moves[1].forced and moves[1].n==12 and moves[1].x<45)
view.time=view.time+180000
update(view,mem)
G.step(view,a)
assert(moves[2].forced and moves[2].x==5 and moves[2].y==5)
for i=1,12 do records[i].x,records[i].y=6,7 end
G.step(view,a)
assert(g.task=="defend")
update(view,mem)
assert(releases==12 and stops==12 and not a.groups[g.id] and a.cover_n==12)
local until_ms=a.cover_until
assert(until_ms==view.time+600000)
local function sent(n, time, carried)
    view.time=time
    local m,ar,pool=mission(n)
    pool.role,pool.task,pool.state="pool","defend","arrived"
    if carried then records[n].inside=999 end
    ar.cover_n,ar.cover_until=a.cover_n,until_ms
    raid(view,m)
    local party=G.role(ar,"raid")
    return party and #party.units or 0
end
assert(sent(25,until_ms-1)==0)
assert(sent(26,until_ms-1,true)==0)
assert(sent(26,until_ms-1)==14)
assert(sent(52,until_ms-1)==40)
assert(sent(16,until_ms)==14)
-- Preserve at least the ordinary two defenders even if only one returned.
a.cover_n=1
assert(sent(16,until_ms-1)==14)
mem,a,g=mission(17)
assert(not hit())
-- A large escort must have been firing on a tower for this
-- objective, lost its final breach weapon and been hit itself.
local line = {task=g.task, gx=g.x, gy=g.y, gun=54, id=99, wall=false, firing=view.time}
g.line = line
assert(hit()==1)
view.guard_hits = {[18]=99}
assert(not hit())
view.guard_hits = {[1]=89}
assert(hit()==1) -- the second tower is still firing
for _, field in ipairs({"task","gx","gy","firing","id","gun"}) do
    local before=line[field]
    line[field]=nil
    assert(not hit(), field)
    line[field]=before
end
line.wall=true
assert(not hit())
line.wall=false
line.firing=view.time-25001
assert(not hit())
line.firing=view.time-25000
assert(hit()==1)
for _, name in ipairs({"gun_siege04_catapult", "inf02_sampson", "siege04_ram", "artillery"}) do
    records[17].type=name
    assert(not hit())
end
spawn(17)
g.line=nil
view.guard_hits = {[1]=99}
g.units[17]=nil
assert(hit()==1)
update(view,mem)
view.time=view.time+299999
update(view,mem)
assert(a.groups[g.id] and g.task=="retreat" and not a.cover_until)
view.time=view.time+1
update(view,mem)
assert(not a.groups[g.id] and releases==28 and stops==12 and not a.cover_until)
-- Dispatch recalls a departing attack while the alarm is active.
-- Keep the returned guard intact until clear or the original deadline.
view.guard_hits = nil
local function recalled(n)
    local m, ar, party = mission(n)
    m.town_x, m.town_y = view.town_x, view.town_y
    m.dispatch = {time=view.time,alert=view.time+600000}
    party.cx, party.cy = 17, 5
    A.review_dispatch(view, m, ar)
    assert(party.phase=="recover" and party.task=="retreat")
    for i=1,n do records[i].x,records[i].y=6,7 end
    G.step(view,ar)
    assert(party.task=="defend")
    return m, ar, party
end
local before = stops
mem,a,g=recalled(11)
update(view,mem)
assert(not a.groups[g.id] and stops==before+11 and a.cover_n==11)
before = stops
mem,a,g=recalled(12)
local arrived = view.time
for i=1,3 do
    view.time = arrived + i*1026
    update(view,mem)
    assert(a.groups[g.id]==g and #g.units==12 and g.task=="defend" and not a.cover_until)
    assert(g.stand_logged and stops==before)
end
mem.dispatch.alert = nil
update(view,mem)
assert(not a.groups[g.id] and stops==before+12 and a.cover_n==12)
assert(a.cover_until==view.time+600000)
before = stops
mem,a,g=recalled(28)
view.time=view.time+299999
update(view,mem)
assert(a.groups[g.id] and stops==before)
view.time=view.time+1
update(view,mem)
assert(not a.groups[g.id] and a.cover_n==28 and stops==before+28)
print("Classic return, home alarm and replacement guard checks passed")
