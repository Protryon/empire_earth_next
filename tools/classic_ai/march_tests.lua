-- A fight on the way to a known building should not send the same
-- column back and forth between two different places.
package.path = "data/ai/?.lua;" .. package.path
local A = require("classic_lua.army")
local memory = {spears={},t={personality={demand_split=true}}}
local known = true
ai = {}
function ai.memory(q)
    assert(q.player==2 and q.buildings and q.limit==1 and q.near[3]==4)
    return known and {{id=25}} or {}
end
local function column()
    return {id=9,mission=2,enemy=2,task="attack",state="moving",x=82,y=63,cx=52,cy=63,units={3,7}}
end
local g = column()
local next_site = {x=20,y=14}
assert(not A.reversal(g, next_site))
g.last_x, g.last_y = g.x, g.y
assert(not A.reversal(g, next_site))
g.previous_x, g.previous_y = 20, 14
assert(A.reversal(g, next_site))
g.previous_x, g.previous_y = 22, 63
assert(not A.reversal(g, {x=22,y=63}), "equal distance")
g.previous_x = 23
assert(not A.reversal(g, {x=23,y=63}), "let a nearer objective win")
g.previous_x, g.previous_y = 20, 14
assert(not A.reversal(g, {x=20,y=15}))
g.last_x = 81
assert(not A.reversal(g, next_site))
assert(A.on_course(memory,g))
g.cx = 64
assert(A.on_course(memory,g))
g.cx = 59
assert(not A.on_course(memory,g), "walking backwards")
g.cx = 64
assert(not A.on_course(memory,g), "stalled")
g.x = 43
assert(A.on_course(memory,g), "a new route tracks its own progress")
g.cx = 45
assert(not A.on_course(memory,g), "arrival")
known = false
assert(not A.on_course(memory,column()))
known = true
for _, change in ipairs({
    {mission=0},{mission=1},{mission=3},{task="defend"},{state="arrived"},
    {state="fighting"},{sea=true},{air=true},{cover_landing=true},{wonder_id=35}
}) do
    local other = column()
    for k,v in pairs(change) do other[k] = v end
    assert(not A.on_course(memory,other))
end
memory.dispatch={time=1,alert=2}
assert(not A.on_course(memory,column()))
memory.dispatch={time=1,paused={{x=83,y=65,until_ms=2}}}
assert(not A.on_course(memory,column()))
memory.dispatch.time = 2
assert(A.on_course(memory,column()))
print("Classic march continuation checks passed")
