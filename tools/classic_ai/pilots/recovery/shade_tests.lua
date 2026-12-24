-- Run with the candidate groups.lua and the name of the rule.
package.path = "data/ai/?.lua;" .. package.path
local G = dofile(assert(arg[1]))
local narrow = assert(arg[2]) == "breaker"
local kinds = arg[2] == "coverkind"
local function get(fn, name)
    for i = 1, math.huge do
        local n, v = debug.getupvalue(fn, i)
        assert(n, name)
        if n == name then return v end
    end
end
local step = get(G.step, "group_step")
local candidates = get(step, "candidates")
local foe = {id=3, player=1, category="citizen", x=42, y=41, type="citizen"}
local tower = {id=4, player=1, category="building", armed=true, x=44, y=41, type="b_tower"}
local other = {id=5, player=1, category="building", armed=true, x=46, y=41, type="b_tower"}
local own = {id=2, player=2, category="soldier", x=40, y=41, type="inf", hp=80, attack=9, range=300}
local seen, known, aim, stopped
local classes = {
    b_tower={range=500,attack=32},
    inf={ai_kind=1},
    inf02_sampson={ai_kind=20},
    siege04_ram={ai_kind=20},
    gun_siege04_catapult={ai_kind=20},
    gun_siege06_trebuchet={ai_kind=20},
    siege06_heavy_ram={ai_kind=20},
    gun_artillery08_bombard={ai_kind=16},
    gun_cannon07_culverin_cannon={ai_kind=10},
}
local function group()
    return {id=9, task="attack", role="army", target=1, x=54, y=41, home_x=10, home_y=10, units={2},
            state="moving", state_t=0, way_t=0, radius=12, aims={}}
end
ai = {
    me=function() return 2 end,
    time=function() return 15000 end,
    seen=function() return seen end,
    memory=function() return known end,
    class=function(t) return classes[t] end,
    unit=function(id) return ({[2]=own,[3]=foe,[4]=tower,[5]=other})[id] end,
    keys=function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    stop=function(ids) assert(ids[1] == 2) stopped = true end,
    attack=function(ids, target) assert(ids[1] == 2) aim = target end,
}
local function check(g, full_post, target)
    aim, stopped = nil, nil
    step(g, {time=15000,town_x=10,town_y=10}, {}, full_post)
    assert(g.aims[2] == target and aim == target)
end
seen, known = {3,4}, {tower}
check(group(), true, 4)
check(group(), false, 3)
local g = group()
g.sea = true
check(g, true, 3)
g = group()
g.role = "pool"
check(g, true, 3)
g = group()
g.task = "defend"
check(g, true, 3)
-- All of these appear to the script as soldiers. The original
-- overlay checked a category and spelling absent from these records.
for _, t in ipairs({"inf02_sampson", "siege04_ram", "gun_siege04_catapult",
                    "gun_siege06_trebuchet", "siege06_heavy_ram", "gun_artillery08_bombard"}) do
    own.type = t
    check(group(), true, kinds and 3 or 4)
end
own.type = "unknown"
check(group(), true, 4)
own.type = "gun_cannon07_culverin_cannon"
check(group(), true, 4)
own.type = "inf"
foe.category = "soldier"
check(group(), true, 3)
foe.category = "citizen"
foe.x = 37 -- outside reach plus one tile
check(group(), true, 3)
foe.x = 38
check(group(), true, 4)
g = group()
g.aims[2] = 3
own.action, own.target = "attack", 3
check(g, true, 4)
assert(stopped)
own.action, own.target = nil, nil
known = {tower,other}
check(group(), true, narrow and 3 or 4)
seen, known = {3}, {tower}
for _, kind in ipairs({"citizen","boat"}) do
    foe.category = kind
    local t = candidates(group(), 40, 41, 12, kinds and {own} or true)
    if narrow then
        assert(#t == 1 and not t.protected)
    else
        assert(#t == 0 and t.protected[3])
    end
    if kinds then
        local group_with_ram = {own, {id=6, category="soldier", type="siege04_ram"}}
        local allowed = candidates(group(), 40, 41, 12, group_with_ram)
        assert(#allowed == 1 and allowed[1].u.id == foe.id and not allowed.protected)
    end
end
known = {}
assert(#candidates(group(), 40, 41, 12, kinds and {own} or true) == 1)
print("Ordinary land attacks passed for " .. arg[2])
