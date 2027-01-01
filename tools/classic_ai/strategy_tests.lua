-- Player strategy orders operations. Tactics get a specific target.
package.path = "data/ai/?.lua;" .. package.path
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
local S = require("classic_lua.strategy")
local A = require("classic_lua.army")
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local ERA = require("lib.era")
do
    local P = require("classic_lua.purchasing")
    local U = require("classic_lua.units")
    local price, tech, producers = U.cost, U.class_tech, U.producers
    local view = {income={food=300, iron=25, gold=30}, stock={iron=50000}}
    local classes = {"rider", "pike", "pike", "old", "guard"}
    function U.cost(name)
        assert(name ~= "guard", "the reserve stays home")
        if name == "rider" then return {gold=50, food=30} end
        return {food=30, iron=30}
    end
    function U.class_tech(_, name) return {producible=true, obsolete=name=="old"} end
    function U.producers(_, name, built)
        assert(built and name ~= "old")
        if name == "rider" then return {{id=1}, {id=2}} end
        return {{id=2}, {id=3}}
    end
    local seconds, sites, ready, metal = P.replacement(view, classes, 4)
    assert(seconds == 216 and sites == 3 and ready == 3 and metal == "iron")
    assert(S.push_margin(seconds, sites, ready, 4) == 125)
    assert(S.push_margin(240, 3, 2, 4) == 150)
    assert(S.push_margin(240, 2, 4, 4) == 150)
    assert(S.push_margin(241, 3, 4, 4) == 150)
    assert(S.push_margin(360, 3, 4, 4) == 150)
    assert(S.push_margin(361, 3, 4, 4) == 200 and S.push_margin(12, 1, 4, 4) == 200)
    view.income.iron = 23
    assert(P.replacement(view, classes, 4) == 235, "round the refill up")
    view.income.iron = 0
    seconds, sites, ready, metal = P.replacement(view, classes, 4)
    assert(seconds == nil and metal == "iron" and S.push_margin(seconds, sites, ready, 4) == 200)
    U.cost, U.class_tech, U.producers = price, tech, producers
end

-- Releasing a retreat must preserve forced walks. A pending withdrawal
-- from an old save gets a deadline on its first review, exactly once.
do
    local G = require("lib.groups")
    local view = {time=3000000, town_x=10, town_y=12, era=ERA.bronze}
    local a = {}
    function ai.time() return view.time end
    local g = G.create(a, {task="retreat", role="push", target=2})
    g.units, g.push_n, g.push_sent = {8,10,12}, 20, view.time-500000
    local m = {army=a}
    local released = 0
    function ai.stop() error("abandoned the walk home") end
    function ai.release(ids) released = released + #ids end
    assert(S.push(view, m) == "returning" and a.push_hold)
    local deadline = g.direct_home_t
    assert(deadline == view.time + 180000)
    view.time = deadline + 119999
    assert(S.push(view, m) == "returning" and g.direct_home_t == deadline and released == 0)
    view.time = view.time + 1
    assert(S.push(view, m) == "return_timeout")
    assert(released == 3 and not G.role(a, "push") and not a.push_hold)
    assert(a.next_push == view.time + A.PUSH.gap_ms and S.push(view, m) == "timer")
    assert(released == 3)
    ai.stop, ai.release, ai.time = nil, nil, nil
end

-- A retreat in contact still needs a commander for the way home.
-- The raid cooldown starts once, even if the handoff takes longer.
do
    local G = require("lib.groups")
    local start, gap = 3000000, A.RAID.gap_ms
    local view = {time=start, town_x=10, town_y=12, era=ERA.bronze}
    local seen, released = true, 0
    function ai.time() return view.time end
    function ai.stop() error("cancelled the retreat") end
    function ai.release(ids) released = released + #ids end
    function ai.seen(q)
        assert(q.enemy and q.armed and q.limit == 1 and q.near[3] == G.ENGAGE)
        return seen and {99} or {}
    end
    local function encounter(distance)
        local a = {}
        local g = G.create(a, {task="retreat", role="raid", target=2})
        g.units, g.raid_n, g.raid_sent = {1,2,3}, 4, start-90000
        g.x, g.y, g.cx, g.cy, g.way_t = 10, 12, 10+distance, 12, start
        local function review(elapsed)
            view.time, a.spots_t = start+elapsed, start+elapsed
            local status = S.raid(view, {army=a})
            assert(a.next_raid == start+gap)
            return status
        end
        seen, released = true, 0
        assert(review(0) == "returning" and not g.direct_home_t)
        return g, review
    end
    local g, review = encounter(G.LEG+1)
    assert(review(gap) == "returning" and released == 0)
    assert(g.direct_home_t == start+gap and g.way_t == 0)
    g.way_t = start+gap
    assert(review(gap+10000) == "returning" and g.way_t == start+gap)
    seen = false
    assert(review(gap+20000) == "released" and released == 3)
    g, review = encounter(G.LEG)
    assert(review(gap) == "released" and not g.direct_home_t)
    g, review = encounter(30)
    seen = false
    assert(review(G.MOVE_MS) == "released" and not g.direct_home_t)
    g, review = encounter(30)
    assert(review(gap) == "returning" and review(3*gap) == "released")
    assert(released == 3)
    ai.stop, ai.release, ai.time, ai.seen = nil, nil, nil, nil
end

local v = {time=100000, era=ERA.bronze, enemies={}}
local a = {damage={}, next_defense=0}
local b = {computer_aggression_k=0, attack_enemy_chance=0, attack_to_claim_resource_chance=0,
    attack_frequency_min=3, attack_frequency_max=3, attack_frequency_per_epoch_k=0,
    attack_frequency_floor=1, attack_frequency_ceiling=6}
local cp = {started=true, next_attack=50000, next_aid=85000, defense_enabled=true}
local m = {army=a, cp=cp, me=1, dispatch={time=v.time, logs={}},
    t={behavior=b, personality={}, epoch_start=0, epoch_end=14}}
local rolls, commands, files = {}, {}, {}
local players = {{id=5, enemy=true}, {id=3, enemy=true}, {id=1, me=true}, {id=2, ally=true}}
function ai.players() return players end
function ai.random(first, last) assert(first == 1 and last == 2) return 2 end
function T.random_k() return assert(table.remove(rolls, 1), "unexpected roll") end
function T.random(lo, hi) assert(lo == hi) return lo end
function T.attack_frequency_modifier_k() return 1000 end
function R.town() return 10, 10 end
function A.enemy_file(_, p) return {buildings=files[p] or {}} end
function A.attack_player(_, _, target) commands[#commands+1] = target end

files[5], files[3] = {{x=7,y=10}}, {{x=10,y=13}}
rolls = {700}
assert(S.attack_target(v, m, a) == 3, "a tied site must pick the lower player id")
assert(not S.attack_target(v, m, a, function() return false end), "no target should consume no roll")
rolls = {700}
assert(S.attack_target(v, m, a, function(id) return id == 5 end) == 5)
a.damage[5], rolls = 20, {300}
assert(S.attack_target(v, m, a) == 5)
players[2].human, rolls = true, {700, 700}
assert(S.attack_target(v, m, a) == 3)
players[2].human, a.damage, files = false, {}, {}
v.enemies, rolls = {{player=2,town_x=5}, {player=5,town_x=1}}, {300}
assert(S.attack_target(v, m, a) == 5, "ally must not enter a vacant target slot")
v.enemies, rolls = {}, {100}
assert(S.attack_target(v, m, a) == 3 and #rolls == 0)

-- A push must leave its home guard. Test the decision without moving
-- any unit, then verify the exact amount sent at the boundary.
do
    local ships = require("classic_lua.sea")
    local state, launched = {}, {}
    local roster = {}
    for i = 1, 23 do roster[i] = i end
    local view = {time=4000000, town_x=10, era=ERA.bronze, epoch=3, citizens=55}
    local forces = {groups={[1]={role="pool", units=roster}}}
    local memory = {army=forces, t={personality={}}, dispatch={time=view.time, logs={}}}
    function A.push_target() return {player=3, citizens_seen=40}, 20, 22 end
    local power = 80
    function A.push_candidates() return roster, {[20]=power,[#roster]=100}, {} end
    function A.resistance() return 10, 5 end
    function A.send_push(_, _, e, x, y, ids, n)
        assert(e.player == 3 and x == 20 and y == 22 and ids == roster)
        launched[#launched+1] = n
        return n
    end
    function A.observe_spots() end
    function ships.move() return state end
    function ships.land() launched[#launched+1] = "landing" end
    local reason, available, needed = S.push(view, memory)
    assert(reason == "reserve" and available == 19 and needed == 20 and #launched == 0)
    assert(not forces.push_hold, "a push without enough troops must not block the raid")
    -- With a reachable objective the reserve still permits a smaller raid.
    local old_muster, old_target, old_send = A.muster, A.raid_target, A.send_raid
    function A.muster(_, ids) for k, id in ipairs(roster) do ids[k] = id end return #ids end
    function A.raid_target() return {player=3} end
    function A.send_raid(_, _, _, ids) assert(#ids == 21) return 20 end
    view.threat_strength = 0
    local status, sent, expect = S.raid(view, memory)
    assert(status == "sent" and sent == 20 and expect == 14, "count only the accepted roster")
    do
        local G = require("lib.groups")
        local place, ready, x, y = G.raid_place, 9, 40, 30
        function G.raid_place() return x, y end
        function A.muster(_, ids)
            for i = 1, ready do ids[i] = i end
            return ready
        end
        local enemy = {player=3, town_x=40, town_y=30}
        local raiders = {role="pool", state="arrived", units={1,2,3,4,5,6,7,8,9,10}}
        local town = {army={groups={raiders}}, spears={}}
        local scan = {time=2000000, town_x=5, town_y=10, era=ERA.stone, threat_strength=0, enemies={enemy}}
        local function check(reason, have, need)
            scan.time = scan.time + A.RAID.check_ms
            local why, n, required = S.raid(scan, town)
            assert(why == reason and n == have and required == need)
        end
        check("muster", 9, 10)  -- one garrisoned
        ready = 10
        check("no_outpost", 10, 16)  -- only the town is known
        x, y = nil, nil
        check("no_outpost", 10, 16)
        scan.threat_strength, scan.army_strength = 1, 5
        check("muster", 10, 16)
        x, y, scan.threat_strength = 34, 22, 0
        function A.send_raid(_, _, _, ids, e, _, gx, gy)
            assert(#ids == 7 and e == enemy and gx == x and gy == y)
            return #ids
        end
        check("sent", 7, 7)
        G.raid_place = place
    end
    A.muster, A.raid_target, A.send_raid = old_muster, old_target, old_send
    view.time = view.time + A.PUSH.check_ms
    roster[24] = 24
    local P = require("classic_lua.purchasing")
    local quote = P.replacement
    memory.t.personality.demand_split = true
    function P.replacement(_, _, n) assert(n == 20) return 240, 3, 15, "iron" end
    power = 18
    assert(S.push(view, memory) == "strength" and not forces.push_hold)
    power, view.time = 19, view.time + A.PUSH.check_ms
    assert(S.push(view, memory) == "sent" and launched[1] == 20)
    P.replacement = quote
    assert(S.raid(view, memory) == "push" and #launched == 1)
    memory.dispatch.time, memory.dispatch.alert = view.time, view.time + 24000
    view.time = view.time + A.PUSH.check_ms
    assert(S.push(view, memory) == "home" and S.raid(view, memory) == "home")
    view.army_count = 24
    S.navy(view, memory)
    assert(#launched == 1)
    view.time, memory.dispatch.time = view.time + 25000, view.time + 25000
    S.navy(view, memory)
    assert(#launched == 2 and launched[2] == "landing")
end

-- A raid on the same opponent can be backed by another 48 troops
-- only while a separate guard is healthy and close enough to defend.
do
    local P = require("classic_lua.purchasing")
    local orig, query = P.replacement, ai.get
    local roster = {}
    for i = 1, 60 do roster[i] = i end
    local raid = {id=5, role="raid", target=3, task="raid", units={67}}
    local forces = {groups={[5]=raid}}
    local view = {time=4000000, town_x=10, town_y=10, era=ERA.bronze, epoch=3, citizens=55}
    local memory = {army=forces, t={personality={demand_split=true}}, dispatch={time=view.time, logs={}}}
    local pay, power, cover, shots = 360, 30, {}, 0
    for _, kind in ipairs({"x", "y", "attack", "hp", "hp_max"}) do cover[kind] = {} end
    for i=1,12 do
        cover.x[i], cover.y[i], cover.attack[i] = 30, 10, 5
        cover.hp[i], cover.hp_max[i] = 50, 100
    end
    function ai.get(stay)
        assert(#stay == 12 and stay[1] == 49 and stay[12] == 60)
        return cover
    end
    function P.replacement() return pay, 2, 48, "iron" end
    function A.push_target() return {player=3, citizens_seen=40}, 20, 22 end
    function A.push_candidates() return roster, {[48]=power, [60]=200}, {} end
    function A.resistance() return 10, 5 end
    function A.send_push(_, _, e, _, _, ids, n)
        assert(e.player == 3 and ids == roster and n == 48)
        shots = shots + 1
        return n
    end
    local function attempt(expect)
        view.time = view.time + A.PUSH.check_ms
        memory.dispatch.time = view.time
        assert(S.push(view, memory) == expect)
    end
    raid.target = 2
    attempt("raid")
    raid.target, raid.task = 3, "retreat"
    attempt("raid")
    raid.task, raid.units = "raid", {}
    attempt("raid")
    raid.units, pay = {67}, 361
    attempt("raid")
    pay, power = 360, 29
    attempt("raid")
    power, cover.hp[12] = 30, 49
    attempt("raid")
    cover.hp[12] = nil
    attempt("raid")
    cover.hp[12], cover.x[12] = 50, 31
    attempt("raid")
    cover.x[12], cover.attack[12] = 30, 0
    attempt("raid")
    cover.attack[12], roster[60] = 5, nil
    attempt("raid")
    roster[60], memory.dispatch.alert = 60, view.time + A.PUSH.check_ms + 1
    attempt("home")
    assert(shots == 0 and not forces.push_hold)
    attempt("sent")
    assert(shots == 1 and forces.push_hold)
    ai.get, P.replacement = query, orig
end

-- A fast replacement estimate lets the army accept a smaller
-- advantage. Keep twelve defenders only if both forces qualify.
do
    local P = require("classic_lua.purchasing")
    local original, query = P.replacement, ai.get
    local roster, kinds, strength = {}, {}, {[27]=125, [32]=155, [39]=200}
    for i=1,39 do roster[i], kinds[i] = i, "inf04_phalanx" end
    local guard = {x={}, y={}, hp={}, hp_max={}, attack={}}
    for k=1,12 do
        guard.x[k], guard.y[k] = 11, 10
        guard.hp[k], guard.hp_max[k], guard.attack[k] = 60, 100, 10
    end
    function ai.get(stay)
        assert(#stay == 12 and stay[1] == 28 and stay[12] == 39)
        return guard
    end
    local remaining, sent, towers = 3, nil, 80
    function P.replacement(_, classes, n)
        assert(classes == kinds and (n == 32 or n == 27))
        return 210, n == 27 and remaining or 4, n, "iron"
    end
    function A.push_target() return {player=3, citizens_seen=40}, 20, 22 end
    function A.push_candidates() return roster, strength, kinds end
    function A.resistance() return 100 - towers, towers end
    function A.send_push(_, _, _, _, _, ids, n)
        assert(ids == roster)
        sent = n
        return n
    end
    local view = {time=4000000, town_x=10, town_y=10, era=ERA.bronze, epoch=3, citizens=55}
    local function check(expect)
        local memory = {army={groups={}}, t={personality={demand_split=true}}, dispatch={time=view.time,logs={}}}
        sent = nil
        assert(S.push(view, memory) == "sent" and sent == expect)
    end
    check(27)
    strength[27] = 124
    check(32)
    strength[27], remaining = 125, 2  -- the last five used a third producer
    check(32)
    remaining, guard.hp[1] = 3, 49
    check(32)
    guard.hp[1], guard.x[12] = 60, 31
    check(32)
    guard.x[12], kinds[32] = 11, "gun_siege04_catapult"
    check(32)
    kinds[32], towers = "inf04_phalanx", 0
    check(32)
    towers, strength[32] = 80, 200
    check(32)
    ai.get, P.replacement = query, original
end

-- A raid at home must not consume the pending attack or skip movement.
local function note(name) return function() commands[#commands+1] = name end end
S.push, S.raid = note("push"), note("raid")
for _, name in ipairs({"form_reserve","fill_requests","update_groups","protect_wonders",
                       "support_towns","aid_allies","plan_aid","retaliate","naval_defense",
                       "space_defense","specials","move_groups","attack_wonder_racer"}) do
    A[name] = note(name)
end
function A.prepare() return a end
require("classic_lua.militia").counter_siege = note("counter")
require("classic_lua.sea").move = note("ships")
function S.beaten() end   -- (mop_tests.lua)
m.dispatch.alert = v.time + 24000
S.direct_forces(v, m)
assert(cp.next_attack == 50000 and m.dispatch.logs.attack)
assert(table.concat(commands, " ") == "counter push raid fill_requests update_groups support_towns aid_allies"
    .. " plan_aid retaliate naval_defense space_defense specials protect_wonders move_groups ships")
v.time, m.dispatch.time, commands, rolls = v.time+25000, v.time+25000, {}, {100}
S.direct_forces(v, m)
assert(commands[#commands-2] == 3 and commands[#commands-1] == "move_groups")
assert(cp.next_attack == v.time + 180000 and #rolls == 0)
commands = {}
S.direct_forces(v, m)
assert(table.concat(commands, " ") == "counter push raid fill_requests update_groups protect_wonders move_groups ships")
a.was_attacked = true
assert(S.order_attack(v, m, a) and commands[#commands] == "attack_wonder_racer")
-- Orders on land depend on the formation and the reserve. Observed
-- strength across the map does not make an empty home safe.
do
    local P = require("classic_lua.purchasing")
    local stock = {food=200, wood=0, iron=0, gold=0, stone=0}
    assert(P.eligible(stock, {}, nil, nil, false).workers)
    local ranks = {}
    for i = 1, 24 do ranks[i] = i end
    local g = {role="army", mission=2, phase="wait", units=ranks}
    local view = {era=ERA.copper, population_cap=600, town_x=2, town_y=1, army_count=40}
    assert(not S.column_need(view, {g}))
    g.phase = "gather"
    assert(not S.column_need(view, {g}))
    g.phase = "task"
    assert(S.column_need(view, {g}) == 24)
    assert(not S.column_need(view, {g, g}))
    g.sea = true
    assert(S.column_need(view, {g}) == 12)
    g.sea = nil
    assert(S.column_need({population_cap=50}, {}) == 5)
    local count, result = 0, false
    local structures
    function A.enemy_file(_, id) assert(id==5);return {buildings=structures} end
    function A.push_candidates() return ranks end
    local fort = true
    function R.known_fortification(id) return id == 5 and fort end
    function S.attack_target(_, _, _, filter)
        if not filter or filter(5) then return 5 end
    end
    function A.attack_player(_, _, target)
        assert(target == 5)
        count = count + 1
        return result
    end
    local healthy = 11
    function ai.get(ids)
        local u = {x={},y={},hp={},hp_max={},attack={}}
        for i = 1, #ids do
            u.x[i], u.y[i] = i == 13 and 23 or 22, 1
            u.hp[i], u.hp_max[i] = (i <= healthy or i == 13) and 50 or 49, 100
            u.attack[i] = i == 14 and 0 or 3
        end
        return u
    end
    for _, t in ipairs({1200000, 4800000}) do
        view.time, count, healthy, result = t, 0, 11, false
        local town = {cp={next_attack=t*2}, t={personality={demand_split=true}}, spears={},
                      dispatch={time=t, logs={}, alert=t+1}}
        local army = {groups={}}
        assert(S.plan_column(view, town, army) == "home")
        town.dispatch.alert, army.inspect_column = nil, nil
        assert(S.plan_column(view, town, army) == "guard")
        assert(count == 0)
        healthy, army.inspect_column = 12, nil
        structures, view.enemies = {}, {{player=5,town_x=20,town_y=30}}
        assert(S.plan_column(view, town, army) == "target" and count == 0)
        structures, army.inspect_column = {{x=20,y=30}}, nil
        assert(S.plan_column(view, town, army) == "capacity")
        assert(not town.cp.attack_started and count == 1)
        assert(S.march_size(12, 50) == 30 and S.march_size(12, 12) == 12)
        view.era, army.inspect_column = ERA.stone, nil
        S.order_attack(view, town, army)
        assert(town.cp.next_attack == t*2 and count == 1 and not army.inspect_column,
            "keep the established opening until Copper")
        view.era = ERA.copper
        town.t.era_end, army.inspect_column = ERA.bronze, nil
        assert(S.plan_column(view, town, army) == "target" and count == 1)
        fort, view.epoch, town.civ = false, 2, {advancing=true}
        local function plan(age, expected)
            view.enemies = {{player=7,epoch=6}, {player=5,epoch=age}}
            army.inspect_column = nil
            count = 1
            local state, have, need = S.plan_column(view, town, army)
            assert(state == expected and count == (expected == "bronze" and 1 or 2))
            if expected == "bronze" then assert(have == 12 and need == 12) end
            count = 1
        end
        plan(3, "bronze")
        plan(2, "capacity")
        plan(nil, "capacity")
        town.civ.advancing = false
        plan(3, "capacity")
        town.civ.advancing = true
        view.era, view.epoch = ERA.bronze, 3
        plan(4, "capacity")
        view.era, view.epoch = ERA.copper, 2
        town.t.era_end = ERA.copper
        plan(3, "capacity")
        fort = true
        result, army.inspect_column = {slots=ranks, units={}}, nil
        S.order_attack(view, town, army)
        assert(result.minimum == 12)
        assert(result.march_size == 16)
        assert(not result.breach, "a Copper end date cannot wait for a catapult")
        assert(army.operations.column.state == "ordered" and town.cp.attack_started)
        assert(town.cp.next_attack == 0 and count == 2)
        army.groups[1], army.inspect_column = g, nil
        healthy = 24
        assert(S.plan_column(view, town, army) == "guard" and count == 2)
        assert(S.guard_count(view, ranks) == 22)
        local calls, freed = 0, 0
        function ai.stop() calls = calls+1 end
        function ai.release() freed = freed+1 end
        function A.muster(g) return #g.units end
        local function release(n, phase, alarm)
            local units = {}
            for i = 1, n do units[i] = i end
            army.groups[2] = {id=2, mission=2, minimum=12, phase=phase, units=units, slots={}}
            town.army, town.dispatch.alert = army, alarm and t+1 or nil
            S.review_columns(view, town)
            assert(army.groups[1] == g)
            return army.groups[2] == nil
        end
        assert(release(3, "wait") and release(11, "gather"))
        assert(not release(12, "wait") and not release(12, "gather"))
        assert(release(24, "gather", true))
        assert(not release(3, "task", true))
        assert(calls == 3 and freed == 3)
    end
end
-- Complete the first field army from the pool only if the entire
-- group can depart and the healthy local guard still covers home.
do
    local function ids(lo, hi)
        local out = {}
        for i=lo,hi do out[#out+1]=i end
        return out
    end
    local gun = "gun_siege04_catapult"
    local g = {id=1, role="army", mission=2, phase="wait", state="arrived", units=ids(1,21),
        minimum=12, march_size=30, slots={{c="inf04_phalanx"}}}
    local pool = {id=2, role="pool", units=ids(101,110), aims={}}
    local guard = {id=3, role="army", mission=1, units=ids(111,122), aims={}}
    local a = {groups={g,pool,guard}}
    local view = {time=100, era=ERA.bronze, population_cap=600, town_x=10, town_y=10}
    local m = {spears=true, t={personality={demand_split=true}},dispatch={time=100},army=a}
    local guns, healthy, alarm, forwarded, injured, hidden, calls = 2, 122, false, false, false, false, 0
    function ai.me() return 1 end
    function ai.seen() return alarm and {700} or {} end
    function ai.get(units)
        local z = {id={},player={},type={},inside={},x={},y={},attack={},hp={},hp_max={},action={}}
        for i,id in ipairs(units) do
            z.id[i],z.player[i] = id,1
            z.type[i] = id <= guns and gun or "inf04_phalanx"
            z.inside[i] = hidden and id == 2 and 987 or nil
            z.x[i],z.y[i] = id>healthy and 31 or 30,10
            z.hp[i],z.hp_max[i],z.attack[i] = injured and id==105 and 49 or 50,100,10
            z.action[i] = id==101 and "attack" or "idle"
        end
        return z
    end
    local reserve_gun = false
    function A.push_candidates()
        local list,classes=ids(101,122),{}
        for i,id in ipairs(list) do classes[i]=reserve_gun and id==110 and gun or "inf04_phalanx" end
        return list,{},classes,forwarded and {[99]=101} or nil
    end
    function ai.take(t)
        calls = calls + 1
        assert(#t==9 and t[1]==102 and t[9]==110)
    end
    local function blocked()
        S.complete_column(view,m,a)
        assert(calls==0 and #pool.units==10 and #g.units==21)
    end
    m.dispatch.alert=110; blocked(); m.dispatch.alert=nil
    alarm=true; blocked(); alarm=false
    g.state="fighting"; blocked(); g.state="arrived"
    guns=1; blocked(); guns=2
    hidden=true; blocked(); hidden=false
    healthy=120; blocked(); healthy=122
    reserve_gun=true; blocked(); reserve_gun=false
    injured=true; blocked(); injured=false
    forwarded=true; blocked(); forwarded=false
    guard.mission,guard.phase=2,"task"; blocked(); guard.mission=1
    S.complete_column(view,m,a)
    assert(calls==1 and #g.units==30 and #pool.units==1 and pool.units[1]==101)
    assert(#guard.units==12 and #g.slots==1, "preserve assignments for the muster")
    S.complete_column(view,m,a)
    assert(calls==1)
    -- Three guns have waited without an escort while a raid returns.
    -- Lend twenty healthy fighters. One in combat and twelve on guard stay.
    local free, taken = 20, {}
    function A.push_candidates()
        local list, classes = ids(101,101+free), {}
        for i=1,12 do list[#list+1] = 130+i end
        for i=1,#list do classes[i] = "inf04_phalanx" end
        return list, classes, classes
    end
    function ai.take(t) taken = t end
    local function ready(n, artillery)
        free, guns, healthy, taken = n, artillery, 142, {}
        pool.units, guard.units, g.units = ids(101,101+n), ids(131,142), ids(1,artillery)
        g.march_size = 30
        S.complete_column(view,m,a)
        return #taken
    end
    assert(ready(19,3)==0 and g.march_size==30)
    assert(ready(20,2)==0 and g.march_size==30)
    assert(ready(20,3)==20 and #g.units==23 and g.march_size==23)
    assert(taken[1]==102 and taken[20]==121 and #guard.units==12 and #pool.units==1)
    assert(ready(27,3)==27 and #g.units==30 and g.march_size==30)
    assert(ready(28,2)==28 and #g.units==30)
end
-- Only strategy can hold a column at a completed rally. There is no
-- extra purchase and no second timer. An existing alarm cancels it
-- in review_columns before a departure decision.
do
    local epoch, get = ai.epoch, ai.get
    local now = 527000
    local v = {time=now, era=ERA.dark, epoch=4, threat_strength=0,
        stock={food=4000, gold=1800, iron=1900}, income={food=0, gold=100, iron=50}}
    local m = {rs={pending=5}, t={personality={demand_split=true}}}
    local gun = "gun_siege04_catapult"
    local types, inside = {gun, gun, "inf04_phalanx"}, {}
    local g = {id=12, units={101,102,103}, mission=2, march_size=30,
        state="arrived", breach=true, deadline=now+200000}
    local function ready() return S.column_ready(v, m, g) end
    function ai.epoch(n)
        assert(n==5)
        return {cost={food=4000, gold=2000, iron=2000}}
    end
    function ai.get(ids)
        assert(ids==g.units)
        return {type=types, inside=inside}
    end
    v.stock.gold = 1799
    assert(ready() and not g.waiting_for_middle)
    v.stock.gold = 1800
    assert(not ready() and g.waiting_for_middle==now)
    v.time, v.income.gold = now+5000, 50
    assert(not ready() and g.waiting_for_middle==now)
    v.income.gold = 49
    assert(ready() and not g.waiting_for_middle)
    v.income.gold = 50
    assert(ready(), "do not begin waiting with only four-minute coverage")
    v.income.gold = 100
    assert(not ready())
    m.rs.pending = nil
    assert(ready() and not g.waiting_for_middle)
    m.rs.pending = 5
    for k, x in pairs({state="fighting", deadline=v.time, sea=true, breach=false, mission=1}) do
        local old = g[k]
        g[k] = x
        assert(ready() and not g.waiting_for_middle)
        g[k] = old
    end
    inside[1] = 16
    assert(ready())
    inside[1], types[2] = nil, "gun_siege06_trebuchet"
    assert(ready())
    types[2] = gun
    v.stock.iron, v.income.iron = 1999, 0
    assert(ready())
    v.stock.iron = 2000
    assert(not ready())
    v.threat_strength = 1
    assert(ready())
    v.threat_strength, v.era = 0, ERA.bronze
    assert(ready())
    v.era, m.t.island = ERA.dark, true
    assert(ready())
    m.t.island, m.t.deathmatch = false, true
    assert(ready())
    ai.epoch, ai.get = epoch, get
end
print("Classic target selection, combat scheduling, home alert and recovery passed")
