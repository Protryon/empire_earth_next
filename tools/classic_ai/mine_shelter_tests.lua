-- A shell killed one member of a six-worker quarry. Only members
-- still mining this deposit can follow the return order.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local M = require("classic_lua.militia")
local R = require("classic_lua.resource")

local now = 5033159
local people, jobs, towers, memory, moves, notes, status
local function worker(id)
    return {id=id, category="citizen", type="citizen", held="lua", player=1,
            x=40,y=59, action="gather", target=182}
end

local function guard(id,x,y)
    return {id=id, type="b_guard_tower_copper", attack=30, x=x, y=y, built=true}
end

local function setup(kind)
    now = now+1026
    R.begin_step({time=now})
    memory = {me=1, t={personality={militia=true}}, cp={era=ERA.bronze},
              dispatch={time=now,logs={}}, town_x=42, town_y=76}
    local rm = R.state(memory)
    people, jobs, towers, moves, notes, status = {}, {}, {70,71,72,74,73}, {}, {}, "ok"
    for i=1,8 do
        people[i] = worker(i)
        jobs[i] = 182
    end
    jobs[9] = 182
    rm.mine_orders = jobs
    people[1].inside = 25
    people[2].action = "build"
    people[3].held = "engine"
    people[4].target, jobs[4] = 183,183
    -- Only the two far towers are outside the gun's range and
    -- reserve of a tile. At equal distance prefer the lower ID.
    people[70] = guard(70,43,57)
    people[71] = guard(71,42,59)
    people[72] = guard(72,39,65)
    people[72].type = "b_aa13_missile_tower"
    people[73] = guard(73,39,69)
    people[74] = guard(74,49,59)
    people[81] = {id=81, player=2, type="gun_siege04_catapult", category="soldier",
                  x=42,y=51,range=700}
    people[182] = {id=182,kind=kind or "stone",x=39,y=59}
end

local original = print
local function event()
    print = function(msg) notes[#notes+1] = msg end
    M.on_events(memory,{{kind="died",type="citizen",unit=9,killer=81,x=40,y=58}},now)
    print = original
    assert(not jobs[9])
end

ai = {
    class = function(name) return {ai_kind=name=="gun_siege04_catapult" and 0x14 or 0} end,
    unit = function(id) return people[id] end,
    units = function(q)
        if q.category=="citizen" then return {1,2,3,4,5,6,7,8} end
        assert(q.category=="building" and q.built)
        return towers
    end,
    gatherers = function()
        local by_id = {}
        for id,target in pairs(jobs) do by_id[id] = target end
        return {[182]=8,[183]=1}, by_id
    end,
    reach = function(x,y) return y~=60 end,
    move = function(ids,x,y,options)
        assert(options.forced)
        moves[#moves+1] = {crew=table.concat(ids,","),x=x,y=y}
        if status=="partial" then return "ok",nil,1 end
        return status,nil,status=="ok" and #ids or 0
    end,
}
R.travel_clear = function(m,u,site,kind,inspect)
    assert(m==memory and kind=="return" and inspect)
    return u.id~=7 and site.x~=memory.blocked
end

for _,kind in ipairs({"iron","gold","stone"}) do
    setup(kind)
    assert(R.gatherers(182)==8)
    event()
    local a = moves[1]
    assert(#moves==1 and a.crew=="5,6,8" and a.x==39 and a.y==69)
    assert(not jobs[5] and not jobs[6] and not jobs[8] and jobs[7]==182)
    assert(jobs[1] and jobs[2] and jobs[3] and jobs[4]==183)
    assert(R.gatherers(182)==5)
    assert(notes[#notes]:find("mine.pull site=182 kind="..kind.." at=39,59 gun=81 tower=73 to=39,69 ids=5,6,8",1,true))
end
setup()
memory.blocked=39
event()
assert(#moves==1 and moves[1].x==49)
setup()
people[8].y=60
event()
assert(#moves==1 and moves[1].crew=="5,6" and jobs[8]==182)
for _,reply in ipairs({"failed","partial"}) do
    setup()
    status=reply
    event()
    assert(#moves==1 and jobs[5] and jobs[6] and jobs[8])
    for _,m in ipairs(notes) do assert(not m:find("mine.pull",1,true)) end
end
for _,change in ipairs({
    function() people[81] = nil end,
    function() people[81].type = "archer" end,
    function() people[81].range = 200 end,
    function() people[81].range = 2400 end,
    function() memory.allies={[2]=true} end,
    function() memory.t.deathmatch=true end,
    function() memory.cp.era=ERA.stone end,
    function() people[182].y=75 end,
    function() jobs[9]=nil end,
    function() towers={70,71,72} end,
    function() people[5].y=60 people[6].y=60 end,
    function() people[73].attack=0 people[74].attack=0 end,
    function() people[6].action="repair" people[8].target=170 end,
}) do
    setup()
    change()
    event()
    assert(#moves==0)
end
print("Classic mine crew shelter ok")
