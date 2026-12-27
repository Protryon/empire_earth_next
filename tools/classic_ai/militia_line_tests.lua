-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local Fire = require("lib.fire_support")
local Militia = require("classic_lua.militia")

local halb, rider = "inf08_halberdier", "cav07_royal_cuirassier_sword"
local musket, gun = "inf08_musketeer", "inf09_grenadier"
local stats = {
    [halb]={350, 40, 50}, [rider]={605, 40, 60},
    [musket]={325, 44, 500}, [gun]={390, 44, 600}
}
local units, troops, seen, shots, rejected, lookups
ai = {}
function ai.keys(t)
    local keys = {}
    for id in pairs(t) do keys[#keys+1] = id end
    table.sort(keys)
    return keys
end
function ai.unit(id) return units[id] end
function ai.units(q)
    if q.category == "citizen" then return {1} end
    assert(q.category == "soldier")
    return troops
end
function ai.seen() return seen end
function ai.can_hurt() return true end
function ai.reach() return true end
function ai.damage(attacker, victim)
    lookups = lookups + 1
    return (attacker == musket or attacker == gun) and victim == halb and 170 or 100
end
function ai.attack(ids, target)
    assert(units[target].player == 2)
    if rejected == target then return "refused", nil, 0 end
    for _, id in ipairs(ids) do
        assert(id ~= 1 and not shots[id])
        shots[id] = target
    end
    return "ok", nil, #ids
end

local function soldier(id, name, x, y, player)
    local k = stats[name]
    local u = {id=id, player=player or 1, type=name, x=x, y=y or 20, category="soldier",
        hp=k[1], attack=k[2], range=k[3], action="idle"}
    units[id] = u
    local list = player == 2 and seen or troops
    list[#list+1] = id
    return u
end
local function raid(n)
    units, seen, troops, rejected, lookups = {}, {}, {}, nil, 0
    units[1] = {id=1, player=1, category="citizen", type="citizen", x=20, y=20,
        hp=80, attack=1, action="gather"}
    for i=1,n do soldier(1000+i, gun, 26, 20, 2) end
    return {me=1, town_x=10, town_y=20, cp={era=ERA.imperial}, t={personality={militia=true}}}
end
local function hit(memory, time)
    shots = {}
    Militia.on_events(memory, {{kind="attacked", unit=1, attacker=1001}}, time or 0)
    return memory.militia.fight or {}
end

-- Forty nearby soldiers can pass the ordinary strength test against
-- nineteen guns. Most are halberdiers seven tiles from the front.
local m = raid(19)
for id=2,31 do soldier(id, halb, 19) end
for id=32,41 do soldier(id, musket, id < 34 and 21 or 19) end
local lock = hit(m)
assert(#ai.keys(shots) == 2 and shots[32] == 1001 and shots[33] == 1001)
assert(#ai.keys(lock) == 2 and lock[32] == 12000 and lock[33] == 12000)
assert(lookups == 1 and #m.rm.danger == 1, "one matchup check per class and retain the raid warning")
hit(m, 4000)
assert(not next(shots), "keep the screen cooldown")

-- The four nearest soldiers cannot close. The first defender is just
-- outside two tiles despite its tile coordinate. The others can fight
-- an escort in contact and shoot back at a different target.
m = raid(17)
for id=2,5 do soldier(id, halb, 20) end
soldier(6, halb, 24).px = 2399
soldier(7, musket, 21)
soldier(8, musket, 20).px = 2099
soldier(9, halb, 26, 25)
soldier(1018, rider, 26, 24, 2)
lock = hit(m)
assert(#ai.keys(shots) == 2 and shots[7] == 1001 and shots[9] == 1018)
assert(#ai.keys(lock) == 2 and lock[9] == 12000 and not lock[6])
rejected = 1018
hit(m, 8000)
assert(lock[7] == 20000 and lock[9] == 12000, "only accepted orders extend the screen")

-- With enough counter-cavalry the full dispatch can still charge.
-- Keep the engaged halberdier and leave the distant ones with their army.
m = raid(3)
soldier(2, halb, 20)
soldier(3, halb, 24)
for id=4,8 do soldier(id, rider, 12) end
lock = hit(m)
assert(#ai.keys(shots) == 4 and not shots[2] and shots[3] == 1001 and shots[6] == 1001)
assert(lock[3] == 20000 and not lock[2] and not lock[7] and lookups == 2)

-- Use only visible positions. A larger count behind the odds cannot
-- create a firing line. A small raid still draws the normal screen.
m = raid(2)
m.t.sees_all = true
function ai.enemy_force() return 17, 17*390, 17*44 end
for id=2,6 do soldier(id, halb, 19) end
lock = hit(m)
assert(#ai.keys(shots) == 4 and lock[2] == 12000 and not lock[6] and lookups == 0)

-- Leave a crowded fight to the army when the micro step is busy.
m = raid(60)
for id=2,101 do soldier(id, halb, 20) end
local instructions = 0
function ai.used() return 190000 + instructions, 300000 end
debug.sethook(function() instructions = instructions + 500 end, "", 500)
lock = hit(m)
debug.sethook()
ai.used = nil
assert(instructions < 50000 and not next(lock) and not next(shots))
assert(#m.rm.danger == 1, "keep the warning even with no dispatch budget")

-- Two consecutive defenses on 2939. Include shared tiles and
-- distance ties across columns. Compare to the straightforward
-- sort and search outside the measured dispatch.
local function crowded(ready, hp, attackers, sent)
    local memory = raid(attackers)
    for i, id in ipairs(seen) do
        units[id].x = 15 + (i * 5) % 11
        units[id].y = 16 + (i * 7) % 8
    end
    for id=2,ready+1 do
        soldier(id, rider, 14 + (id * 13) % 15, 14 + (id * 5) % 12).hp = hp
    end
    instructions = 0
    debug.sethook(function() instructions = instructions + 500 end, "", 500)
    local locks = hit(memory)
    debug.sethook()
    assert(#ai.keys(shots) == sent and #ai.keys(locks) == sent)
    assert(instructions < 70000, "leave time for the rest of micro, used " .. instructions)
    local function distance(id)
        return (units[id].x-20)^2 + (units[id].y-20)^2
    end
    table.sort(troops, function(a,b)
        if distance(a) == distance(b) then return a < b end
        return distance(a) < distance(b)
    end)
    for i, id in ipairs(troops) do assert((shots[id] ~= nil) == (i <= sent)) end
    for id, target in pairs(shots) do
        local u, nearest, best = units[id]
        for _, rid in ipairs(seen) do
            local enemy = units[rid]
            local d = (u.x - enemy.x)^2 + (u.y - enemy.y)^2
            if not best or d < best then nearest, best = rid, d end
        end
        assert(target == nearest and locks[id] == 20000)
    end
end
crowded(186, 620, 92, 94)
crowded(238, 1300, 86, 61)

-- Raw sightings and the groups module's wrapped candidates agree.
-- A distant second formation and a soldier just below four tiles of
-- weapon reach cannot supply the missing shot.
raid(2)
local third = soldier(1003, musket, 34, 20, 2)
local function line(wrap)
    local list = {}
    for i,id in ipairs(seen) do list[i] = wrap and {u=units[id]} or units[id] end
    return Fire.line(list, 3)
end
third.px = 3401
assert(not line(true) and not line(false))
third.px, third.range = 3400, 399
assert(not line(true))
third.range = 400
for _, l in ipairs({assert(line(false)), assert(line(true))}) do
    assert(l.front == units[1001] and l.guns == 3 and l.reach == 600)
    assert(Fire.exposed(l, soldier(2, halb, 20)))
    assert(not Fire.exposed(l, soldier(3, rider, 20)))
end
print("Classic militia firing line checks passed")
