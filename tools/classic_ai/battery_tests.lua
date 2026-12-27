-- The attack planner replaces slots in place, before requests and
-- upgrades. Keep held units and other domains intact.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local R, U = require("classic_lua.resource"), require("classic_lua.units")
local function find(fn, key)
    for i=1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, "no upvalue " .. key)
        if key == name then return value end
    end
end
local plan = find(find(find(A.step, "attack"), "create_group"), "plan_battery")
local CAT, TREB = "gun_siege04_catapult", "gun_siege06_trebuchet"
local data, tech, seen = {}, {}, {}
local v = {epoch=3, costs={}}
local function add(name, family, kind, domain, epoch)
    data[name] = {speed=2, attack=12, attack_unit=true, family=family, ai_kind=kind, domain=domain, epoch=epoch}
    tech[name] = {producible=true, epoch=epoch}
    v.costs[#v.costs+1] = {type=name, military=true}
end
add("horse", 15, 6, "land", 3)
add("sword", 13, 4, "land", 3)
add("pike", 40, 6, "land", 3)
add("ship", 13, 4, "sea", 3)
add("ram", 22, 20, "land", 3)
add(CAT, 39, 20, "land", 3)
R.class_of = function(name) return assert(data[name]) end
U.class_tech = function(_, name) return tech[name] end
ai = {
    keys = function(t)
        local s = {}
        for k in pairs(t) do s[#s+1] = k end
        table.sort(s)
        return s
    end,
    memory = function(q)
        assert(q.player == 2 and q.buildings)
        return seen
    end,
}
local function choose(n, slots, held)
    slots = slots or {}
    for i=#slots+1, n do slots[i] = "sword" end
    held = held or {}
    local before = {}
    for i, u in ipairs(held) do before[i] = u.type end
    plan(v, 2, {slots=slots, held=held})
    assert(#slots == n and #before == #held)
    for i, name in ipairs(before) do assert(held[i].type == name) end
    local guns = 0
    for _, name in ipairs(slots) do
        if name == CAT or name == TREB then guns=guns+1 end
    end
    return guns, slots
end

assert(choose(30) == 0)
seen = {{type="b_temple"}}
assert(choose(30) == 0)
for _, name in ipairs({"b_wall_bronze", "b_gate_bronze", "b_guard_tower_bronze"}) do
    seen = {{type=name}}
    assert(choose(11) == 0 and choose(12) == 2)
    assert(choose(24) == 4 and choose(30) == 5 and choose(60) == 6)
end
local n, list = choose(12, {"ship"})
assert(n == 0 and list[1] == "ship")
n, list = choose(13, {"ship"})
assert(n == 2 and list[1] == "ship")
n, list = choose(10, {}, {{type=CAT}, {type="horse"}})
assert(n == 1)
seen = {}
n, list = choose(12, {CAT, "ram", CAT, "ram"})
assert(n == 2 and list[1] == CAT and list[2] == "pike" and list[4] == "pike")
tech.pike.producible = false
n, list = choose(12, {CAT, "ram", CAT})
assert(n == 2 and list[2] == "sword")
tech[CAT].obsolete = true
assert(choose(12, {"ram"}) == 0)
v.epoch = 5
add(TREB, 39, 20, "land", 5)
n, list = choose(12, {CAT, "ram"})
assert(n == 2 and list[1] == TREB and list[2] == TREB)
-- Never shrink an attack if no replacement can be bought.
tech.sword.producible, tech.horse.producible = false, false
n, list = choose(12, {TREB, TREB, "ram"})
assert(n == 2 and list[3] == "ram")
-- A dedicated escort keeps its spear priority even when the normal
-- field recruit has moved on to gun infantry.
v.epoch, v.era = 6, require("lib.era").renaissance
add("inf07_arquebus", 12, 7, "land", 6)
tech.pike.producible = true
n, list = choose(12, {TREB, TREB, "ram"})
assert(n == 2 and list[3] == "pike")
print("Classic battery formation checks passed")
