-- Exercise the actual functions installed by overnight/prepare.sh.
local function trial(dir, first, name, env)
    local f = assert(io.open(dir .. "/classic_lua/army.lua"))
    local text = f:read("*a")
    f:close()
    local i = assert(text:find(first, 1, true))
    local j = assert(text:find("local function " .. name .. "(", i, true))
    local _, k = assert(text:find("\nend\n", j, true))
    env.print = env.print or function() end
    env.army = function(m) return m.army end
    return assert(load(text:sub(i,k) .. "return " .. name, name, "t", setmetatable(env, {__index=_G})))()
end

local function list(n)
    local ids = {}
    for i=1,n do ids[i] = i end
    return ids
end

local view = {time=1500000, epoch=1, town_x=4, town_y=8, threat_strength=0,
              enemies={{town_x=60, town_y=40, player=2}}}
local spot = {40, 30}
local G = {
    role = function(a, role) return a[role] end,
    raid_place = function(_, _, player, _, _, from)
        assert(player==2 and from[1]==4 and from[2]==8)
        return table.unpack(spot)
    end,
    create = function(a, g) a.raid = g return g end,
    add = function(a, g, ids) g.units = ids end,
}
local raid = trial(assert(arg[1]), "M.RAID = {", "raid_step", {
    G=G, M={}, d2=function() return 100 end,
    ai={keys=function(t) return t[1] and {1} or {} end, reach=function() return true end},
})
local function send(n, state, hit)
    local a = {spots_t=view.time, pool={state=state or "arrived", units=list(n)}, hits={}}
    if hit then a.hits[1] = {t=view.time-hit} end
    raid(view,{army=a})
    return a.raid
end
assert(not send(7))
local small=assert(send(8))
assert(#small.units==4 and small.x==40 and small.y==30 and small.target==2)
assert(#send(11).units==5 and #send(15).units==6)
assert(not send(8,"moving"))
assert(not send(8,nil,45000) and send(8,nil,45001))
view.threat_strength=1
assert(not send(8))
view.threat_strength=0
view.epoch=0
assert(not send(8))
view.epoch=1
spot={}
assert(not send(8))
spot={60,40}
assert(not send(8), "the enemy town fallback is too risky for a small party")
local large=assert(send(16))
assert(#large.units==14 and large.x==-1 and large.y==-1, "regular raid changed")

-- The production opening can use a remembered worker spot before the
-- enemy town is known. Keep the legacy trial above separate.
local production = trial("data/ai", "M.RAID = {", "raid_step", {
    Metal={prepare=function() end, plan=function() end},
    G=G, M={}, d2=function() return 100 end, ai={reach=function() return true end},
})
local function party(n, state, opening, evacuation)
    local a = {spots_t=view.time, pool={state=state or "arrived", units=list(n)}}
    production(view, {army=a, t={}, spears=opening and {} or nil, militia=evacuation and {home_evacuation=evacuation}})
    return a.raid
end
assert(not party(10, nil, true), "don't send seven straight at the town")
spot = {40, 30}
view.enemies[1].town_x, view.enemies[1].town_y = -1, -1
assert(not party(10, nil, false) and not party(9, nil, true) and not party(10, "moving", true))
local first = assert(party(10, nil, true))
assert(#first.units == 7 and first.x == 40 and first.y == 30 and first.same_land)
view.threat_strength = 1
assert(not party(10, nil, true))
view.threat_strength, view.epoch = 0, 2
assert(not party(10, nil, true))

-- A large raid uses the usual town fallback. The pool may still
-- be returning from an earlier raid when a stronger enemy arrives.
view.enemies[1].town_x, view.enemies[1].town_y = 55, 48
view.army_strength, view.threat_strength = 16000, 40000
assert(not party(19, "moving", true), "keep the returning force available")
view.threat_strength = 16000
assert(not party(19, nil, true), "hold at equal strength")
view.threat_strength = 1000
assert(#assert(party(19, nil, true)).units == 17, "a lone visitor should not stop a raid")
view.threat_strength = 0
assert(#assert(party(19, nil, true)).units == 17, "resume as soon as the danger passes")

-- A large home raid can have left the town radius between checks.
assert(not party(33, "moving", true, view.time - 36000), "cover the workers on their way home")
assert(not party(33, nil, false, view.time - 59999))
assert(#assert(party(33, nil, true, view.time - 60000)).units == 31, "resume after one raid interval")
G.MOVE_MS = 1000
local returning = {id=15, task="retreat", units=list(12)}
production(view, {army={spots_t=view.time, raid=returning}, t={}, militia={home_evacuation=view.time}})
assert(returning.escape_t == view.time, "keep handling the retreat of a party already in the field")

-- The opening land order can be the last one a group receives.
-- Exercise the trace limit with the widest possible unit IDs.
local lines = {}
local update = trial("data/ai", "local function update_groups(", "update_groups", {
    G={all=function(groups) return groups end},
    R={unit=function() end},
    rally_point=function() return 1, 2 end,
    assign_task=function(_, _, g) g.task = g.mission == 2 and "attack" or "defend" end,
    print=function(line)
        assert(#line <= 400)
        lines[#lines + 1] = assert(line:match("^classic_lua army%.roster id=7 lost=11 at=90,70 units=([%d,]+)$"))
    end,
})
local members = {}
for i = 1, 49 do members[i] = 4294967295 - i end
local function gathering(goal, navy)
    return {id=7, role="army", phase="gather", mission=goal, units=members, lost=11, x=90, y=70, sea=navy}
end
update(view, {army={gathering(1), gathering(2, true)}})
assert(#lines == 0)
update(view, {army={gathering(2)}})
assert(#lines == 3 and table.concat(lines, ",") == table.concat(members, ","))

local killed, citizens
local kill = trial(assert(arg[2]), "local function kill_for_military(", "kill_for_military", {
    KILL_MS=1000, C={citizen=1, female_citizen=2}, U={state=function(m) return m end},
    ai={
        units=function(q) return q.category=="citizen" and list(citizens) or {} end,
        get=function(ids)
            local cols={action={},inside={}}
            for i in ipairs(ids) do cols.action[i]="idle" end
            return cols
        end,
        delete=function(ids) killed=#ids end,
    },
})
local function deletions(epoch, population, count, requested)
    killed, citizens = 0, count
    kill({epoch=epoch,time=1000,population=population,population_cap=100},
         {army={},waiting={requested},t={behavior={citizen_percentage_k=500}}})
    return killed
end
assert(deletions(2,90,51,2)==3, "keep the existing opening")
assert(deletions(3,100,50,3)==0, "requests are not workers")
assert(deletions(3,100,51,3)==1)
assert(deletions(3,95,62,0)==0)
assert(deletions(3,98,62,0)==3)
assert(deletions(3,100,62,0)==5)
print("small raid and worker room checks passed")
