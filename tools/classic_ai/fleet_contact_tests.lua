-- Exercise the same functions as the two-second fleet pass.
package.path = "data/ai/?.lua;" .. package.path
local Sea = require("classic_lua.sea")
local function up(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, "missing " .. name)
        if key == name then return value end
    end
end
local step = up(Sea.move, "fleet_step")
local fire, refuge, engage = up(step, "return_fire"), up(step, "refuge"), up(step, "engage")
local lead = {id=1, type="escort", x=30, y=40, range=400}
local fleet = {lead}
local records = {
    [2]={id=2, type="galley", category="ship", attack=20, hp=200, range=500, x=35, y=40},
    [3]={id=3, type="galley", category="ship", attack=20, hp=40, range=500, x=35, y=40},
    [4]={id=4, type="battery", category="building", x=42, y=40},
    [5]={id=5, type="galley", category="ship", attack=20, hp=40, range=500, x=38, y=40},
    [6]={id=6, x=28, y=36}, [7]={id=7, x=15, y=40}, [8]={id=8, x=19, y=40},
}
local guns, orders, result = {}, 0, "ok"
ai = {}
function ai.unit(id) return records[id] end
function ai.can_hurt() return true end
function ai.memory(q) assert(q.buildings and q.armed and q.enemy) return guns end
function ai.class(name) assert(name=="battery") return {range=500} end
function ai.units(query) assert(query.type == "b_dock" and query.built) return {6,7,8} end
function ai.tile(x,y)
    if y == 40 then return {sea=3, terrain=1} end
    return {sea=0, terrain=4}
end
function ai.shore(x,y,opts)
    assert(opts.sea==3)
    if x == 28 then return end
    return x, y-1
end
function ai.attack(ids, target)
    assert(#ids == 1 and ids[1] == 1 and target == 2)
    orders = orders + 1
    return result
end

assert(fire(fleet, {2,3}, 30,40).id == 3)
assert(fire(fleet, {2,3}, 30,40, 2).id == 2)
assert(not fire(fleet, {5}, 30,40))
assert(not fire(fleet, {2,4}, 30,40))
guns = {records[4]}
assert(not fire(fleet, {2,3}, 30,40), "do not follow into a remembered gun")
local x, y = refuge(lead)
assert(x == 19 and y == 40, "choose the nearest dock on this sea and its water tile")
local f = {mode="home", aims={}}
result = "failed"
assert(not engage(f, {1}, records[2], 3000, "guard") and not f.aim and not f.aims[2])
result = "ok"
assert(engage(f, {1}, records[2], 5000, "guard") and f.aims[2] and f.mode=="guard")
assert(engage(f, {1}, records[2], 7000) and orders == 2, "keep firing")
assert(engage(f, {1}, records[2], 13000) and orders == 3)
print("Classic naval return fire and refuge checks passed")
