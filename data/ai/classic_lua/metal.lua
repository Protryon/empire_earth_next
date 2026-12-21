-- A large raiding party can open up a working mine behind one tower.
-- Use sightings to choose the objective. Only commit to a fight when
-- both the building and the troops that can bring it down are there.
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local G = require("lib.groups")
local TAC = require("lib.tactics")
local C = T.C
local d2 = R.d2

local M = {}
local GUARD_MAX = 5

-- A miner has a melee attack too. Count a citizen as a defender
-- only while fighting. A new party wants a clear site, a guard
-- already there can handle one soldier.
local function defended_mine(site, holding)
    local n = 0
    local ids = ai.seen{enemy = true, armed = true, near = {site.x, site.y, G.TOWER_AVOID}, limit = 24}
    if #ids >= 24 then return true end
    for _, id in ipairs(ids) do
        local u = R.unit(id)
        if u and (u.category ~= "citizen" or u.action == "attack") then
            if not holding or u.category ~= "soldier" or n > 0 then return true end
            n = n + 1
        end
    end
    return false
end

local function breaker(kind)
    return kind == "inf02_sampson" or kind == "siege04_ram" or kind == "siege06_heavy_ram" or TAC.SIEGE[kind]
end

local function tower(u)
    return u.type:sub(1, 14) == "b_guard_tower_"
end

local function overlaps(site, target, other, radius)
    return d2(target.x, target.y, other.x, other.y) <= radius * radius
        or d2(site.x, site.y, other.x, other.y) <= radius * radius
end

local function isolated(site, target, towers)
    for _, other in ipairs(towers) do
        if other.id ~= target.id and overlaps(site, target, other, R.tower_radius(R.class_of(other.type))) then return false end
    end
    return true
end

-- A Settlement alone may have been abandoned. Look for two recent
-- contacts at the same patch. Skip crowded bases if enumerating
-- all known defences would run past the planning budget.
local function scan(view, player)
    if G.over_share(650) then return end
    local contacts = ai.memory{player = player, category = "citizen", since = view.time - 120000, limit = 96}
    if #contacts < 2 then return end
    local towers = ai.memory{enemy = true, buildings = true, armed = true, limit = 65}
    if #towers > 64 then return end
    local exposed, priority
    local best, score, target
    for _, kind in ipairs({"gold", "iron"}) do
        for _, id in ipairs(ai.resources{kind = kind, limit = 16}) do
            local u = R.unit(id)
            if u and (u.amount or 0) > 0 and R.gatherers(id) == 0 then
                local n = 0
                for _, c in ipairs(contacts) do
                    if d2(u.x, u.y, c.x, c.y) <= 9 then n = n + 1 end
                    if n >= 6 then break end
                end
                if n >= 2 and ai.reach(view.town_x, view.town_y, u.x, u.y) then
                    local defended = false
                    for _, b in ipairs(towers) do
                        local distance = d2(u.x, u.y, b.x, b.y)
                        if distance <= G.TOWER_AVOID ^ 2 then defended = true end
                        if b.player == player and tower(b) and distance <= G.TOWER_AVOID ^ 2
                                and isolated(u, b, towers) and ai.reach(view.town_x, view.town_y, b.x, b.y) then
                            local value = n * 600 - d2(view.town_x, view.town_y, b.x, b.y) - b.hp - 10 * distance
                            if not score or value > score then best, score, target = u, value, b end
                        end
                    end
                    if n >= 4 and not defended and not defended_mine(u, false) then
                        local value = n * 1200 - d2(view.town_x, view.town_y, u.x, u.y)
                        if not priority or value > priority then exposed, priority = u, value end
                    end
                end
            end
            if G.over_share(650) then return end
        end
    end
    return best, target, exposed
end

local function objective(view, player)
    local options = R.memo("raid_mines_" .. player, function()
        return {scan(view, player)}
    end)
    return options[1], options[2], options[3]
end

-- Check during formation and again while the current raid is out.
-- A short window lets an idle producer become available. No standing
-- request is left in the queue if the economy or epoch needs the stock.
local function opportunity(view, a, raid)
    if view.time < (a.mine_check or 0) then return end
    a.mine_check = view.time + 20000
    local pool = G.role(a, "pool")
    if not ((pool and #pool.units >= 9) or (raid and #raid.units >= 10)) then return end
    for _, e in ipairs(view.enemies or {}) do
        if objective(view, e.player) then
            a.train_until = view.time + 30000
            return
        end
    end
end

function M.prepare(view, memory, a, raid)
    opportunity(view, a, raid)
    if not a.train_until or view.time >= a.train_until or view.population_cap - view.population < 4 then return end
    for _, kind in ipairs({"siege06_heavy_ram", "siege04_ram", "inf02_sampson"}) do
        local t = U.class_tech(view, kind)
        if t and t.producible and not t.obsolete then
            local producers = U.producers(view, kind, true)
            if #producers > 0 then
                if #ai.units{type = kind} + (U.state(memory).waiting[kind] or 0) >= 2 or U.in_production(view, kind) then
                    a.train_until = nil
                    return
                end
                if not U.can_afford(view, memory, U.cost(kind), 1, kind) then return end
                for _, u in ipairs(producers) do
                    if u.queue == 0 and ai.train(u.id, kind, 1) == "ok" then
                        a.train_until, a.mine_check = nil, view.time + 120000
                        print(string.format("classic_lua metal.order class=%s", kind))
                        return
                    end
                end
                return
            end
        end
    end
end

local function escorts(view, a, ids, max)
    local n = 0
    for _, id in ipairs(ids) do
        local u = R.unit(id)
        if u and not u.inside and not G.committed[id] and breaker(u.type) then n = n + 1 end
    end
    if n >= 3 or #ids >= max then return n end
    -- Group membership is exclusive. G.add transfers these units
    -- from a waiting group when the raid starts.
    for _, group in ipairs(G.all(a)) do
        if group.role == "army" and group.phase == "wait" and not group.sea and not group.air then
            for _, id in ipairs(group.units) do
                if n >= 3 or #ids >= max then return n end
                local u = R.unit(id)
                if u and breaker(u.type) and not u.inside and not G.committed[id] and (u.action == "idle" or u.action == "move")
                        and d2(view.town_x, view.town_y, u.x, u.y) <= 30 * 30 then
                    ids[#ids + 1], n = id, n + 1
                end
            end
        end
    end
    return n
end

-- A ship already firing on the tower can support a land raid.
-- Keep the ship with its fleet, under its normal retreat orders.
local function bombardment(b)
    for _, id in ipairs(ai.units{category = "ship", near = {b.x, b.y, 16}, limit = 16}) do
        local u = R.unit(id)
        if u and u.action == "attack" and u.target == b.id and not u.inside and (u.attack or 0) > 0
                and d2(b.x, b.y, u.x, u.y) <= ((u.range or 0) // 100) ^ 2
                and ai.can_hurt(u.type, b.type) then return id end
    end
end

function M.plan(view, a, player, ids, raid)
    local site, b, exposed = objective(view, player)
    if site then
        local n = escorts(view, a, ids, raid.max)
        if n > 0 or bombardment(b) or (#ids >= 24 and b.hp <= 400) then
            return site, {id = b.id, x = b.x, y = b.y, siege = n, patch = site.id}
        end
    end
    -- A diversion to an exposed mine should leave a normal raiding
    -- party even if five soldiers stay behind to hold the patch.
    if exposed and #ids - GUARD_MAX >= raid.min - raid.keep
            and view.time >= (a.next_camp or 0) then return exposed end
end

-- Epoch upgrades can replace the building in place. Only follow
-- a visible replacement belonging to the same enemy at that tile.
local function visible(g, b)
    local u = ai.unit(b.id)
    if u and u.player == g.target and tower(u) and u.x == b.x and u.y == b.y then return u end
    for _, id in ipairs(ai.seen{player = g.target, category = "building", armed = true, near = {b.x, b.y, 0}}) do
        u = ai.unit(id)
        if u and tower(u) and u.x == b.x and u.y == b.y then
            print(string.format("classic_lua metal.replace old=%d new=%d", b.id, id))
            b.id = id
            return u
        end
    end
end

-- Keep the siege on the tower. At most half the party fights
-- reinforcements, with up to three soldiers on each nearby threat.
local function orders(units, target, guards, limit)
    local goals, counts = {}, {}
    for _, u in ipairs(units) do
        local goal, nearest = target.id
        if limit > 0 and not breaker(u.type) then
            for _, guard in ipairs(guards) do
                local d = d2(u.x, u.y, guard.x, guard.y)
                if d <= 64 and (not nearest or d < nearest) and (counts[guard.id] or 0) < 3
                        and ai.can_hurt(u.type, guard.type) then
                    goal, nearest = guard.id, d
                end
            end
        end
        if nearest then counts[goal], limit = (counts[goal] or 0) + 1, limit - 1 end
        if u.action ~= "attack" or u.target ~= goal then
            goals[goal] = goals[goal] or {}
            goals[goal][#goals[goal] + 1] = u.id
        end
    end
    for _, guard in ipairs(guards) do
        if goals[guard.id] then ai.attack(goals[guard.id], guard.id) end
    end
    return not goals[target.id] or ai.attack(goals[target.id], target.id) == "ok"
end

local function end_attack(g)
    g.breach, g.manual, g.way_t, g.aims = nil, false, 0, {}
end

function M.assault(view, a)
    local g = G.get(a, a.mine_raid)
    if not g or not g.breach then
        a.mine_raid = nil
        return
    end
    local b, now = g.breach, view.time
    if g.task ~= "raid" then
        end_attack(g)
        return
    end
    if not g.cx or (not b.at and d2(g.cx, g.cy, b.x, b.y) > 15 * 15) or now < (b.check or 0) then return end
    local target, site = visible(g, b), R.unit(b.patch)
    if not target then
        local tile = ai.tile(b.x, b.y)
        if tile and tile.visible then
            print(string.format("classic_lua metal.clear patch=%d tower=%d", b.patch, b.id))
            end_attack(g)
            if site then g.x, g.y = site.x, site.y end
        elseif b.at then
            print(string.format("classic_lua metal.lost patch=%d tower=%d", b.patch, b.id))
            end_attack(g)
            G.retreat(view, a, g, g.home_x, g.home_y)
        end
        return
    end

    -- On first sight, act in the same step as the normal flee check.
    b.check = now + 2000
    local units, near, siege, strength = {}, 0, 0, 0
    for _, id in ipairs(g.units) do
        local u = R.unit(id)
        if u and not u.inside and not G.committed[id] and (u.attack or 0) > 0 and ai.can_hurt(u.type, target.type) then
            units[#units + 1] = u
            if d2(u.x, u.y, b.x, b.y) <= 17 * 17 then
                near, strength = near + 1, strength + u.hp * u.attack
                if breaker(u.type) then siege = siege + 1 end
            end
        end
    end
    local guards, foe, covered = {}, 0, false
    for _, id in ipairs(ai.seen{enemy = true, armed = true, near = {b.x, b.y, 18}}) do
        local u = R.unit(id)
        if u and u.category == "building" then
            if id ~= b.id and overlaps(site or b, b, u, R.tower_radius(u)) then covered = true end
        elseif u and d2(u.x, u.y, b.x, b.y) <= 100 then
            foe = foe + u.hp * (u.attack or 0)
            if u.category == "soldier" and #guards < 12 and d2(b.x, b.y, u.x, u.y) <= 49 then
                guards[#guards + 1] = u
            end
        end
    end
    local ship = siege == 0 and bombardment(target)
    local finish = near >= 24 and foe == 0 and target.hp <= 400 and strength >= 2 * target.hp * target.attack
    local fight = near >= 8 and strength >= 2 * foe and (siege > 0 or ship or finish)
    if b.at and near >= 10 and strength >= foe and target.hp * 2 < b.start_hp then fight = true end
    local empty = not site or (site.amount or 0) <= 0
    if not fight or covered or empty or (b.at and now - b.at >= 60000) then
        if b.at or covered or empty then
            print(string.format("classic_lua metal.abort tower=%d hp=%d near=%d siege=%d foe=%d covered=%d",
                b.id, target.hp, near, siege, foe, covered and 1 or 0))
            end_attack(g)
            G.retreat(view, a, g, g.home_x, g.home_y)
        end
        return
    end
    if not orders(units, target, guards, #g.units // 2) then
        print(string.format("classic_lua metal.abort tower=%d why=order", b.id))
        end_attack(g)
        G.retreat(view, a, g, g.home_x, g.home_y)
        return
    end
    if not b.at then
        print(string.format("classic_lua metal.engage group=%d patch=%d tower=%d hp=%d near=%d siege=%d foe=%d ship=%d",
            g.id, b.patch, b.id, target.hp, near, siege, foe, ship or 0))
        b.at, b.start_hp = now, target.hp
    end
    g.manual = true
end

-- Keep a small guard at a mine we actually reached. The rest of
-- the raid keeps moving. Do not chase fleeing workers into town.
function M.guard(view, memory, a, raid, gap)
    local h = a.mine_guard and G.get(a, a.mine_guard)
    if not h then
        a.mine_guard = nil
        if not raid or not raid.mine or raid.breach or raid.task ~= "raid" or #raid.units < 11 or not raid.cx then return end
    end
    local patch = (h or raid).mine
    local u = R.unit(patch)
    if not h and (not u or d2(raid.cx, raid.cy, u.x, u.y) > 100) then return end
    local fled = memory.militia and memory.militia.home_evacuation
    if not u or (u.amount or 0) <= 0 or (h and (#h.units < 3 or view.time >= h.release))
            or (fled and view.time - fled < gap)
            or #ai.memory{enemy = true, buildings = true, armed = true, near = {u.x, u.y, G.TOWER_AVOID}, limit = 1} > 0
            or defended_mine(u, true) then
        if h then
            print(string.format("classic_lua metal.leave patch=%d held=%d n=%d", patch, view.time - h.created, #h.units))
            -- Do not cancel the militia's orders to return home.
            G.disband(a, h, fled and view.time - fled < gap)
            a.mine_guard = nil
        end
        return
    end
    if not h then
        local guard = {}
        for _, id in ipairs(raid.units) do
            local v = R.unit(id)
            if v and not v.inside and v.category == "soldier" and (v.attack or 0) > 0 and not G.committed[id]
                    and d2(u.x, u.y, v.x, v.y) <= 49 then
                guard[#guard + 1] = id
                if #guard == GUARD_MAX then break end
            end
        end
        if #guard < 4 then return end
        h = G.create(a, {role = "mine", task = "defend", manual = true, x = u.x, y = u.y, radius = 5, units = guard})
        h.mine, h.release = patch, view.time + 150000
        a.mine_guard, raid.raid_n, raid.mine = h.id, raid.raid_n - #guard, nil
        ai.move(guard, u.x, u.y, {forced = true})
        print(string.format("classic_lua metal.hold group=%d patch=%d pos=%d,%d n=%d", h.id, patch, u.x, u.y, #guard))
        return
    end
    local target
    for _, cat in ipairs({"soldier", "citizen", "building"}) do
        for _, id in ipairs(ai.seen{enemy = true, category = cat, near = {u.x, u.y, 4}}) do
            local v = R.unit(id)
            if v and (cat ~= "building" or v.type == C.settlement) then target = v; break end
        end
        if target then break end
    end
    local back, fight = {}, {}
    for _, id in ipairs(h.units) do
        local v = R.unit(id)
        if v and not v.inside and not G.committed[id] then
            local dist = d2(v.x, v.y, u.x, u.y)
            if dist > 36 or (not target and (v.action == "attack" or dist > 9)) then
                back[#back + 1] = id
            elseif target and (v.action ~= "attack" or v.target ~= target.id) and ai.can_hurt(v.type, target.type) then
                fight[#fight + 1] = id
            end
        end
    end
    if #back > 0 then ai.move(back, u.x, u.y, {forced = true}) end
    if #fight > 0 then ai.attack(fight, target.id) end
end

return M
