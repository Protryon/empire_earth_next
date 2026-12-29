-- Primary upgrades use current units and the normal purchasing budget.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local P = require("classic_lua.purchasing")
local T = require("classic_lua.tune")
local U = require("classic_lua.units")
local siege = require("lib.tactics").SIEGE
local CAT, SPEAR = "gun_siege04_catapult", "inf02_spearman"
local view, memory, roster, types, quotes, orders, refuse
local function reset()
    memory = {cp={improve_enabled=true}, t={difficulty=1, cheats={}, personality={demand_split=true}}}
    view = {time=0, era=ERA.bronze, receipts={refused=0},
            stock={food=300, wood=300, stone=300, gold=300, iron=300}}
    roster, types, quotes, orders, refuse = {}, {}, {}, {}, false
end
local function field(name, count)
    for _ = 1, count do
        local id = #types + 1
        types[id] = name
        table.insert(roster, id)
    end
end
local function quote(name, attribute, cost, level, max)
    quotes[name] = quotes[name] or {}
    cost.level, cost.max = level or 1, max or 3
    quotes[name][attribute] = cost
end
function U.workers() return 90 end
function U.cost(name)
    if name == T.C.citizen then return {food=50} end
    return {food=50, gold=50}
end
function P.reserve_share() return 0, nil end
ai = {
    units = function(q) assert(q.category == "soldier"); return roster end,
    get = function(ids, fields)
        assert(fields[1] == "type")
        local names = {}
        for i, id in ipairs(ids) do names[i] = types[id] end
        return {type=names}
    end,
    improve_cost = function(name, what) return (quotes[name] or {})[what] end,
    improve = function(unit, what)
        orders[#orders+1] = types[unit] .. "/" .. what
        if refuse then return "failed", "busy", 0 end
        return "ok", "none", 1
    end,
    stock = function() return {food=299, wood=299, stone=299, gold=299, iron=299} end,
}
local function check(expected)
    P.arm_main_force(view, memory, siege)
    assert(table.concat(orders, ",") == expected, table.concat(orders, ","))
end

-- Only three real anti-tower guns in a mixed group. The range ceiling
-- is inclusive. The next call cannot buy an infantry upgrade as well.
reset()
field("ram", 5)
field(CAT, 3)
field(SPEAR, 12)
quote(CAT, 11, {wood=105})
quote(SPEAR, 1, {gold=180})
check(CAT.."/11")
assert(view.receipts.upgrade == 1 and view.stock.wood == 299)
view.time = 14999
check(CAT.."/11")
view.time = 15000
quote(CAT, 11, {wood=106})
check(CAT.."/11,"..SPEAR.."/1")

-- A conversion has been ordered but the previous class still makes
-- up most of the army. Neither upgrades nor requests add to its size.
reset()
field(CAT, 2)
field("inf04_phalanx", 5)
field(SPEAR, 11)
quote(CAT, 11, {wood=40})
quote(SPEAR, 11, {wood=0})
quote(SPEAR, 1, {gold=181})
quote(SPEAR, 9, {food=40}, 2)
check("")
view.time = 15000
field(SPEAR, 1)
check(SPEAR.."/9")

-- Protect stone for tower research and enough food to rehire two
-- workers. Refusing an order must leave the balance alone.
reset()
field(SPEAR, 12)
quote(SPEAR, 11, {stone=50})
quote(SPEAR, 1, {food=51})
quote(SPEAR, 9, {iron=100})
view.line_cost, view.stock.food, view.stock.iron = {stone=260}, 150, 99
check("")
view.time, view.stock.iron, refuse = 15000, 100, true
check(SPEAR.."/9")
assert(view.receipts.refused == 1 and not view.receipts.upgrade and view.stock.food == 150)

reset()
field(SPEAR, 12)
quote(SPEAR, 11, {gold=2}, 3)
quote(SPEAR, 1, {gold=2}, 2, 1)
quote(SPEAR, 9, {iron=2})
memory.t.difficulty = 0
check("")
memory.t.difficulty, memory.cp.improve_enabled = 1, false
check("")
memory.cp.improve_enabled, view.era = true, ERA.stone
check("")
view.era, memory.t.island = ERA.bronze, true
check("")
memory.t.island = false
check(SPEAR.."/9")
print("Classic primary upgrade selection and costs passed")
