-- Use the production pass so a deferred slot cannot block another purchase.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local P = arg[1] and dofile(arg[1]) or require("classic_lua.purchasing")
local rider, horse, pike, gun = "cav04_bronze_spear_cavalry", "cav05_cataphract", "inf04_phalanx", "gun_siege04_catapult"
local stock, goal, share, enabled, paid, purchases, charges, lines, view, memory
local say = print
print = function(line) lines[#lines+1] = line end
local classes = {[pike]=1, [rider]=2, [horse]=3, [gun]=4}
local prices = {[pike]={iron=40}, [rider]={gold=50}, [horse]={gold=50}, [gun]={wood=150}, [C.citizen]={food=50}}
local function tech(id) return {id=id, affordable=true, producible=true} end
ai = {
    stock=function() return stock end,
    get=function() return {} end,
    units=function() return {} end,
    keys=function(t)
        local result = {}
        for name in pairs(t) do result[#result+1] = name end
        table.sort(result)
        return result
    end,
    techs=function(q) return {tech(q.id)} end,
    train=function(id, name, n)
        assert(n == 1 and id == classes[name])
        purchases[#purchases+1] = name
        return "ok"
    end,
}
function R.touch() end
function R.class_of(name)
    assert(name == "archer")
    return {family=14, range=500}
end
function U.workers() return 92 end
function U.class_tech(_, name) if enabled[name] then return tech(classes[name]) end end
function U.producers(_, name) return {{id=classes[name], queue=0}} end
function U.cost(name) return assert(prices[name]) end
U.ledger_cost = U.cost
function U.count() return 0 end
function U.production() return 0 end
function U.military_in_production_now(_, _, counts)
    if counts and paid > 0 then counts.archer = paid end
    return paid
end
function P.reserve_share() return share, goal end
function P.add_costs(_, price, n) charges[#charges+1] = price; assert(n == 1) end
function P.force_targets() return {24, 8, 4}, 36 end

local function reset(era)
    stock = {food=2000, wood=2000, iron=2000, gold=900, stone=0}
    goal, share, paid = {gold=1200, iron=1200}, 1000, 0
    purchases, charges, lines = {}, {}, {}
    view = {time=12000, era=era, epoch=era, income={gold=100, iron=200}, threat_strength=0,
            army_count=24, population=150, population_cap=540,
            stock={food=2000, wood=2000, iron=2000, gold=2000, stone=0}}
    memory = {t={personality={demand_split=true}, epoch_count=15}, civ={advancing=true}}
    enabled = {[rider]=true, [horse]=true}
    U.state(memory)
end
local function check(expected, wait)
    -- Mounted archers count toward the field limit without filling
    -- a melee vacancy. This test isolates the cost of a pending upgrade.
    view.soldiers = {{type="archer", count=view.army_count}}
    P.train_units(view, memory)
    assert(#purchases == (expected and 1 or 0) and purchases[1] == expected, tostring(expected) .. " " .. table.concat(lines, "\n"))
    assert(#charges == #purchases and charges[1] == prices[expected])
    local marker = table.concat(lines, "\n"):find("refill.wait", 1, true)
    assert((marker ~= nil) == wait)
end
reset(ERA.bronze)
check(nil, true) -- The live gold balance is below the snapshot.
assert(lines[1]:find("next=" .. horse) and lines[1]:find("eta=180"))
view.time, view.threat_strength = view.time + 5000, 1
lines = {}
check(rider, false) -- An alert need not wait through an earlier hold.
reset(ERA.bronze)
memory.dispatch = {alert=view.time + 1, time=view.time}
check(rider, false)
reset(ERA.bronze)
view.army_count = 23
check(rider, false)
reset(ERA.bronze)
view.army_count, paid, enabled[gun] = 23, 1, true
check(gun, true) -- Paid orders count, and the unchanged gun can still be trained.
reset(ERA.bronze)
enabled[pike], stock.iron = true, 1100
check(pike, false)
reset(ERA.dark)
enabled[pike], stock.iron = true, 1100
check(pike, false) -- Iron recovers with a full minute of slack.
reset(ERA.dark)
enabled[pike], stock.iron = true, 600
check(nil, true)
reset(ERA.bronze)
share = 999
check(rider, false)
reset(ERA.bronze)
stock.gold = 700
check(nil, true)
reset(ERA.bronze)
stock.gold = 698
check(rider, false)
reset(ERA.bronze)
view.income.gold = 0
check(rider, false)
reset(ERA.bronze)
memory.civ.advancing = false
check(rider, false)
-- A live defense can spend around a pending age. Do not spend the
-- limiting resource on a class about to be superseded.
reset(ERA.bronze)
view.threat_strength, view.army_count, paid = 1000, 12, 12
stock.gold = 1150
check(nil, true)
assert(lines[1]:find("eta=30"))
reset(ERA.bronze)
view.threat_strength, view.army_count, paid = 1000, 11, 13
stock.gold = 1150
check(rider, false)
reset(ERA.bronze)
memory.dispatch = {alert=view.time + 1, time=view.time}
stock.gold = 1148
check(rider, false) -- 31 seconds.
reset(ERA.bronze)
memory.dispatch = {alert=view.time + 1, time=view.time}
stock.gold = 1150
enabled[gun] = true
check(gun, true)
reset(ERA.bronze)
view.threat_strength, view.income.gold = 1, 150
stock.gold, stock.iron = 1200, 1120
check(rider, false) -- Recover gold in 20 s while waiting 24 s for iron.
reset(ERA.bronze)
view.threat_strength, view.income.gold = 1, 0
stock.gold = 1150
check(rider, false)
-- Saving the last metal has its own floor. This remains useful
-- even with five minutes or more left on the gold clock.
local bow = "arch03_simple_bowman"
classes[bow], prices[bow] = 5, {wood=40, gold=30}
function P.force_targets() return {16, 8, 4, 8}, 36 end
local function gold()
    reset(ERA.bronze)
    enabled[bow] = true
    memory.rs = {pending=view.epoch + 1}
    view.threat_strength, view.army_count, paid = 1000, 12, 8
    goal.food, stock.gold = 2000, 60
end
gold()
check(nil, false)
local holds = table.concat(lines, "\n")
assert(holds:find("refill.bank name=" .. bow, 1, true) and holds:find("refill.bank name=" .. rider, 1, true))
gold()
paid = 7
check(bow, false)
gold()
view.army_count, paid = 11, 9
check(bow, false)
gold()
stock.food = 1999
check(bow, false)
gold()
stock.iron = 1199
check(bow, false)
gold()
stock.gold = 1230
check(bow, false)
gold()
stock.gold = 1229
check(nil, false)
gold()
view.income.gold = 0
check(bow, false)
gold()
memory.civ.advancing = false
check(bow, false)
gold()
memory.rs.pending = nil
check(bow, false)
gold()
share = 999
check(bow, false)
gold()
enabled[pike] = true
check(pike, false)
gold()
enabled[gun] = true
check(gun, false)
gold()
view.threat_strength = 0
check(nil, false)
-- In an overrun town, a paid bow is useful even if the first
-- eight soldiers do not survive. Preserve the usual queue if the
-- range cannot train or adding a bow would exceed its budget.
local function exposed(live)
    reset(ERA.bronze)
    enabled[bow], view.army_count, view.threat_strength = true, live, 800
    view.army_strength = 800 -- Keep the separate relief pass idle.
    memory.dispatch = {time=view.time, alert=view.time + 1}
end
exposed(7)
check(bow, false)
assert(table.concat(lines, "\n"):find("defense.bow name=" .. bow, 1, true))
exposed(7)
memory.dispatch.alert = view.time
check(rider, false)
exposed(8)
memory.dispatch = nil
check(bow, false)
assert(not table.concat(lines, "\n"):find("defense.bow", 1, true))
local normal, mixed = 21, 19
function P.force_targets(_, _, options)
    if options[4] then return {11, 0, 0, 8}, mixed end
    return {15, 6, 0}, normal
end
exposed(7)
paid = 13
check(rider, false)
exposed(7)
paid = 14
check(nil, false)
exposed(5)
local query = ai.techs
ai.techs = function(q)
    local item = tech(q.id)
    item.affordable = q.id ~= classes[bow]
    return {item}
end
check(rider, false)
exposed(5)
normal = 5
check(nil, false)
ai.techs = query
exposed(5)
check(bow, false)
exposed(5)
stock.food = 99
check(nil, false)
say("Standing replacements and the next unit line passed")
