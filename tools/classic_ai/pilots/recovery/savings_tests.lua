-- Run from the repository root. Supply the oneload Classic module directory.
local overlay = assert(arg[1], "pass the oneload classic_lua directory") .. "/"
local T = dofile("data/ai/classic_lua/tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile("data/ai/classic_lua/resource.lua")
package.loaded["classic_lua.resource"] = R
local M = dofile(overlay .. "militia.lua")
local U = dofile(overlay .. "units.lua")

local bronze = {food=2640, gold=1320, iron=1320}
local view, memory, rm, people, selected, share
function U.workers() return 150 end
function U.reserve_share() return share, bronze end
ai = {
    unit = function(id) return people[id] end,
    units = function(q) return q.category == "citizen" and {1} or {} end,
    seen = function() return {99} end,
    move = function(ids, x, y, flags)
        assert(x == view.town_x and y == view.town_y and flags.forced)
        selected = ids
        return "ok", nil, #ids
    end,
}
local function start(count, material)
    view = {epoch=2, time=5000, town_x=32, town_y=33,
            stock={food=3553, wood=38, stone=70, gold=1320, iron=1221}}
    R.begin_step(view)
    memory = {cp={epoch=2}, civ={advancing=true}, me=2, town_x=32, town_y=33,
              t={personality={claim_needed=true, militia=true}, cheats={}}}
    share, selected, people = 1000, nil, {}
    rm = R.state(memory)
    for i = 1, count do
        people[i] = {id=i, x=9, y=11, category="citizen", player=2, hp=10, attack=1}
        R.add_gatherer(rm, i, material or "iron")
    end
    people[99] = {id=99, x=9, y=12, category="soldier", player=3, hp=500, attack=80}
end
local function recall(n)
    rm.danger = {{x=9, y=11, t=view.time}}
    M.flee(view, memory)
    assert(#selected == n)
end
local function afford()
    return U.can_afford(view, memory, {food=30, iron=30}, 1, "spearman")
end

-- The last twelve workers could cover a 99-iron gap. One worker on
-- gold can cover the other fourteen, as on 494.
start(12)
view.stock.gold = 1306
people[15] = {id=15, x=31, y=30, category="citizen", player=2}
R.add_gatherer(rm, 15, "gold")
recall(12)
assert(not afford())
assert(U.can_afford(view, memory, {food=50}, 30, T.C.citizen))
assert(U.can_afford(view, memory, {food=50}, 30, T.C.female_citizen))
assert(U.can_afford(view, memory, {food=913}, 1, "soldier"))
assert(not U.can_afford(view, memory, {food=914}, 1, "soldier"))
view.stock.gold = 1304
assert(afford())
view.stock.gold = 1305
assert(not afford())
view.time = 64999
assert(not afford())
view.time = 65000
assert(afford())

-- Partial loss does not open the reserve. If the last worker is lost
-- for another reason, there is no withdrawal to wait for.
start(2)
people[2].x = 21
view.stock.iron = 1314
recall(1)
assert(not afford())
R.add_idle(rm, 2)
assert(afford())

-- A direct military withdrawal can also take the last miner.
start(1)
view.stock.iron = 1305
M.on_events(memory, {{kind="attacked", unit=1, attacker=99}}, view.time)
assert(#selected == 1 and not afford())
view.stock.iron = 1304
assert(afford())

-- The same exception for gold, including both crews at once.
start(1, "gold")
view.stock.gold, view.stock.iron = 1305, 1320
recall(1)
assert(not afford())
view.stock.iron = 1319
assert(afford())
start(1, "gold")
view.stock.gold, view.stock.iron = 1305, 1305
people[2] = {id=2, x=9, y=11, category="citizen", player=2}
R.add_gatherer(rm, 2, "iron")
recall(2)
assert(not afford())
share = 999
assert(afford())
share, memory.civ.advancing = 1000, false
assert(afford())
memory.civ.advancing, view.epoch = true, 3
assert(afford())
for _, name in ipairs({"deathmatch", "island", "planets"}) do
    start(12)
    memory.t[name] = true
    recall(12)
    assert(afford())
end
start(12)
memory.civ.advancing = false
recall(12)
memory.civ.advancing = true
assert(afford())
start(12)
memory.cp.epoch = 1
recall(12)
assert(afford())
print("Classic withdrawal savings checks passed")
