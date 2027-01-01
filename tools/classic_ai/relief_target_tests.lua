-- A relief force arriving during an attack on a production building.
package.path = "data/ai/?.lua;" .. package.path
local S = require("classic_lua.siege")
local G = require("lib.groups")
local tank, gun, marine = "tank12_leopard", "gun_siege04_catapult", "inf11_marine"
local aircraft, mech = "a_helicopterat13_spectre", "mech_furies"
local g = {id=22, task="attack", x=14, y=12, cx=10, cy=10, aims={}}
local view = {time=120000}
local function target(id, kind, name, x)
    return {kind=kind, u={id=id,type=name,x=x,y=10,attack=kind == "building" and 0 or 10}}
end
local site = target(10, "building", "b_barracks", 12)
local flier = target(11, "soldier", aircraft, 11)
local enemy = target(12, "soldier", tank, 14)
local explosive = target(13, "soldier", mech, 16)
local tower = target(14, "tower", "b_guard_tower_digital", 11)
local far = target(15, "soldier", marine, 17)
local recs = {}
for i, name in ipairs({marine, tank, marine, gun, marine, marine, "inf02_spearman"}) do
    recs[i] = {id=i, type=name, x=10, y=10, range=i == 7 and 80 or 600, attack=20}
    g.aims[i] = site.u.id
end
g.aims[3], g.aims[5] = enemy.u.id, tower.u.id
G.committed = {[6]=true}
ai = {
    can_hurt=function(a,b) return a == marine or b ~= aircraft end,
    damage=function(_,b) return b == aircraft and 35 or 100 end,
    attack=function() error("the ordinary group fight sends the order") end,
}

local function answer(...)
    local list = {...}
    S.escort(g, recs, {}, list, view)
    return list.shots or {}
end
local picked = answer(flier, enemy, site, tower)
assert(picked[1] == enemy and picked[2] == enemy)
assert(not picked[3] and not picked[4] and not picked[5] and not picked[6] and not picked[7])
assert(g.aims[1] == site.u.id and g.task == "attack")
picked = answer(flier, site)
assert(picked[1] == flier and not picked[2] and not picked[7])
assert(not next(answer(far, site)))
assert(not next(answer(site)))
assert(not next(answer(enemy, tower)))
local harmless = target(16, "soldier", "transport", 11)
harmless.u.attack = 0
assert(not next(answer(harmless, site)))

-- Intercept a self-destructing mech even while fighting another soldier.
picked = answer(flier, enemy, explosive, site, tower)
assert(picked[1] == explosive and picked[3] == explosive and not picked[4] and not picked[6])
assert(not picked[7])
g.aims[3] = explosive.u.id
assert(not answer(explosive)[3])
g.task = "raid"
assert(not next(answer(enemy, site)))
g.task = "defend"
assert(not next(answer(enemy, site)))
g.task = "push"
assert(answer(enemy, site)[1] == enemy)
local list = {enemy, site}
S.ashore.escort(g, recs, {}, list, view)
assert(not list.shots)
g.landing = {expedition=true}
S.ashore.escort(g, recs, {}, list, view)
assert(list.shots[1] == enemy)
print("Defender targeting checks passed")
