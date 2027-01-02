-- From the repo root with Lua 5.5. Allow a staged AI tree for preflight.
local root = arg[1] or "data/ai"
package.path = root .. "/?.lua;data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local MIL = require("classic_lua.militia")
local G = require("lib.groups")
local A = require("classic_lua.army")

local function keys(t)
    local out = {}
    for k in pairs(t) do out[#out + 1] = k end
    table.sort(out)
    return out
end

-- Seed 30. The straight segment from the town misses the guard tower.
-- The actual worker crosses (45,42) with a move order and no target.
local mine = {id=184, kind="gold", x=26, y=50, amount=500}
local other = {id=185, kind="iron", x=27, y=50}
local tower = {id=9, x=42, y=42, type="b_guard_tower_copper", player=3, category="building", range=400}
local worker = {id=1, x=45, y=42, action="move", category="citizen"}
local home = {x=43, y=70}
local function miners()
    local m = {me=2, t={personality={}}, allies={[4]=true}}
    local units = {[1]=worker, [9]=tower, [184]=mine}
    R.begin_step{time=1000}
    ai = {
        gather=function() return "ok" end,
        gatherers=function() return {} end,
        unit=function(id) return units[id] end,
        tile=function() return {visible=false} end,
        seen=function() return {} end,
        units=function() return {} end,
    }
    assert(R.send_to_gather(m, 1, mine))
    return m, units
end

do
    local m, units = miners()
    R.note_tower(m, tower, 1000)
    assert(not R.tower_risk(m, home, mine))
    ai.gather = function() return "failed" end
    assert(not R.send_to_gather(m, 1, other))
    units[1] = nil
    MIL.on_events(m, {{kind="died", type="citizen", unit=1, killer=9}}, 2000)
    assert(R.tower_risk(m, home, mine) and R.tower_risk(m, nil, mine))
    assert(not R.tower_risk(m, home, other) and not m.rm.mine_orders[1])
    R.note_tower(m, tower, 3000)
    R.begin_step{time=601999}
    assert(R.tower_risk(m, home, mine), "unrelated hit must not shorten the warning")
    R.begin_step{time=602000}
    assert(not R.tower_risk(m, home, mine), "retry after ten minutes")
end

do
    local m, units = miners()
    MIL.on_events(m, {{kind="attacked", unit=1, attacker=9}}, 2000)
    assert(R.tower_risk(m, home, mine))
    local view = {time=3000, town_x=43, town_y=70}
    units[9] = nil
    MIL.flee(view, m)
    assert(R.tower_risk(m, home, mine), "fog is not proof of destruction")
    view.time = view.time + 10000
    ai.tile = function() return {visible=true} end
    units[10] = {id=10, x=42, y=42, type="b_guard_tower_iron", player=3, category="building", range=600}
    ai.seen = function(q)
        assert(q.enemy and q.category == "building" and q.near[1] == 42)
        return units[10] and {10} or {}
    end
    MIL.flee(view, m)
    assert(R.tower_risk(m, home, mine) and m.worker_towers[1].id == 10 and m.worker_towers[1].radius == 7)
    units[10] = nil
    view.time = view.time + 10000
    MIL.flee(view, m)
    assert(not R.tower_risk(m, home, mine), "reopen after scouting the tower gone")
end

do
    local m = miners()
    R.note_tower(m, tower, 1000, 1, worker)
    m.worker_towers[1].answered = true
    assert(R.send_to_gather(m, 1, other))
    R.note_tower(m, tower, 20000, 1, worker)
    assert(m.worker_towers[1].answered, "a continuous warning allows a single response")
    R.begin_step{time=601000}
    assert(not R.tower_risk(m, home, mine) and R.tower_risk(m, home, other), "independent route timers")
    R.note_tower(m, tower, 615000)
    R.begin_step{time=620000}
    assert(not R.tower_risk(m, nil, other), "ordinary sightings do not renew a blocked mine")
    R.note_tower(m, tower, 621000, 1, worker)
    assert(not m.worker_towers[1].answered, "new warning after the old one expires")
end

do
    for _, action in ipairs({"build", "gather"}) do
        local m = miners()
        R.note_tower(m, tower, 1000, 1, {action=action, target=185})
        assert(not m.rm.mine_orders[1] and not R.tower_risk(m, home, mine), "obsolete job")
    end
end

do
    local m = miners()
    assert(R.send_to_gather(m, 1, other))
    R.note_tower(m, tower, 1000, 1, worker)
    assert(R.tower_risk(m, home, other) and not R.tower_risk(m, home, mine))
    R.add_idle(m.rm, 1)
    assert(not m.rm.mine_orders[1])
    assert(R.send_to_gather(m, 1, mine) and R.send_to_gather(m, 2, mine))
    R.add_idle_batch(m.rm, {1, 2})
    assert(not next(m.rm.mine_orders))
    assert(R.send_to_gather(m, 1, mine))
    R.refresh_lists(m)
    assert(not next(m.rm.mine_orders))
end

do
    local m, units = miners()
    R.note_tower(m, tower, 1000)
    units[2] = {id=2, x=44, y=42, action="move", category="citizen"}
    local moves = 0
    ai.units = function() return {1, 2} end
    ai.reach = function() return true end
    ai.move = function(ids, x, y, opts)
        assert(#ids == 1 and ids[1] == 1 and opts.forced and x == home.x and y == home.y)
        moves = moves + 1
    end
    MIL.flee({time=2000, town_x=home.x, town_y=home.y}, m)
    assert(moves == 1 and not m.rm.mine_orders[1] and R.tower_risk(m, home, mine))
    -- Recheck the destination on landing, even if it was safe at embarkation.
    local N = require("lib.navy")
    local ferry = require("classic_lua.ferry")
    N.landing_step = function() return "landed", {1} end
    m.ferry = {trip={far=184, busy={[1]=true}, L={soldiers={1},state="unload"}}}
    ai.gather = function() error("sent a landed worker back to an unsafe mine") end
    ferry.step({time=3000}, m)
    assert(not m.ferry.trip and m.rm.lists.idle[1] == 1)
end

local view = {epoch=1, era=require("lib.era").stone, time=61000, town_x=0, town_y=0, claim_range=10}
local soldier = {id=11, player=1, category="soldier", type="bow", x=10, y=10, hp=100, attack=6, range=500}
local target = {id=5, category="citizen", type="citizen", x=16, y=10}
local visible, armed, cover, stopped, attacked, released, moved
ai = {
    me=function() return 1 end,
    keys=keys, time=function() return view.time end,
    unit=function(id) return id == 1 and soldier or id == 5 and target or nil end,
    get=function(ids, fields)
        local cols = {}
        for _, field in ipairs(fields) do cols[field] = {} end
        for i, id in ipairs(ids) do
            local u = ai.unit(id)
            if u then
                for _, field in ipairs(fields) do cols[field][i] = u[field] end
            end
        end
        return cols
    end,
    class=function() return {attack=10, range=500} end,
    memory=function() return cover and {{x=22, y=10, type="tower"}} or {} end,
    seen=function(q)
        if q.armed then return armed and {5} or {} end
        return visible and not q.category and {5} or {}
    end,
    attack=function(ids, id) attacked = id end,
    move=function(ids, x, y, opts) moved = opts end,
    stop=function(ids) stopped = ids end,
    release=function(ids) released = ids end,
}
local function group(task)
    stopped, attacked, released, moved = nil, nil, nil, nil
    local a = {}
    local g = G.create(a, {task=task, role="raid", target=3, x=40, y=10, home_x=0, home_y=0})
    -- The pool id can precede an upgrade. ai.unit resolves it to id 11.
    g.units, g.state, g.raid_n, g.raid_sent = {1}, "moving", 1, 1000
    return a, g
end

do
    visible, cover = true, true
    for _, kind in ipairs({"citizen", "boat"}) do
        target.category = kind
        local a, g = group("raid")
        G.step(view, a)
        assert(not attacked and not stopped, "protected " .. kind)
        target.x = 15
        G.step(view, a)
        assert(attacked == 5, "outside the weapon radius plus one tile")
        -- A moving boat can enter cover and pass the fleet's target
        -- distance on the same step. Its old attack is still live.
        target.x, attacked = kind == "boat" and 18 or 16, nil
        soldier.action, soldier.target = "attack", 5
        G.step(view, a)
        assert(not attacked and stopped and stopped[1] == 11 and not g.aims[11], "cancel stale chase")
        target.x = 16
        soldier.action, soldier.target = nil, nil
    end
    target.category = "soldier"
    G.step(view, group("raid"))
    assert(attacked == 5, "allow close self-defence")
    target.category = "citizen"
    G.step(view, group("attack"))
    assert(attacked == 5, "ordinary attacks keep their orders")
    local a, g = group("raid")
    g.aims[11], G.committed[11] = 5, true
    soldier.action, soldier.target = "attack", 5
    G.step(view, a)
    assert(not stopped, "leave units assigned elsewhere alone")
    G.committed[11] = nil
    soldier.action, soldier.target = nil, nil
end

-- Exercise the real raid timer without running unrelated army production.
local raid_step = require("classic_lua.strategy").raid
local function retreat()
    view.time = 61000
    local a, g = group("raid")
    local m = {army=a}
    armed, visible, cover = true, false, false
    target.category, target.hp, target.attack = "soldier", 500, 50
    G.step(view, a)
    assert(g.task == "retreat" and moved and moved.forced)
    local function check(ms)
        view.time, a.spots_t = 61000 + ms, 61000 + ms
        raid_step(view, m)
    end
    check(0)
    assert(not stopped and not released and a.next_raid == 61000 + A.RAID.gap_ms)
    return a, g, check
end

do
    local a, g, check = retreat()
    armed = false
    check(5000)
    assert(not released)
    check(G.MOVE_MS)
    assert(released and not stopped and not a.groups[g.id] and a.next_raid == 121000)
end
do
    local a, g, check = retreat()
    check(G.MOVE_MS)
    assert(not released)
    check(A.RAID.gap_ms)
    -- (10,10) to the origin is just outside a fourteen-tile leg.
    -- An enemy is still in reach. Keep the original cooldown and
    -- issue the final retreat order before the pool takes over.
    assert(not released and not stopped and a.groups[g.id] == g)
    assert(g.direct_home_t == view.time and a.next_raid == 121000)
    moved = nil
    G.step(view, a)
    assert(moved and moved.forced and g.way_x == 0 and g.way_y == 0)
    soldier.x = 9
    check(A.RAID.gap_ms + A.RAID.check_ms)
    G.step(view, a)
    check(A.RAID.gap_ms + 2 * A.RAID.check_ms)
    assert(released and not stopped and not a.groups[g.id] and a.next_raid == 121000)
    soldier.x = 10
end
do
    soldier.x = 9
    local a, g, check = retreat()
    check(G.MOVE_MS)
    assert(not released)
    check(A.RAID.gap_ms)
    assert(released and not stopped and not a.groups[g.id] and a.next_raid == 121000)
    soldier.x = 10
end
do
    local a, g, check = retreat()
    soldier.x, soldier.y = 1, 1
    G.step(view, a)
    assert(g.task == "defend")
    check(5000)
    assert(stopped and released and not a.groups[g.id] and a.next_raid == 121000)
end

-- A tower can disclose an opponent before the town is known. Use only
-- reachable, exposed gather spots belonging to that opponent.
do
    view.time, view.enemies = 3000000, {{player=3, town_x=-1, town_y=-1}}
    local t = {x=42, y=42, player=3}
    local a = {gspots={[3]={{x=30, y=25, t=view.time}}}}
    local m = {army=a, worker_towers={t}}
    local pool = G.create(a, {task="defend", role="pool"})
    local function fill()
        for id = 1, 16 do pool.units[id] = id end
    end
    fill()
    ai.take = function() end
    ai.unit = function(id) return {id=id, player=1, category="soldier", x=3, y=2, hp=100, attack=6} end
    ai.class = function(kind) return {attack=kind == "tower" and 12 or 0} end
    local reachable, defended = true, false
    ai.reach = function() return reachable end
    ai.memory = function(q)
        if not defended then return {} end
        local buildings = {}
        for k = 1, math.min(q.limit or 9, 9) do
            buildings[k] = {type=k == 9 and "tower" or "farm"}
        end
        return buildings
    end
    local function step()
        view.time = view.time + A.RAID.check_ms
        a.spots_t = view.time
        raid_step(view, m)
        return G.role(a, "raid")
    end
    assert(not step(), "a tower sighting alone is insufficient")
    t.mine_until = view.time + A.RAID.check_ms
    assert(not step(), "expired warning")
    t.mine_until, t.player = view.time + 600000, 4
    assert(not step(), "wrong player")
    t.player, a.push_hold = 3, true
    assert(not step(), "do not interfere with a push")
    a.push_hold, reachable = false, false
    assert(not step(), "unreachable worksite")
    reachable, defended = true, true
    assert(not step() and not t.answered, "tower behind eight unarmed buildings")
    defended = false
    view.army_strength, view.threat_strength = 9600, 12000
    assert(not step() and not t.answered and #pool.units == 16, "keep the warning pending during a stronger home raid")
    view.threat_strength = 0
    local raid = step()
    assert(raid.same_land and raid.target == 3 and #raid.units == 14 and #pool.units == 2 and t.answered)
    raid.state = "arrived"
    assert(not step())
    fill()
    view.time = view.time + A.RAID.gap_ms
    assert(not step(), "one response per warning")
    t.answered = nil
    view.enemies[2] = {player=5, town_x=40, town_y=35}
    assert(step().target == 5 and not t.answered, "known town keeps priority")
end
