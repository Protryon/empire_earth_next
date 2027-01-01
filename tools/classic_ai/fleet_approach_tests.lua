-- A distant gun can reach the water even when the last gathering
-- location is clear. Use the real idle fleet and landing fire checks.
package.path = "data/ai/?.lua;" .. package.path
local S = require("classic_lua.sea")
local function inner(fn, name)
    for i = 1, math.huge do
        local k, v = debug.getupvalue(fn, i)
        assert(k, "missing " .. name)
        if k == name then return v end
    end
end
local hunt = inner(inner(S.move, "fleet_step"), "hunt_target")
local dock = {id=12, type="b_dock", x=48, y=50}
local far = {id=13, type="b_dock", x=5, y=20}
local tower = {id=14, type="tower", x=60, y=50}
local docks, guns = {dock,far}, {tower}
local f = {}
local m = {army={gspots={}}}
local function next_target(ship)
    return hunt(m, f, 40, 50, 90000, ship or "frigate")
end
ai = {}
function ai.memory(q)
    if q.type == "b_dock" then return docks end
    if q.near then
        assert(q.near[1] == 44)  -- the gatherer on land is out of range
        return {}
    end
    assert(q.buildings and q.armed and q.enemy)
    return guns
end
function ai.tile(x,y)
    if x == 44 then return {continent=1, sea=0} end
    return {continent=0, sea=3}
end
function ai.shore(x,y,opts)
    assert(x==44 and opts.sea==3 and opts.max==4)
    return 48,50
end
function ai.class(name) assert(name=="tower") return {attack=48, range=900} end
function ai.can_hurt(_, ship) return ship == "frigate" end
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end

assert(next_target().id == far.id)
assert(next_target("immune").id == dock.id)
tower.x = 61
assert(next_target().id == dock.id)
tower.x = 60
docks = {dock}
assert(not next_target())
m.army.gspots[2] = {{x=44,y=50,t=80000}}
assert(not next_target(), "check the water beside a land sighting")
guns = {}
assert(next_target().why == "spot")
f.avoid = {{x=48,y=50,t=89000}}
assert(not next_target())
print("Fleet approach checks passed")
