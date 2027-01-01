-- An era unlocks a transport upgrade. The current ship stays on
-- sale until that research replaces it on the player's tech tree.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local F = require("classic_lua.ferry")
local P = require("classic_lua.purchasing")
local U = require("classic_lua.units")
local dock, tree, orders = true, {}, {}
ai = {
    units = function(q)
        if q.type == "b_dock" then return dock and {80} or {} end
        return {}
    end,
}
function U.tree() return tree end
function U.in_production() return false end
function P.request_unit(_, _, name, n)
    assert(n==1 and tree.byClass[name].available and not tree.byClass[name].obsolete)
    orders[#orders+1] = name
end

local m = {t={epoch_count=15}}
local previous = "s02_stone_transport"
for _, step in ipairs({
    {ERA.copper, "s03_copper_transport"}, {ERA.bronze, "s04_bronze_transport"},
    {ERA.imperial, "s08_imperial_transport"}, {ERA.atomic_ww1, "s10_atomic_age_transport"},
    {ERA.digital, "s13_gargantua_transport"},
}) do
    local v, next_ship = {era=step[1]}, step[2]
    local old, new = {available=true}, {available=false}
    tree.byClass = {[previous]=old, [next_ship]=new}
    U.active_lines(v, {})
    assert(F.transport_class(v) == previous)
    P.shipping(v, m, {crossing=4})
    assert(orders[#orders] == previous)
    old.obsolete, new.available = true, true
    U.active_lines(v, {})
    assert(F.transport_class(v) == next_ship)
    P.shipping(v, m, {crossing=8, landing=1, stranded=2})
    assert(orders[#orders] == next_ship)
    previous = next_ship
end
assert(#orders == 10)
dock = false
assert(not F.transport_class({era=ERA.digital}))
print("Classic transport upgrade checks passed")
