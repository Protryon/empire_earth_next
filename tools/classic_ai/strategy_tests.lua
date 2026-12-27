-- Player strategy orders operations. Tactics get a specific target.
package.path = "data/ai/?.lua;" .. package.path
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
local S = require("classic_lua.strategy")
local A = require("classic_lua.army")
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local ERA = require("lib.era")
local v = {time=100000, era=ERA.bronze, enemies={}}
local a = {damage={}, next_defense=0}
local b = {computer_aggression_k=0, attack_enemy_chance=0, attack_to_claim_resource_chance=0,
    attack_frequency_min=3, attack_frequency_max=3, attack_frequency_per_epoch_k=0,
    attack_frequency_floor=1, attack_frequency_ceiling=6}
local cp = {started=true, next_attack=50000, next_aid=85000, defense_enabled=true}
local m = {army=a, cp=cp, me=1, dispatch={time=v.time, logs={}},
    t={behavior=b, personality={}, epoch_start=0, epoch_end=14}}
local rolls, commands, files = {}, {}, {}
local players = {{id=5, enemy=true}, {id=3, enemy=true}, {id=1, me=true}, {id=2, ally=true}}
function ai.players() return players end
function ai.random(first, last) assert(first == 1 and last == 2) return 2 end
function T.random_k() return assert(table.remove(rolls, 1), "unexpected roll") end
function T.random(lo, hi) assert(lo == hi) return lo end
function T.attack_frequency_modifier_k() return 1000 end
function R.town() return 10, 10 end
function A.enemy_file(_, p) return {buildings=files[p] or {}} end
function A.attack_player(_, _, target) commands[#commands+1] = target end

files[5], files[3] = {{x=7,y=10}}, {{x=10,y=13}}
rolls = {700}
assert(S.attack_target(v, m, a) == 3, "a tied site must pick the lower player id")
a.damage[5], rolls = 20, {300}
assert(S.attack_target(v, m, a) == 5)
players[2].human, rolls = true, {700, 700}
assert(S.attack_target(v, m, a) == 3)
players[2].human, a.damage, files = false, {}, {}
v.enemies, rolls = {{player=2,town_x=5}, {player=5,town_x=1}}, {300}
assert(S.attack_target(v, m, a) == 5, "ally must not enter a vacant target slot")
v.enemies, rolls = {}, {100}
assert(S.attack_target(v, m, a) == 3 and #rolls == 0)

-- A raid at home must not consume the pending attack or skip movement.
local function note(name) return function() commands[#commands+1] = name end end
for _, name in ipairs({"push","raid","form_reserve","fill_requests","update_groups","protect_wonders",
                       "support_towns","aid_allies","plan_aid","retaliate","naval_defense",
                       "space_defense","specials","move_groups","attack_wonder_racer"}) do
    A[name] = note(name)
end
function A.prepare() return a end
require("classic_lua.militia").counter_siege = note("counter")
require("classic_lua.sea").step = note("ships")
m.dispatch.alert = v.time + 24000
S.direct_forces(v, m)
assert(cp.next_attack == 50000 and m.dispatch.logs.attack)
assert(table.concat(commands, " ") == "counter push raid fill_requests update_groups support_towns aid_allies"
    .. " plan_aid retaliate naval_defense space_defense specials protect_wonders move_groups ships")
v.time, m.dispatch.time, commands, rolls = v.time+25000, v.time+25000, {}, {100}
S.direct_forces(v, m)
assert(commands[#commands-2] == 3 and commands[#commands-1] == "move_groups")
assert(cp.next_attack == v.time + 180000 and #rolls == 0)
commands = {}
S.direct_forces(v, m)
assert(table.concat(commands, " ") == "counter push raid fill_requests update_groups protect_wonders move_groups ships")
a.was_attacked = true
assert(S.order_attack(v, m, a) and commands[#commands] == "attack_wonder_racer")
print("Classic target selection, combat scheduling, home alert and recovery passed")
