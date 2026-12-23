-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local function d2(x, y, a, b)
    return (x - a)^2 + (y - b)^2
end

package.loaded["classic_lua.resource"] = {
    d2 = d2,
    state = function(memory) return memory.rm end,
    add_idle = function() end,
    add_idle_batch = function() end,
    drops = function() return {} end,
}
local units = {
    [1] = {id=1, player=2, x=1, y=1, category="citizen", hp=100, attack=1},
    [2] = {id=2, player=2, x=2, y=1, category="citizen", hp=100, attack=1},
    [3] = {id=3, player=3, x=1, y=2, category="soldier", hp=100, attack=1},
}
local residents, orders, soldiers = {1}, {}, {}
ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    unit = function(id) return units[id] end,
    units = function(q)
        return q.category == "citizen" and residents or q.category == "soldier" and soldiers or {}
    end,
    seen = function() return {3} end,
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    move = function(ids, _, _, options)
        assert(options.forced)
        orders[#orders+1] = "run " .. table.concat(ids, ",")
    end,
    attack = function(ids, target)
        assert(target == 3)
        orders[#orders+1] = "fight " .. table.concat(ids, ",")
    end,
}

local M = dofile("data/ai/classic_lua/militia.lua")
local function start()
    residents = {1}
    return {me=2, town_x=30, town_y=1, t={personality={militia=true}}, rm={}}
end

local function hit(memory, time, enemy_hp, expected)
    orders = {}
    units[3].hp = enemy_hp
    M.on_events(memory, {{kind="attacked", unit=1, attacker=3}}, time)
    local result = table.concat(orders, ";")
    assert(result == expected, time .. " expected " .. expected .. ", got " .. result)
end

local m = start()
hit(m, 0, 100, "run 1")
hit(m, 4000, 25, "")
hit(m, 8000, 40, "fight 1")
hit(m, 12000, 100, "run 1")

m = start()
hit(m, 0, 100, "run 1")
hit(m, 8000, 60, "")
hit(m, 12000, 60, "fight 1")

m = start()
hit(m, 0, 100, "run 1")
residents = {1, 2}
hit(m, 4000, 60, "fight 2")

-- A second real retreat resets the hold. A fresh assessment with favorable
-- odds must not interrupt that hold.
m = start()
hit(m, 0, 100, "run 1")
hit(m, 4000, 100, "run 1")
hit(m, 8000, 25, "")
hit(m, 12000, 40, "fight 1")

m = start()
m.rm = {danger={{x=1,y=1}}, lists={food={1}}}
package.loaded["classic_lua.resource"].RES = {"food"}
M.flee({time=100, town_x=30, town_y=1}, m)
hit(m, 4100, 25, "")
hit(m, 8100, 25, "fight 1")

-- The two equally near soldiers arrive in reverse ID order. Only
-- dispatched soldiers should be withheld from regular group orders.
soldiers = {6, 5, 4}
for _, id in ipairs(soldiers) do
    units[id] = {id=id, player=2, category="soldier", hp=100, attack=1,
        x=id == 6 and 9 or 2, y=1}
end
m = start()
m.cp = {epoch=2, era=ERA.copper}
hit(m, 0, 100, "fight 4,5")
assert(m.militia.fight[4] == 20000 and m.militia.fight[5] == 20000)
assert(m.militia.fight[6] == nil)
hit(m, 4000, 300, "fight 4,5,6")
assert(m.militia.fight[6] == 24000)

m = start()
m.cp = {epoch=1, era=ERA.stone}
hit(m, 0, 100, "fight 6,5,4")

-- Optional first argument selects the staged soldier-only trial.
local breach = arg and arg[1] == "--breach"
if arg and arg[1] and not breach then
    M = dofile(arg[1])
    soldiers = {4}
    units[4].range, units[1].range = 500, 500
    units[7] = {id=7, player=3, x=1, y=3, category="soldier", hp=1, attack=1}
    ai.seen = function() return {3, 7} end
    ai.attack = function(ids, target)
        orders[#orders+1] = target .. ":" .. table.concat(ids, ",")
    end
    local function defend(epoch, near_hp, far_hp, expected)
        local memory = start()
        memory.cp = {epoch=epoch, era=epoch}
        units[7].hp = far_hp
        hit(memory, 0, near_hp, expected)
    end
    -- Both defenders are needed. The soldier can finish the farther raider,
    -- but the citizen stays on the nearest even if its HP is already reserved.
    defend(2, 40, 1, "3:1;7:4")
    defend(2, 1, 40, "3:4,1")
    defend(1, 40, 1, "3:4,1")
    units[4].range = 100
    defend(2, 40, 1, "3:4,1")
end


-- Preserve list identity, survivor order and the last position of repeated IDs.
package.loaded["classic_lua.tune"] = {C = {}}
local resources = dofile("data/ai/classic_lua/resource.lua")
for _, ids in ipairs({{}, {2}, {2, 5, 3, 9, 2}, {1, 2, 3, 4, 5, 6}}) do
    local function roster()
        return {lists={idle={2, 4}, food={1, 3, 5}, wood={6}, iron={}}}
    end
    local actual, expected = roster(), roster()
    local idle = actual.lists.idle
    for _, id in ipairs(ids) do resources.add_idle(expected, id) end
    resources.add_idle_batch(actual, ids)
    assert(actual.lists.idle == idle)
    for key, list in pairs(expected.lists) do
        assert(table.concat(actual.lists[key], ",") == table.concat(list, ","))
    end
end

-- A dense town under attack. Use the real resource lists so an untouched
-- worker must keep both the job and the reservation on its patch.
package.loaded["classic_lua.resource"] = resources
resources.unit = ai.unit
M = dofile("data/ai/classic_lua/militia.lua")
local attackers, moves, screen
ai.seen = function() return attackers end
ai.units = function(q)
    if q.category == "citizen" then return residents end
    if q.category == "soldier" then return {900} end
    return {901}
end
ai.can_hurt = function() return true end
ai.reach = function() return true end
ai.attack = function(ids, target)
    assert(#ids == 1 and ids[1] == 900 and target == 501)
    screen = screen + 1
    return "ok", nil, 1
end
ai.move = function(ids, x, y, options)
    assert(#ids > 0 and options.forced and x == 36 and y == 20)
    moves[#moves + 1] = table.concat(ids, ",")
end

local function raid(count, epoch, deathmatch, builder, foes)
    local memory = start()
    memory.town_x, memory.town_y = 36, 20
    memory.cp, memory.t.deathmatch = {epoch=epoch, era=epoch}, deathmatch
    memory.rm = nil
    local rm = resources.state(memory)
    rm.mine_orders = {}
    residents, attackers, moves, screen = {}, {}, {}, 0
    for id = 1, count do
        units[id] = {id=id, player=2, x=26, y=20, category="citizen", action="gather", hp=100, attack=1}
        residents[id], rm.lists.iron[id], rm.mine_orders[id] = id, id, true
    end
    units[1].x = 20
    units[2].x = 17                         -- three tiles from melee
    units[3].x, units[3].y = 20, 18         -- seven from a five-tile bow
    units[4].x = 24                         -- four from the hit, outside weapon reach
    units[5].x = 25
    if builder then
        units[1].action = "build"
        units[2].inside, units[3].inside = 99, 99
    end
    for i = 1, foes or 5 do
        local id = 500 + i
        attackers[i] = id
        units[id] = {id=id, player=3, x=14, y=20, category="soldier", hp=1000, attack=100}
    end
    units[502].x, units[502].y, units[502].range = 20, 11, 500
    units[900] = {id=900, player=2, x=30, y=20, category="soldier", hp=100, attack=1}
    M.on_events(memory, {{kind="attacked", unit=1, attacker=501}}, 1000)
    assert(screen == 1 and memory.militia.fight[900] == 13000)
    return memory
end

local dense = raid(20, 2)
assert(#moves == 1 and moves[1] == "1,2,3")
assert(dense.militia.home_evacuation == 1000 and not dense.militia.retreat[4])
assert(table.concat(dense.rm.lists.idle, ",") == "1,2,3")
assert(not dense.rm.mine_orders[3] and dense.rm.mine_orders[4])
assert(resources.danger_at(dense, 30, 20) and not resources.danger_at(dense, 31, 20))
M.flee({time=2000, town_x=36, town_y=20}, dense)
assert(#moves == 2 and moves[2] == "4")
assert(not dense.rm.mine_orders[4] and dense.rm.mine_orders[5])
-- Old saves have no explicit radius. Overlapping zones still apply.
table.insert(dense.rm.danger, {x=17, y=20, t=1000})
M.flee({time=3000, town_x=36, town_y=20}, dense)
assert(#moves == 3 and moves[3] == "5")

local original_print, zone = print
print = function(line)
    if line:find("classic_lua militia.zone ", 1, true) == 1 then zone = line end
end
local empty = raid(23, 2, false, true)
assert(zone == "classic_lua militia.zone at=20,20 source=militia flee=4")
assert(#moves == 0 and not empty.militia.retreat)
assert(empty.militia.home_evacuation == 1000 and resources.danger_at(empty, 20, 20))
for _, args in ipairs({{19, 2}, {20, 1}, {20, 2, true}, {201, 2, false, false, 60}}) do
    local all = raid(table.unpack(args))
    assert(#moves == 1 and moves[1] == table.concat(residents, ","))
    assert(not all.rm.danger[1].flee_radius2)
end

-- A boat hit near town can recall land gatherers even without a militia order.
local function naval_zone(x, epoch, deathmatch)
    local memory = start()
    memory.town_x, memory.town_y = 36, 20
    memory.cp, memory.t.deathmatch = {epoch=epoch, era=epoch}, deathmatch
    memory.t.personality.naval_flee = true
    units[901] = {id=901, player=2, x=x, y=20, category="boat"}
    units[902] = {id=902, player=3, x=x, y=15, category="ship"}
    M.on_events(memory, {{kind="attacked", unit=901, attacker=902}}, 1000)
    return memory.rm.danger[1].flee_radius2
end
assert(naval_zone(28, 2) == 16)
assert(zone == "classic_lua militia.zone at=28,20 source=naval flee=4")
assert(not naval_zone(27, 2) and not naval_zone(28, 1) and not naval_zone(28, 2, true))
assert(zone == "classic_lua militia.zone at=28,20 source=naval flee=8")
print = original_print
print("Classic targeted withdrawals passed")

-- The fallback for a raid in town is the farthest completed drop.
-- Attackers approach from the west. Test the real withdrawal order,
-- including the choice of the group before picking its destination.
local function escape(sites, opts)
    opts = opts or {}
    local memory = start()
    memory.town_x, memory.town_y = 40, 40
    memory.cp, memory.t.deathmatch = {epoch=opts.epoch or 2, era=opts.epoch or 2}, opts.deathmatch
    memory.t.personality.militia_towers = opts.tower
    memory.rm = nil
    resources.state(memory).danger = opts.danger
    residents, attackers = {}, {}
    local count = opts.count or 20
    for i = 1, count + 2 do
        residents[i] = i
        units[i] = {id=i, player=2, x=40, y=40, category="citizen", action="gather", hp=100, attack=1}
    end
    units[count+1].action, units[count+2].inside = "build", 991
    if opts.safe then units[count].x = 45 end
    for i = 501, 500 + (opts.foes or 5) do
        attackers[#attackers + 1] = i
        units[i] = {id=i, player=3, x=37, y=40, category="soldier", hp=1000, attack=100}
    end
    units[901] = {id=901, player=2, x=40, y=50, category="building", type="tower", hp=500, attack=10}
    ai.units = function(q)
        if q.category == "citizen" then return residents end
        if q.category == "building" then return {901} end
        return {}
    end
    ai.seen = function(q)
        if q.player == 3 then return attackers end
        assert(q.enemy and q.armed and q.near[3] == 8 and q.limit == 1)
        return q.near[1] == opts.enemy and {999} or {}
    end
    ai.reach = function(x, y, a)
        assert(x == 40 and y == 40)
        return a ~= opts.island
    end
    resources.drops = function(food)
        assert(not food and not opts.tower)
        return sites
    end
    local destination
    ai.move = function(ids, x, y, options)
        local expected = opts.expected or (opts.safe and count - 1 or count)
        assert(not destination and options.forced and #ids == expected)
        for i, id in ipairs(ids) do assert(id == i) end
        destination = x .. "," .. y
    end
    M.on_events(memory, {{kind="attacked", unit=1, attacker=501}}, 1000)
    return destination
end
local west, east = {x=10, y=40, built=true}, {x=52, y=40, built=true}
local far = {x=65, y=40, built=true}
assert(escape({west, east}) == "52,40")
assert(escape({west, east}, {safe=true}) == "10,40")
assert(escape({west, east}, {epoch=1}) == "10,40")
assert(escape({west, east}, {deathmatch=true}) == "10,40")
assert(escape({west, east}, {tower=true}) == "40,50")
assert(escape({east, far}) == "65,40")
assert(escape({east, far}, {island=65}) == "52,40")
assert(escape({west, east}, {island=52}) == "10,40")
assert(escape({west, east}, {enemy=52}) == "10,40")
assert(escape({west, east}, {danger={{x=52, y=49, t=900}}}) == "10,40")
assert(escape({west, far, {x=50, y=40, built=true}, {x=51, y=40, built=false}}) == "10,40")
assert(escape({west, far, {x=64, y=40, built=true}}) == "64,40")
assert(escape({west, {x=55,y=40,built=true}, east, {x=51,y=45,built=true}}) == "52,40")
assert(escape({west, {x=45,y=52,built=true}, {x=52,y=45,built=true}}) == "45,52")
print("Classic withdrawal destinations passed")

if breach then
    -- Run the same case against the normal script and both prepared
    -- trials. One filters the group, the other changes the destination.
    for _, policy in ipairs({"control", "innerpull", "inneraway"}) do
        if policy ~= "control" then
            M = dofile(assert(arg[2]) .. "/" .. policy .. "/classic_lua/militia.lua")
        end
        local function check(count, foes, active, epoch, deathmatch)
            local pulled = active and policy == "innerpull"
            local dest = active and policy == "inneraway" and "52,40" or "10,40"
            assert(escape({west, east}, {count=count, foes=foes, epoch=epoch, deathmatch=deathmatch,
                safe=true, expected=pulled and count - 1 or count}) == dest)
        end
        check(4, 19, false)
        check(5, 19, true)
        check(10, 19, true)
        check(19, 26, true)
        check(10, 10, false)
        check(10, 19, false, 1)
        check(10, 19, false, 2, true)
        assert(escape({west, east}, {foes=25}) == "52,40")
    end
    print("Classic outnumbered withdrawal checks passed")
end
