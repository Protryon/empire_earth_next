-- Run from the repository root with Lua 5.4. Only the engine and tech
-- lookup are stubbed. Use the production Classic modules.
local base = "data/ai/classic_lua/"
local modules, ai, units, records, classes, tech = {}, {}, {}, {}, {}, {}
local ERA = dofile("data/ai/lib/era.lua")
modules["lib.era"] = ERA
local env = setmetatable({
    require = function(key) return assert(modules[key], key) end,
    ai = ai, print = function() end,
}, {__index = _G})
local function module(name)
    local value = assert(loadfile(base .. name .. ".lua", "t", env))()
    modules["classic_lua." .. name] = value
    return value
end
function ai.units(q) return units[q.type] or {} end
function ai.unit(id) return records[id] end
function ai.class(name) return classes[name] or {} end
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys + 1] = k end
    table.sort(keys)
    return keys
end
function ai.gatherers() return {} end
local T, R, U = module("tune"), module("resource"), module("units")
module("dispatch")
local B = module("build")
local S = module("spears")
modules["lib.groups"] = {}
for _, name in ipairs({"econ", "walls", "research", "civ"}) do module(name) end
local P = module("purchasing")
local C = T.C
local spear, boat = "inf02_spearman", T.fishing_boat_class(1)
function U.class_tech(_, name) return tech[name] end
local function fresh()
    return {cp = {}, t = {epoch_end = 14, era_end = ERA.space, epoch_count = 15,
                          personality = {demand_split = true}, cheats = {},
                          behavior = {mining_limit = 6}}}
end
local view = {epoch = 0, era = ERA.prehistoric, epoch_count = 15, time = 56,
              town_x = 76, town_y = 72, threat_strength = 0, boats = 0,
              stock = {wood=400, stone=630}, civ="A renamed custom civilization"}
tech[C.town_center] = {producible=true, epoch=0}
tech[C.settlement] = {producible=true, epoch=0}
tech[spear] = {producible=false, epoch=1, cost={iron=24, food=24}, data_cost={iron=30, food=30}}
units[C.capitol] = {1}
R.begin_step(view)
local function start()
    local m = fresh()
    S.start(view, m)
    return m
end
assert(U.drop_class(view) == C.settlement and start().spears)
do
    local wood = view.stock.wood
    view.stock.wood = 649
    local lean = start()
    view.stock.wood = 650
    local rich = start()
    view.stock.wood = wood
    assert(not lean.spears.mixed and rich.spears.mixed)
end
assert(B.patch_drop(start(), C.settlement) and not B.patch_drop(fresh(), C.settlement))
assert(B.patch_drop(fresh(), C.town_center) and not B.patch_drop(start(), C.barracks))
tech[C.settlement].producible = false
assert(U.drop_class(view) == C.town_center and start().spears)
tech[C.town_center].producible = false
assert(U.drop_class(view) == C.settlement and start().spears)
tech[C.town_center].producible = true
local plain = tech[spear]
tech[spear] = nil
assert(not start().spears)
tech[spear] = plain
tech[spear].cost = {food=30, iron=30}
assert(start().spears, "full-price Spearmen are the default opening")
tech[spear].cost = {food=30, iron=24}
assert(start().spears)
tech[spear].cost = {food=24, iron=30}
assert(start().spears)
tech[spear].cost = {food=24, iron=24}
-- Use the same starting crew even on a small island, with the
-- island hiring path and the player's ordinary prices.
do
    local wood = view.stock.wood
    for _, stock in ipairs({400,750}) do
        view.stock.wood = stock
        local m = fresh()
        m.t.island = true
        S.start(view, m)
        assert(m.spears and m.spears.mixed == (stock == 750))
        assert(not U.hire_for_jobs(m))
        for _, key in ipairs({"planets", "deathmatch"}) do
            local off = fresh()
            off.t.island, off.t[key] = true, true
            S.start(view, off)
            assert(not off.spears)
        end
    end
    view.stock.wood = wood
end
for _, key in ipairs({"planets", "deathmatch"}) do
    local m = fresh()
    m.t[key] = true
    S.start(view, m)
    assert(not m.spears)
end
for _, key in ipairs({"era_end", "personality"}) do
    local inactive = fresh()
    inactive.t[key] = key == "era_end" and ERA.prehistoric or {demand_split=false}
    S.start(view, inactive)
    assert(not inactive.spears)
end
view.epoch, view.era = 1, ERA.stone
assert(not start().spears)
view.epoch, view.era = 0, ERA.prehistoric
units[C.capitol] = nil
R.begin_step(view)
assert(not start().spears)
units[C.capitol] = {1}
R.begin_step(view)
local m = start()
for n = 0, 40 do
    local w = S.wanted(n)
    assert(w.food + w.wood + w.stone + w.gold + w.iron == n)
    assert(w.gold == 0 and w.stone == 0 and w.iron <= 4 and w.wood <= 6 and w.food >= math.min(n, 7))
end
assert(S.wanted(30).food == 20 and S.wanted(30).iron == 4)
do
    local plan = {spears={}, rs={pending=1}}
    local v = {epoch=0, era=ERA.prehistoric, stock={wood=324, food=500}, income={food=200}}
    local stone = {cost={food=1000}}
    local function can_switch() return P.opening_food(v, plan, stone) end
    classes[C.dock], classes[boat] = {cost={wood=175}}, {cost={wood=50}}
    assert(not can_switch(), "keep cutting for the first boats")
    v.stock.wood = 325
    assert(can_switch())
    for n=0,40 do
        local a,b = S.wanted(n), S.wanted(n, true)
        assert(b.food+b.wood+b.iron==n and b.iron==a.iron)
        assert(b.wood==(n >= 27 and 2 or a.wood) and b.food>=a.food)
    end
    assert(S.wanted(26,true).wood==6, "a hunting crew still needs the cutters")
    assert(S.wanted(27,true).food==21 and S.wanted(27,true).iron==4)
    v.income.food=250
    assert(not can_switch(), "do not pull workers if food is nearly ready")
    v.income.food, v.stock.wood = 200, 295
    classes[boat].cost.wood=40
    assert(can_switch(), "respect the actual boat discount")
    plan.rs.pending=nil
    assert(not can_switch(), "the Stone research is already paid")
    plan.rs.pending, v.era, v.epoch = 2, ERA.stone, 1
    assert(not can_switch())
    classes[C.dock], classes[boat] = nil,nil
end
local rm = R.state(m)
assert(P.free_workers(view, m) == 20)
for i = 1, 13 do rm.lists.food[i] = i end
assert(P.free_workers(view, m) == 30)

-- Exercise the site chooser with real stall memory and fallbacks.
local drop = modules["classic_lua.econ"].drop_site
classes[C.town_center] = {size=2}
classes[C.settlement] = {size=2}
local bush = {id=5, type=C.forage_bush, x=79, y=79}
-- Leave room for the whole 2x2 foundation, including the far corner.
local corner_x
function ai.can_place(_, x, y)
    if corner_x then return x >= corner_x and x <= corner_x + 1 and y >= 77 and y <= 78 end
    return x == 77 or x == 78 or y == 77 or y == 78
end
function ai.find_site() return 77, 76 end
modules["lib.place"] = {spot = function() return 77, 77 end}
local x, y = drop(view, m, C.town_center, bush, 5)
assert(x == 79 and y == 77, "prefer the closest aligned edge")
B.state(m).stalls = {north={class=C.town_center, x=79, y=77, n=2, t=view.time}}
assert(not drop(view, m, C.town_center, bush, 5), "stalled area includes corner and margin")
x, y = drop(view, m, C.settlement, bush, 5)
assert(x == 79 and y == 77, "the same opening can use an ordinary settlement")
assert(drop(view, fresh(), C.settlement, bush, 5) == 77, "other openings retain ordinary settlement placement")
B.state(m).stalls.north.class = C.settlement
assert(not drop(view, m, C.settlement, bush, 5))
view.time = view.time + 600001
assert(drop(view, m, C.settlement, bush, 5) == 79)

-- Miners can occupy the preferred footprint. Try another edge of the
-- iron patch after the first stall, and still honor the normal expiry.
local iron = {id=8, type="res_iron", kind="iron", x=79, y=79}
local jam = B.state(m).stalls.north
jam.n, jam.t = 1, view.time
x, y = drop(view, m, C.settlement, iron, 5)
assert(x == 77 and y == 79, "skip a cancelled foundation on the next attempt")
assert(drop(view, m, C.settlement, bush, 5) == 79, "berry placement keeps the ordinary retry")
assert(drop(view, m, C.town_center, iron, 5) == 79, "the other building class did not stall")
local old_spot = modules["lib.place"].spot
corner_x = 78
modules["lib.place"].spot = function(kind, targets, _, _, blocked)
    assert(kind == C.settlement and targets[1] == 8 and blocked["79,77"])
    return 78, 77
end
x, y = drop(view, m, C.settlement, iron, 5)
assert(x == 78 and y == 77, "the corner fallback also skips the cancelled tile")
local old_find = ai.find_site
modules["lib.place"].spot = function() return nil end
ai.find_site = function() return 79, 77 end
assert(not drop(view, m, C.settlement, iron, 5), "reject that tile even in the wider search")
ai.find_site = old_find
x, y = drop(view, m, C.settlement, iron, 5)
assert(x == 77 and y == 76, "a single failure leaves other nearby tiles usable")
modules["lib.place"].spot, corner_x = old_spot, nil
view.time = view.time + 600001
assert(drop(view, m, C.settlement, iron, 5) == 79, "reconsider a clear tile after expiry")
corner_x = 77
x, y = drop(view, m, C.town_center, bush, 5)
assert(x == 77 and y == 77)

-- One pending Clubman belongs to a named group. Preserve that slot
-- and convert only the remaining requests, including the cost ledger.
local queued = start()
local club = "inf01_clubman"
units[C.barracks] = {31}
classes[club], classes[spear] = {data_cost={food=30,iron=30}}, {data_cost={food=30,iron=30}}
tech[club] = {epoch=0, producers={C.barracks}}
tech[spear].producers = {C.barracks}
queued.army = {groups={{slots={{c=club, asked=true}, {c=club}}}}}
R.begin_step(view)
P.request_unit(view, queued, club, 6)
local um = U.state(queued)
assert(um.waiting[club] == 6)
view.epoch, view.era = 1, ERA.stone
tech[spear].producible = true
P.stone(view, queued)
assert(um.waiting[club] == 1 and um.waiting[spear] == 5)
assert(um.req[1][1].n == 1 and um.req[2][1].n == 5)
assert(R.state(queued).needs.food == 180 and R.state(queued).needs.iron == 180)
local orders = {}
function P.request_unit(_, _, class, n) orders[#orders + 1] = {class, n} end
P.stone(view, m)
assert(orders[1][1] == spear and orders[1][2] == 3 and m.cp.favorite_land == spear)
assert(P.save_wood(view, m, C.house) and not P.save_wood(view, m, C.dock))
assert(P.save_wood(view, m, C.settlement) and P.save_wood(view, m, C.town_center))
assert(not P.save_wood(view, m, C.barracks))
view.stock.food, view.stock.iron, view.stock.gold = 0, 0, 0
assert(not P.can_afford(view, m, {wood=100}, 1, C.house))
assert(P.can_afford(view, m, {wood=50}, 3, boat))
assert(not P.can_afford(view, m, {wood=50}, 9, boat), "the first fleet still pays full cost")
m.t.waterless = true
assert(not P.save_wood(view, m, C.house))
m.t.waterless = false
view.time = view.time + 300000
assert(not P.save_wood(view, m, C.house))
units[C.dock] = {2}
function U.in_production() return false end
local function fleet(have, coast)
    view.time = view.time + 10000
    view.boats = have
    P.opening_boats(view, m, function() return coast end)
end
fleet(0, 0)
fleet(0, 6)
fleet(11, 10)
fleet(12, 10)
assert(#orders == 3 and orders[2][1] == boat and orders[2][2] == 3 and orders[3][2] == 1)

-- On 345 the fleet changed class at Imperial. All 17 boats still
-- counted toward the limit of 243 workers used by the army.
do
    local changes = {[0]=boat, [3]="s04_fishing_boat_bronze", [7]="s08_fishing_boat_imperial",
                     [10]="s11_fishing_boat_modern", [12]="s13_digital_fishing_boat"}
    local expected
    local old = units[C.citizen]
    units[C.citizen] = {}
    for i = 1, 226 do units[C.citizen][i] = i end
    for epoch = 0, 14 do
        view.epoch, view.era, view.boats = epoch, epoch, 17
        expected = changes[epoch] or expected
        assert(T.fishing_boat_class(epoch) == expected)
        R.begin_step(view)
        assert(U.workers(view, m) == 243)
        if epoch > 0 then
            local before = #orders
            fleet(17, 6)
            assert(#orders == before)
            fleet(11, 6)
            assert(#orders == before + 1 and orders[#orders][1] == expected and orders[#orders][2] == 1)
            orders[#orders] = nil
        end
    end
    units[C.citizen], view.epoch, view.era, view.boats = old, 1, ERA.stone, 0
    R.begin_step(view)
end

-- No return to a recently attacked fishing spot when another is safe.
local dock = {id=2, built=true, x=0, y=0}
records[2], records[3], records[4] = dock, {id=3, x=4, y=0, amount=10}, {id=4, x=24, y=0, amount=10}
rm.fish = {3, 4}
classes.ship = {category="ship"}
function ai.memory(q)
    assert(q.armed and q.enemy)
    return {{x=12,y=0,type="ship"}}
end
assert(R.find_fish(m, dock).id == 4)
rm.fish = {3}
assert(not R.find_fish(m, dock))
function ai.memory() return {} end
R.begin_step(view)
rm.fish = {4, 3}
local other = fresh()
R.state(other).fish = rm.fish
assert(R.find_fish(other, dock).id == 4, "ordinary fishing prefers fish away from docks")
assert(R.find_fish(m, dock).id == 3)
R.add_gatherers(3, 6)
assert(R.find_fish(m, dock).id == 4, "respect the near patch's capacity")
R.add_gatherers(4, 6)
assert(not R.find_fish(m, dock))

view.epoch, view.era = 2, ERA.copper
tech[C.university] = {epoch=2, producible=true, counts_toward_epoch=true}
classes[C.university] = {cost={wood=175, stone=50}}
view.threat_strength = 20
P.prepare_bronze(view, m)
assert(not B.is_queued(m, C.university))
view.threat_strength = 0
P.prepare_bronze(view, m)
assert(B.is_queued(m, C.university))
assert(P.save_materials(view, m, C.house, {wood=120}, 2))
assert(not P.save_materials(view, m, C.university, {wood=350}, 1))
assert(not P.save_materials(view, m, spear, {food=24,iron=24}, 3))
view.threat_strength = 20
assert(not P.save_materials(view, m, C.house, {wood=120}, 2))
view.threat_strength, view.time = 0, view.time + 180000
assert(P.save_materials(view, m, C.house, {wood=120}, 2))
-- The request doesn't slide when the planner tries again. A threat or
-- a foundation frees the wood and stone even before the five minutes.
local expiry = m.spears.university_until
assert(expiry == view.time + 120000)
P.prepare_bronze(view, m)
assert(m.spears.university_until == expiry)
view.time = expiry - 1
local prior = view.stock
view.stock = {wood=215, stone=60}
assert(not P.save_materials(view, m, C.house, {wood=40, stone=10}, 1))
assert(P.save_materials(view, m, C.house, {wood=41}, 1))
assert(P.save_materials(view, m, C.house, {stone=11}, 1))
view.threat_strength = 1
assert(not P.save_materials(view, m, C.house, {wood=41}, 1))
view.threat_strength, units[C.university] = 0, {71}
R.begin_step(view)
assert(not P.save_materials(view, m, C.house, {wood=41}, 1))
view.stock, view.time, units[C.university] = prior, expiry, nil
R.begin_step(view)
assert(not P.save_materials(view, m, C.house, {wood=120}, 2))

-- Check the first builders and the one-tower limit without any purchases.
view.epoch, view.era = 0, ERA.prehistoric
local tower = T.tower_class(0)
units[C.citizen] = {}
R.begin_step(view)
for i = 1, 12 do
    units[C.citizen][i] = 100 + i
    assert(P.defer_building(view, m, tower) == (i < 10))
    assert(P.defer_building(view, m, C.barracks) == (i < 12))
end
units[tower] = {14}
assert(P.defer_building(view, m, tower) and P.defer_building(view, m, C.temple))
assert(not P.defer_building(view, m, C.settlement))

-- Prefer a newly scouted mine near storage over a distant active one.
-- The scout cannot authorize work outside the claim or inside danger.
records[1] = {id=1, type=C.capitol, x=76, y=72, built=true}
records[7] = {id=7, kind="iron", x=58, y=72, amount=100}
records[8] = {id=8, kind="iron", x=80, y=72, amount=100}
rm.centres = {{active=true, u={7}}, {active=false, u={8}}}
local blocked = false
function ai.reach(_, _, x) return not blocked or x ~= 80 end
local function mine()
    R.begin_step(view)
    return R.find_resource_target(view, m, "iron", {x=76, y=72}, false, true)
end
assert(mine().id == 8)
blocked = true
assert(mine().id == 7)
blocked = false
rm.danger = {{x=80, y=72}}
assert(mine().id == 7)
rm.danger = {}
view.epoch, view.era = 1, ERA.stone
assert(mine().id == 7, "inactive mines only in Prehistoric")
rm.centres[2].active = true
assert(mine().id == 8)
-- In one cluster the first legal mine has a longer haul. Check
-- delivery distance for the other deposits in the cluster too.
records[7].x = 83
rm.centres = {{active=true, u={7,8}}}
assert(mine().id == 8)
blocked = true
assert(mine().id == 7)
blocked = false
view.epoch, view.era = 2, ERA.copper
assert(mine().id == 7, "ordinary selection resumes in Copper")
view.epoch, view.era, records[8].x, records[7].amount = 0, ERA.prehistoric, 103, 0
assert(not mine())

-- When the iron crew fled on 284, an order for nine citizens and
-- two Barracks queues consumed the resources saved for Copper.
local town = fresh()
town.spears, town.t.personality.claim_needed = {}, true
view.epoch, view.era, view.stock = 1, ERA.stone, {food=1613, wood=12715, stone=80, gold=1785, iron=745}
R.begin_step(view)
local lists = R.state(town).lists
lists.iron = {}
R.class_of(spear).category = "soldier"
local crew, share = 132, 1000
local producers = {{queue=0}, {queue=0}}
function U.workers() return crew end
function P.reserve_share() return share, {food=1584, iron=844, gold=844} end
function U.producers() return producers end
local function train(class, n)
    local price = class == spear and {food=30, iron=30} or {food=50}
    return P.can_afford(view, town, price, n, class)
end
assert(not train(C.citizen, 9) and not train(spear, 3))
assert(train(C.citizen, 2) and train(spear, 2), "two producers can train immediately")
producers[1].queue = 1
assert(not train(C.female_citizen, 2) and not train(spear, 2))
producers[2].queue = 1
assert(not train(spear, 1), "don't prepay another defender from the reserve")
view.stock.food = 1700
assert(train(C.citizen, 2) and not train(C.citizen, 3), "surplus food can still fund a queue")
view.stock.food, crew = 1613, 74
assert(train(C.citizen, 9), "the initial workforce comes first")
crew, view.epoch, view.era = 132, 2, ERA.copper
assert(train(C.citizen, 9) and train(spear, 10), "keep the Copper exception")
view.epoch, view.era, share = 1, ERA.stone, 900
assert(train(C.citizen, 9), "wait for the full advance request")
share, lists.iron, producers[1].queue = 1000, {7}, 0
assert(not train(spear, 1) and not train(C.citizen, 1), "restored mining protects the reserve")
lists.gold, view.stock.gold = {}, 30
assert(train(spear, 3) and train(C.citizen, 9), "a gold shortage alone should not interrupt production")
lists.iron = {}
assert(train(spear, 1) and not train(spear, 2), "still protect iron if both crews leave")
view.stock.iron = 844
assert(train(spear, 3), "the iron requirement is already covered")

print("Classic spear opening checks passed")
