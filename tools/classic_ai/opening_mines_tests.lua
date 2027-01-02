-- Mining uses slack before timber and masonry. It must never poach food.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")
local M = require("classic_lua.econ")

local function assign(wood, stone, iron, gold, left, cap, cap_gold)
    local wanted = {food=40, wood=wood, stone=stone, iron=iron, gold=gold}
    local room = {iron=cap or 40, gold=cap_gold or 40}
    local rest = M.staff_metals(wanted, room, 100, left)
    assert(wanted.food == 40)
    assert(wanted.wood + wanted.stone + wanted.iron + wanted.gold + rest ==
        wood + stone + iron + gold + left)
    return table.concat({wanted.wood, wanted.stone, wanted.iron, wanted.gold, rest}, "/")
end
assert(assign(10, 5, 20, 17, 8) == "10/5/25/20/0")
assert(assign(15, 8, 20, 17, 0) == "12/3/25/20/0")
assert(assign(10, 4, 19, 14, 0) == "8/3/22/14/0")
assert(assign(24, 16, 2, 0, 18, 6, 0) == "24/16/6/0/14")
assert(assign(10, 2, 28, 20, 0) == "10/2/28/20/0")

-- Preserve the normal reserve after one round of new deposits, or
-- as soon as Copper is near. An iron surplus can still be spent.
local workers = 76
function U.workers() return workers end
function P.save_wood() return false end
function P.first_boats() return false end
function R.class_of(class) return {category=class == "guard" and "soldier" or "civilian"} end
local bill = {food=1500, gold=800, iron=800}
function P.reserve_share() return 1000, bill end
local v = {era=ERA.stone, army_count=17, boats=0,
    stock={food=300, wood=0, stone=0, gold=800, iron=1000}, income={food=300},
    income_total={food=2099, gold=900, iron=1600}}
local m = {t={personality={demand_split=true}, cheats={}},
    spears={save_at={food=2100, gold=900, iron=1200}}}
local function buy(class, n)
    return P.can_afford(v, m, {food=50, iron=20}, n or 1, class)
end
assert(buy("guard") and buy(T.C.citizen))
assert(not buy("guard", 2) and not buy("building"))
v.army_count, workers = 18, 80
assert(not buy("guard") and not buy(T.C.citizen))
v.army_count, workers = 17, 76
v.stock.food = 301
assert(not buy("guard"))
v.stock.food, v.stock.iron = 300, 800
assert(not buy("guard"))
v.stock.iron, v.income_total.food = 1000, 2100
assert(not buy("guard") and not buy(T.C.citizen))
v.stock.food = 1750
assert(buy("guard"))
v.stock.food = 0
assert(not buy("guard"))
-- The ordinary exemption for a small town must not reopen the
-- reserve after a raid. Count land residents separately from boats.
v.stock.food, v.boats, workers = 300, 5, 37
assert(buy(T.C.citizen), "ordinary hiring before the Copper order")
m.civ = {advancing=true}
assert(not buy(T.C.citizen), "protect the farm unlock with 32 residents")
workers = 36
assert(buy(T.C.citizen), "keep a minimum workforce before farms")
workers, v.income_total.food = 55, 2099
assert(buy(T.C.citizen) and not buy(T.C.citizen, 2), "one hire within the refill allowance")
v.income_total.food = 2100
assert(not buy(T.C.citizen))
v.stock.food = bill.food + 50
assert(buy(T.C.citizen), "surplus can still pay for an actual job")
-- A patch can be reachable for dispatch before the town claim has
-- grown that far. Do not borrow a closer gold job without a post.
local function upvalue(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then return value end
    end
end
local activate = upvalue(upvalue(upvalue(M.update, "update_wanted"), "split_by_demand"), "activate_needed")
local D = require("classic_lua.dispatch")
local B = require("classic_lua.build")
local worker = {id=70, x=20, y=50}
local town = {era=ERA.stone, town_x=20, town_y=50, opening_mines=true}
local state = {spears={}, t={behavior={mining_limit=6}, personality={claim_range=true, demand_split=true}}}
local sites, centres = {}, {}
local function ore(id, x, y, kind)
    sites[id] = {id=id, x=x, y=y, kind=kind or "gold", amount=1000}
    centres[id] = {u={id}}
end
ore(1, 25, 50)
ore(2, 52, 50)
ore(3, 60, 50, "iron")
ore(4, 61, 50)
ore(5, 1, 50)
ore(6, 50, 50)
state.rm = {centres=centres}
local alert, hazard, full, blocked, threatened, post
ai = {map=function() return {width=100, height=100} end,
    reach=function(_, _, x) return x ~= blocked end}
function R.unit(id) return sites[id] end
function R.in_claim(_, _, x, y) return R.d2(x, y, 20, 50) <= 30^2 end
function R.enemy_near(x) return x == threatened end
function R.tower_risk(_, _, u) return u.x == hazard end
function R.danger_at() return false end
function R.gatherers(id) return id == full and 6 or 0 end
function R.travel_clear(_, w, u) return w == worker and u.x ~= hazard end
function D.home_under_attack() return alert end
function D.mine_ready() return true end
function D.mining_risk(_, u) return u.x == threatened end
function B.tower_near(_, x, _, dist) return x == post and dist == 4^2 end
local function job()
    return R.find_resource_target(town, state, "gold", worker, true).id
end
local function open()
    for _, c in ipairs(centres) do c.active = false end
    activate(town, state)
end
hazard, threatened, blocked = 52, 60, 50
open()
assert(centres[1].active and not (centres[2].active or centres[3].active or centres[6].active))
hazard, threatened, blocked = nil, nil, nil
open()
assert(centres[2].active and centres[3].active and not centres[4].active)
centres[6].active = false
post = 1
assert(not R.forward_gold(town, state, function(u) return u.x == post end), "skip a rear mine")
centres[5].active, post = false, nil
assert(job() == 1)
post = 52
assert(job() == 2)
alert = true
assert(job() == 1)
alert, full = false, 2
assert(job() == 1)
full, blocked = nil, 52
assert(job() == 1)
blocked, hazard = nil, 52
assert(job() == 1)
hazard, threatened = nil, 52
assert(job() == 1)
threatened, centres[4].active, post = nil, true, 61
assert(job() == 1, "avoid a longer walk even if another job opened this centre")
centres[6].active = true
assert(R.forward_gold(town, state, function() return true end).id == 6)
post, town.era = 52, ERA.copper
assert(job() == 6)
print("Opening mine allocation and Copper reserve checks passed")
