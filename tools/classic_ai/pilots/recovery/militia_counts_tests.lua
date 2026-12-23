-- Run with a militia.lua path. Drive a real hit through the event handler.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
package.loaded["classic_lua.resource"] = {
    d2 = function(x, y, a, b) return (x - a)^2 + (y - b)^2 end,
    state = function(m) return m.rm end,
    add_idle_batch = function() end,
    drops = function() return {} end,
}
local M = dofile(assert(arg[1]))
local units = {
    [1] = {id=1, player=2, x=1, y=1, category="citizen", hp=100, attack=1},
    [2] = {id=2, player=2, x=2, y=1, category="building", type="guard_tower", hp=500, attack=20},
    [3] = {id=3, player=2, x=1, y=1, category="soldier", hp=300, attack=10},
    [7] = {id=7, player=2, x=1, y=1, category="building", type="guard_tower", hp=500, attack=20, range=100},
}
for id = 4, 6 do
    units[id] = {id=id, player=3, x=id-3, y=2, type="inf02_spearman", category="soldier", hp=5, attack=1}
end
local function hit(test, expected)
    local orders = {}
    local seen = test.seen or {4}
    units[2].range = test.range or 0
    local m = {
        me=2, town_x=30, town_y=1, cp={era=test.era or ERA.copper},
        t={sees_all=not test.fog, deathmatch=test.dm, personality={militia=true, militia_towers=true}},
        rm={lists={gold={}, iron={}}},
    }
    ai = {
        unit = function(id) return units[id] end,
        units = function(q)
            if q.category == "citizen" then return {1} end
            if q.category == "building" and test.tower then return test.pair and {2, 7} or {2} end
            if q.category == "soldier" and test.soldier then return {3} end
            return {}
        end,
        seen = function(q)
            assert(q.player == 3 and q.near[3] == 10)
            return seen
        end,
        can_hurt = function(from, to)
            assert(from == "guard_tower" and to == "inf02_spearman")
            return not test.harmless
        end,
        keys = function(t)
            local ids = {}
            for id in pairs(t) do ids[#ids+1] = id end
            table.sort(ids)
            return ids
        end,
        move = function(ids, x, y, opts)
            assert(x == 30 and y == 1 and opts.forced)
            orders[#orders+1] = "run " .. table.concat(ids, ",")
        end,
        attack = function(ids, target)
            assert(target == 4, "only visible targets")
            orders[#orders+1] = "fight " .. table.concat(ids, ",")
            return "ok", nil, #ids
        end,
    }
    if not test.missing then
        ai.enemy_force = function(player, x, y, radius)
            assert(not test.fog and player == 3 and x == 1 and y == 1 and radius == 10)
            -- Favorable odds even with a worker alone.
            return test.count, test.hp or 15, 3
        end
    end
    M.on_events(m, {{kind="attacked", unit=1, attacker=4}}, 0)
    local actual = table.concat(orders, ", ")
    assert(actual == expected, "expected " .. expected .. ", got " .. actual)
end

hit({count=3}, "run 1")
hit({count=3, tower=true}, "run 1")
hit({count=9, soldier=true}, "fight 3")
hit({count=3, seen={}}, "")
hit({count=1, seen={4,5,6}}, "run 1")
hit({count=2}, "fight 1")
hit({count=0}, "fight 1")
hit({}, "fight 1")
hit({missing=true}, "fight 1")
hit({fog=true, count=9}, "fight 1")
hit({dm=true, count=9}, "fight 1")
hit({era=ERA.stone, count=9}, "fight 1")
hit({era=ERA.bronze, count=3, seen={4,5}}, "run 1")
if arg[2] == "reach" then
    -- The tower is sqrt(2) tiles from the enemy. It tips the odds.
    hit({count=1, hp=60, tower=true, range=141}, "run 1")
    hit({count=1, hp=60, tower=true, range=142}, "fight 1")
    hit({count=1, hp=60, tower=true, range=142, harmless=true}, "run 1")
end
if arg[2] == "cover" then
    hit({count=1, tower=true, range=141}, "fight 1")
    hit({count=1, tower=true, range=142}, "")
    hit({count=1, tower=true, range=142, harmless=true}, "fight 1")
    hit({count=2, tower=true, range=142}, "fight 1")
    hit({count=2, tower=true, range=100, seen={4, 5}}, "fight 1")
    hit({count=2, tower=true, pair=true, range=100, seen={4, 5}}, "")
    hit({count=1, tower=true, range=142, soldier=true, hp=1000}, "fight 3")
    hit({count=1, tower=true, range=142, dm=true}, "fight 1")
    hit({count=1, tower=true, range=142, era=ERA.stone}, "fight 1")
    hit({count=1, tower=true, range=142, fog=true}, "")
    hit({count=3, tower=true, range=142}, "run 1")
end
print("Checked large raids, visible targets, towers, soldiers, fog, empty reports, Stone and Deathmatch")
