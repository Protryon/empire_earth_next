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
local plan = find(find(A.attack_player, "create_group"), "plan_battery")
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
        if require("lib.tactics").SIEGE[name] then guns=guns+1 end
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
local ERA, T = require("lib.era"), require("classic_lua.tune")
local quick, long = T.bombard_partner[ERA.imperial], T.BOMBARD
v.epoch, v.era = 7, ERA.imperial
seen = {{type="b_guard_tower_imperial"}}
add(quick, 39, 20, "land", 6)
add(long, 31, 16, "land", 7)
local function expect(names, held)
    local guns, slots = choose(24 - #held, {}, held)
    assert(guns == #names)
    for i, expected in ipairs(names) do assert(slots[#slots-i+1] == expected) end
end
expect({quick, long, quick, long}, {})
expect({long, quick, long}, {{type=quick}})
expect({quick, quick, long}, {{type=long}})
expect({quick, quick}, {{type=long}, {type=long}})
tech[long].producible = false
expect({quick, quick, quick, quick}, {})
tech[long].producible, tech[quick].obsolete = true, true
expect({long, long, long, long}, {})
v.epoch, v.era = 8, ERA.industrial
quick = T.bombard_partner[ERA.industrial]
add(quick, 39, 20, "land", 8)
expect({quick, long, quick, long}, {})
-- A mixed column includes the specialist infantry. Their slots are
-- already committed, so replace only excess guns with escorts.
v.epoch, v.era = 10, ERA.atomic_ww2
local fire, how, tank = "inf11_flame_thrower", "gun_siege10_howitzer_cannon", "tank11_sherman"
add(fire, 14, 3, "land", 10)
add(how, 39, 20, "land", 9)
add(tank, 15, 5, "land", 10)
data[fire].category = "soldier"
local first = {fire, fire, fire, fire, tank, tank, tank}
for i=8,15 do first[i] = how end
n, list = choose(15, first)
assert(n == 3)
for i=1,4 do assert(list[i] == fire) end
n, list = choose(12, {tank, tank, fire, how, how, how, how, how, how, how, how, how})
assert(n == 2 and list[3] == fire)
local four = {{type=fire}, {type=fire}, {type=fire}, {type=fire}}
n, list = choose(8, {how, how, how, how, how}, four)
assert(n == 2)
local at = "inf11_bazooka_infantry"
add(at, 14, 1, "land", 10)
data[at].category = "soldier"
n, list = choose(12, {at, how, how, how, how})
assert(n == 2 and list[1] == at)
-- Neither a citizen nor an unarmed specialist fills an escort slot.
data[fire].category = "citizen"
assert(choose(8, {how, how, how, how, how}, four) == 5)
data[fire].category, data[fire].attack = "soldier", 0
assert(choose(8, {how, how, how, how, how}, four) == 5)
print("Classic battery formation checks passed")
