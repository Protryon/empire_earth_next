-- Exercise the real order ledger. A selected veteran can still serve,
-- and a started trainee must not be paid for or cancelled a second time.
package.path = "data/ai/?.lua;" .. package.path
local P = arg[1] and dofile(arg[1]) or require("classic_lua.purchasing")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local arquebus, musket, grenadier = "inf07_arquebus", "inf08_musketeer", "inf09_grenadier"
local pike, bow, sword = "inf08_halberdier", "arch06_long_bow", "inf06_longsword"
local gun, sharp, rider = "gun_artillery08_bombard", "inf08_sharpshooter", "cav07_royal_cuirassier_sword"
local family = {[pike]=40, [bow]=29, [sword]=13, [gun]=53, [sharp]=23, [rider]=15, [musket]=12}
local tech = {}
for name in pairs(family) do
    tech[name] = {epoch=ERA.imperial, producers={"producer"}, producible=true}
end
tech[arquebus] = {producible=true, epoch=ERA.renaissance}
tech[grenadier] = {producible=true, epoch=ERA.industrial}
local prices = {[pike]={gold=30}, [sword]={iron=10}, [bow]={wood=20}, [gun]={iron=150,wood=120},
                [musket]={food=40,iron=40}, [sharp]={gold=150}, [rider]={gold=60}}
local paid = {}
ai = {keys=function(items)
    local out = {}
    for name in pairs(items) do out[#out+1] = name end
    table.sort(out)
    return out
end}
function U.class_tech(_, name) return tech[name] end
function U.count(name) return name == "producer" and 1 or 0 end
function U.production(_, name) return paid[name] or 0 end
function U.ledger_cost(name) return assert(prices[name], name) end
function R.class_of(name) return {family=family[name]} end

assert(not P.gun_infantry({era=ERA.middle}))
assert(P.gun_infantry({era=ERA.renaissance}) == arquebus)
assert(P.gun_infantry({era=ERA.imperial}) == musket)
assert(P.gun_infantry({era=ERA.industrial}) == grenadier)
assert(not P.gun_infantry({era=ERA.atomic_ww1}))
tech[grenadier].producible = false
assert(P.gun_infantry({era=ERA.industrial}) == musket)
tech[musket].obsolete, tech[arquebus].obsolete = true, true
assert(not P.gun_infantry({era=ERA.industrial}))
tech[musket].obsolete = false

local view = {era=ERA.imperial, epoch=ERA.imperial, time=5000}
local memory = {cp={favorite_land=pike}, t={epoch_count=15}}
P.prefer_line(view, memory)
assert(view.gun_infantry == musket and memory.cp.favorite_land == musket)
local um, rm = U.state(memory), R.state(memory)
P.request_unit(view, memory, pike, 4)
P.request_unit(view, memory, pike, 2, "defense")
P.request_unit(view, memory, sword, 1, "raid")
P.request_unit(view, memory, bow, 2)
P.request_unit(view, memory, sharp, 1)
P.request_unit(view, memory, musket, 1)
assert(rm.needs.gold == 330 and rm.needs.wood == 40 and rm.needs.iron == 50)
local home = {mission=1, units={31,34}, slots={{c=pike, asked=true, asked_t=4000},{c=pike},{c=bow}}}
local raid = {mission=2, units={}, slots={{c=sword}, {c=gun}, {c=sharp}}}
local groups, guns = {home, raid}, {[gun]=true}
paid[pike], paid[musket] = 2, 1
local function reconcile(defend)
    return P.reconcile(view, memory, groups, guns, defend)
end
local wanted = reconcile(false)
assert(#home.units == 2 and home.units[1] == 31 and paid[pike] == 2)
assert(home.slots[1].c == musket and home.slots[1].asked_t == 4000)
assert(wanted.defense[musket] == 3 and wanted.raid[musket] == 1)
assert(wanted.raid[sharp] == 1 and wanted.siege[gun] == 1)
assert(um.waiting[pike] == 0 and um.waiting[bow] == 0 and um.waiting[sword] == 0)
assert(um.waiting[musket] == 3 and view.coverage[musket].defense == 1)
assert(um.waiting[sharp] == 1 and um.waiting[gun] == 1)
assert(rm.needs.gold == 150 and rm.needs.iron == 270 and rm.needs.food == 120 and rm.needs.wood == 120)
reconcile(false)
assert(um.waiting[musket] == 3 and rm.needs.iron == 270)
reconcile(true)
assert(um.waiting[musket] == 2 and um.waiting[gun] == 0 and rm.needs.iron == 80)
assert(um.waiting[sharp] == 1 and rm.needs.gold == 150)
assert(raid.slots[1].c == musket and not raid.slots[1].asked)
-- Preserve the role of an explicit counter without keeping an old
-- favorite, spending twice on paid riders or restoring a stale order.
raid.id, raid.slots = 17, {{c=rider}, {c=pike, counter=true}}
for i=1,6 do raid.slots[#raid.slots+1] = {c=rider, counter=true} end
paid[rider] = 1
wanted = reconcile(false)
assert(wanted.raid[rider] == 4 and wanted.raid[musket] == 4)
assert(raid.slots[1].c == musket and raid.slots[2].c == musket)
assert(raid.counter_picks == 4 and um.waiting[rider] == 3)
assert(raid.slots[6].counter and not raid.slots[7].counter)
reconcile(false)
assert(um.waiting[rider] == 3)
reconcile(true)
assert(um.waiting[rider] == 0 and paid[rider] == 1 and raid.slots[3].c == rider)
reconcile(false)
assert(um.waiting[rider] == 3)
tech[rider].obsolete = true
wanted = reconcile(false)
assert(wanted.raid[rider] == 0 and um.waiting[rider] == 0 and wanted.raid[musket] == 8)
tech[rider].obsolete = false
home.slots = {{c=rider, counter=true}}
wanted = reconcile(false)
assert(wanted.defense[musket] == 1 and not wanted.defense[rider])

print("gun infantry order tests passed")
