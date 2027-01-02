-- Classic player strategy. Report needs on this step's view. Only
-- commitments and their progress live in the saved player memory.
local P = require("classic_lua.purchasing")
local E = require("classic_lua.econ")
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local CIV = require("classic_lua.civ")
local MIL = require("classic_lua.militia")
local ARMY = require("classic_lua.army")
local Dispatch = require("classic_lua.dispatch")
local EXPLORE = require("classic_lua.explore")
local SEA = require("classic_lua.sea")   -- (the war on water, AI_RESEARCH 8.96)
local G = require("lib.groups")
local C = T.C

local M = {}

-- the difficulty's modifier of the attack timer in thousandths: the first attack's delay modifier, then the
-- frequency's (the deathmatch's own)
local function attack_modifier_k(memory, first)
    local t, b = memory.t, memory.t.behavior
    if first then
        return t.deathmatch and T.by_difficulty(memory, b.dm_initial_attack_modifier_easy_k,
            b.dm_initial_attack_modifier_medium_k, b.dm_initial_attack_modifier_hard_k) or T.attack_delay_modifier_k(memory)
    end
    return t.deathmatch and T.by_difficulty(memory, b.dm_attack_frequency_modifier_easy_k,
        b.dm_attack_frequency_modifier_medium_k, b.dm_attack_frequency_modifier_hard_k) or T.attack_frequency_modifier_k(memory)
end

-- SetNextAttackTime: the first attack after the initial delay (minutes, + per epoch of the game's span) x the
-- difficulty's delay modifier, clamped; later ones after the frequency
local function set_next_attack(view, memory)
    local cp = memory.cp
    local t = memory.t
    local b = t.behavior
    local epochs = t.epoch_end - t.epoch_start + 1
    local minutes
    if not cp.started then
        minutes = T.random(b.initial_attack_delay_min, b.initial_attack_delay_max) + b.initial_attack_delay_per_epoch * epochs
        minutes = (minutes * attack_modifier_k(memory, true) + 500) // 1000
        minutes = math.max(b.attack_delay_floor, math.min(b.attack_delay_ceiling, minutes))
    else
        minutes = T.random(b.attack_frequency_min, b.attack_frequency_max) + (b.attack_frequency_per_epoch_k * epochs + 500) // 1000
        minutes = (minutes * attack_modifier_k(memory, false) + 500) // 1000
        minutes = math.max(b.attack_frequency_floor, math.min(b.attack_frequency_ceiling, minutes))
        cp.attack_started = true
    end
    cp.next_attack = view.time + minutes * 60000
end

-- port: the difficulty changed in the game (Diplomacy, ai.difficulty()): the attack, epoch and expansion timers
-- already running scaled by the new difficulty's modifier over the old one's (`before`: the tuning before the
-- change), so that the change shows at once; the time already waited stays waited (the original's scenario effect
-- leaves the timers)
local function retime(view, memory, before)
    local now, old = view.time, {t = before}
    local function scale(at, new_k, old_k)
        if at > now and old_k > 0 then
            return now + (at - now) * new_k // old_k
        end
        return at
    end
    local cp, civ = memory.cp, CIV.state(memory)
    local first = not cp.attack_started
    cp.next_attack = scale(cp.next_attack, attack_modifier_k(memory, first), attack_modifier_k(old, first))
    civ.next_advance = scale(civ.next_advance, T.epoch_frequency_modifier_k(memory), T.epoch_frequency_modifier_k(old))
    cp.next_expansion = scale(cp.next_expansion, T.expansion_timer(memory), T.expansion_timer(old))
    print(string.format("classic_lua difficulty %d -> %d: next attack %d, advance %d, expansion %d", before.difficulty,
        memory.t.difficulty, cp.next_attack, civ.next_advance, cp.next_expansion))
end

local function events(view, memory)
    local cp = memory.cp
    local list = memory.hits or {}
    memory.hits = {}
    local fresh = ai.events()
    for _, e in ipairs(fresh) do
        list[#list + 1] = e
    end
    Dispatch.observe(view, memory, list)
    MIL.on_events(memory, fresh, view.time)   -- (the micro step answered the others)
    for _, e in ipairs(list) do
        if e.kind == "swapped" then
            U.tower_changed(memory, e.type)
        elseif e.kind == "died" and e.type == C.barracks then
            memory.barracks_lost = true
        elseif e.kind == "attacked" then
            cp.last_damaged = view.time
            local u = ai.unit(e.unit)
            if u ~= nil then
                if u.category == "building" then
                    cp.building_damaged = true
                    if u.player == memory.me and u.built and u.type:find("^b_guard_tower_") and (e.damage or 0) > 0 then
                        local needs = Dispatch.needs(view)
                        local other = needs.hit_tower
                        if not other or u.hp * other.hp_max < other.hp * u.hp_max then
                            needs.hit_tower = u
                        end
                    end
                elseif u.category == "citizen" or u.category == "boat" then
                    cp.citizen_damaged = true
                end
            end
            if cp.combat_state ~= 2 then
                cp.combat_state = 2
                cp.next_enable = 0
            end
        end
    end
    ARMY.on_events(view, memory, list)
end

local function nomad_needed(view)
    -- a settlement, town centre or capitol (a foundation counts) means the start is done; the placement's town tile
    -- alone does not: a citizen or a boat can set it before a town exists
    if #ai.units{type = C.settlement} > 0 then
        return false
    end
    if #ai.units{type = C.town_center} > 0 then
        return false
    end
    if #ai.units{type = C.capitol} > 0 then
        return false
    end
    return true
end

local function nomad_containers()
    local ids = {}
    for _, category in ipairs({"ship", "transport", "boat"}) do
        for _, id in ipairs(ai.units{category = category}) do
            ids[#ids + 1] = id
        end
    end
    return ids
end

-- the water tile beside a shore tile on the same sea (one of the four sides: the transport must end beside the shore
-- to unload); the side nearest the transport, so it does not sail round the headland
local function nomad_water(x, y, sea, from_x, from_y)
    local best, best_d
    for _, d in ipairs({{1, 0}, {-1, 0}, {0, 1}, {0, -1}}) do
        local wx, wy = x + d[1], y + d[2]
        local t = ai.tile(wx, wy)
        if t ~= nil and t.sea ~= nil and t.sea ~= 0 and (sea == nil or t.sea == sea) then
            local dx, dy = wx - from_x, wy - from_y
            local dd = dx * dx + dy * dy
            if best == nil or dd < best_d then
                best, best_d = {wx, wy}, dd
            end
        end
    end
    if best ~= nil then
        return best[1], best[2]
    end
end

-- whether the seat has no town yet (a settlement, finished or not, does not count here: the transport's citizens
-- still have to land and the settlement is the only town)
local function nomad_townless()
    return #ai.units{type = C.town_center} == 0 and #ai.units{type = C.capitol} == 0
end

-- whether a container still has citizens aboard (the bootstrap's work is not done until it is empty)
local function nomad_aboard()
    for _, id in ipairs(nomad_containers()) do
        local u = ai.unit(id)
        if u ~= nil and (u.cargo or 0) > 0 then
            return true
        end
    end
    return false
end

-- sail each loaded container to the nearest shore and unload it there; whether one was ordered to sail
local function nomad_sail(view, memory)
    memory.nomad = memory.nomad or {}
    if view.time < (memory.nomad.order_at or 0) then
        return false
    end
    memory.nomad.order_at = view.time + 5000
    local sailed = false
    for _, id in ipairs(nomad_containers()) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil and (u.cargo or 0) > 0
                and u.action ~= "move" and u.action ~= "unload" then
            -- the shore must be on the boat's own sea: a land tile on another water body is not a linked landing
            local ut = ai.tile(u.x, u.y)
            local from_sea = ut ~= nil and ut.sea or nil
            local sx, sy, sea = ai.shore(u.x, u.y, {sea = from_sea, max = 40})
            if sx ~= nil then
                local beside = (u.x == sx and math.abs(u.y - sy) <= 1) or (u.y == sy and math.abs(u.x - sx) <= 1)
                if beside then
                    ai.unload({id}, sx, sy)
                else
                    local wx, wy = nomad_water(sx, sy, sea, u.x, u.y)
                    if wx ~= nil then
                        ai.move({id}, wx, wy, {forced = true})
                    else
                        -- the water in front is unexplored: the move still takes the boat toward the beach
                        ai.move({id}, sx, sy, {forced = true})
                    end
                    sailed = true
                end
            elseif ai.explore ~= nil then
                -- no shore in sight: the transport looks for one (there is no citizen ashore to scout)
                ai.explore({id})
                sailed = true
            end
        end
    end
    return sailed
end

local function nomad_bootstrap(view, memory)
    -- the citizens ashore build the first settlement; a no-capitol start whose citizens are already out of the ship
    -- has nothing to unload and lands here at once. A boat with more citizens still sails and unloads alongside.
    local avail = {}
    for _, id in ipairs(ai.units{category = "citizen"}) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil and u.x ~= nil and u.x >= 0 then
            avail[#avail + 1] = id
        end
    end
    if #avail == 0 then
        -- no one ashore yet: sail the loaded containers to a shore and unload; the settlement waits for them
        nomad_sail(view, memory)
        return
    end
    nomad_sail(view, memory)
    local sites = {}
    for _, id in ipairs(avail) do
        local u = ai.unit(id)
        sites[#sites + 1] = {u.x, u.y}
    end
    for _, id in ipairs(nomad_containers()) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil then
            local sx, sy = ai.shore(u.x, u.y, {max = 40})
            if sx ~= nil then
                sites[#sites + 1] = {sx, sy}
            else
                sites[#sites + 1] = {u.x, u.y}
            end
        end
    end
    P.first_town(view, memory, avail, sites)
end

-- Decide who to fight before asking for a formation. Prefer the nearest
-- known building. A sustained threat can redirect the attack to the
-- player that dealt the most damage. Break distance ties by player ID.
function M.attack_target(view, memory, a, eligible)
    local b = memory.t.behavior
    local humans, computers = ARMY.enemies()
    if eligible then
        local function filter(players)
            local out = {}
            for _, id in ipairs(players) do
                if eligible(id) then out[#out+1] = id end
            end
            return out
        end
        humans, computers = filter(humans), filter(computers)
    end
    local list = computers
    if #humans > 0 and not (#computers > 0 and T.random_k() < b.computer_aggression_k // 100) then
        list = humans
    end
    if #list == 0 then return nil end
    local tx, ty = R.town(view)
    local near, distance, threat, most = nil, nil, nil, 0
    for _, player in ipairs(list) do
        for _, site in ipairs(ARMY.enemy_file(memory, player).buildings or {}) do
            local d = R.d2(site.x, site.y, tx, ty)
            if not distance or d < distance or d == distance and player < near then
                near, distance = player, d
            end
        end
        local damage = a.damage[player] or 0
        if damage > most then threat, most = player, damage end
    end
    if not near then
        for _, enemy in ipairs(view.enemies or {}) do
            if (enemy.town_x or -1) >= 0 then
                for _, player in ipairs(list) do
                    if enemy.player == player then near = player; break end
                end
            end
            if near then break end
        end
    end
    local roll = T.random_k()
    if threat and (not near or roll > (b.attack_to_claim_resource_chance + b.attack_enemy_chance) * 1000) then
        return threat
    end
    return near or list[ai.random(1, #list)]
end

local function town_orders(view, memory)
    return memory.spears and U.hire_for_jobs(memory) and view.era >= ERA.copper
end

-- A normal order commissions a formation. A raid uses the existing
-- pool instead. Only one land column can recruit at once. A second
-- can follow a deployed column if the town has twice the guard.
local function column_guard(view)
    return math.min(12, math.max(4, view.population_cap // 10))
end

function M.column_need(view, groups)
    local guard = column_guard(view)
    local deployed = 0
    for _, g in ipairs(groups) do
        if g.role == "army" and not g.air and not g.sea and g.mission == 2 then
            if g.phase == "wait" or g.phase == "gather" then return nil, "forming" end
            if g.phase == "task" and #g.units >= guard then deployed = deployed + 1 end
        end
    end
    if deployed >= 2 then return nil, "field" end
    return (deployed + 1) * guard
end

function M.march_size(guard, requested)
    return math.max(guard, math.min(30, (requested * 2 + 2) // 3))
end

local function healthy_guard(view, u, k)
    return (u.attack[k] or 0) > 0 and u.x[k] and u.y[k] and u.hp[k] and u.hp_max[k]
        and 2 * u.hp[k] >= u.hp_max[k]
        and R.d2(u.x[k], u.y[k], view.town_x, view.town_y) <= 20^2
end

function M.guard_count(view, ids, classes, reserve)
    if #ids == 0 then return 0 end
    local u = ai.get(ids, {"x", "y", "hp", "hp_max", "attack"})
    local count = 0
    for k = 1, #ids do
        if healthy_guard(view, u, k) then
            count = count + 1
            if reserve and count <= reserve.minimum then
                reserve[count] = {id=ids[k], type=classes and classes[k]}
            end
        end
    end
    return count
end

-- Review the waiting column with the reserve. A pair of guns can
-- borrow enough soldiers for a full march. With at least three guns
-- the reserve may complete a smaller force with twenty escorts.
-- The normal muster follows before remaining requests are priced.
local BATTERY_GUNS, BATTERY_ESCORTS = 3, 20
function M.complete_column(view, memory, a)
    if view.era < ERA.bronze or view.era > ERA.industrial or not town_orders(view, memory)
            or view.time < (a.inspect_column or 0) or view.town_x < 0 or a.was_attacked
            or Dispatch.home_under_attack(memory) then return end
    local g, pool, deployed = nil, nil, 0
    local guard = column_guard(view)
    for _, other in ipairs(G.all(a)) do
        if other.role == "pool" then pool = other end
        if other.role == "army" and other.mission == 2 and not other.air and not other.sea then
            if other.phase == "task" and #other.units >= guard then deployed = deployed + 1 end
            if other.phase == "wait" and other.march_size and other.minimum then g = other end
        end
    end
    if not g or not pool or g.state == "fighting" or pool.state == "fighting" or deployed >= 2
            or not g.slots or #g.slots == 0 or #g.units < 2 or #g.units >= g.march_size
            or #g.units + #pool.units < math.min(g.march_size, BATTERY_GUNS + BATTERY_ESCORTS) then return end
    local siege, guns, n = require("lib.tactics").SIEGE, 0, 0
    local team, me = ai.get(g.units, {"id", "player", "type", "inside"}), ai.me()
    for i, id in ipairs(g.units) do
        -- Let the regular roster update reconcile upgrades and losses first.
        if team.id[i] ~= id or team.player[i] ~= me then return end
        if not team.inside[i] then
            n = n + 1
            if siege[team.type[i]] then guns = guns + 1 end
        end
    end
    local missing = g.march_size - n
    local required = missing
    if guns >= BATTERY_GUNS then
        required = math.min(missing, math.max(1, BATTERY_ESCORTS - (n - guns)))
    end
    if guns < 2 or #pool.units < required
            or #ai.seen{enemy=true, armed=true, near={view.town_x, view.town_y, 12}, limit=1} > 0 then return end
    local ids, _, classes, upgrades = ARMY.push_candidates(view, a)
    guard = guard * (deployed + 1)
    if upgrades or #ids < guard + required then return end
    local free, add, ready = {}, {}, 0
    for _, id in ipairs(pool.units) do free[id] = true end
    local u = ai.get(ids, {"x", "y", "hp", "hp_max", "attack", "action"})
    for i, id in ipairs(ids) do
        if not siege[classes[i]] and healthy_guard(view, u, i) then
            ready = ready + 1
            if #add < missing and free[id] and u.action[i] ~= "attack" then add[#add+1] = id end
        end
    end
    -- Take as many escorts as possible without spending the home guard.
    if ready < guard + required or #add < required then return end
    while #add > ready - guard do add[#add] = nil end
    if #add < missing or n < g.minimum then
        print(string.format("classic_lua column.escort id=%d have=%d add=%d march=%d guns=%d left=%d",
            g.id, n, #add, g.march_size, guns, ready - #add))
        g.march_size = n + #add
    end
    G.add(a, g, add)
    print(string.format("classic_lua column.spare id=%d have=%d add=%d guard=%d guns=%d left=%d",
        g.id, n, #add, guard, guns, ready - #add))
end

-- Review free soldiers at the same cadence as the army pool. No
-- random target roll until there is a real formation to commission.
function M.plan_column(view, memory, a)
    if view.era < ERA.copper then return "era" end
    if view.time < (a.inspect_column or 0) then return end
    a.inspect_column = view.time + ARMY.RAID.check_ms
    if not Dispatch.offense_ready(memory, "attack") then return "home" end
    local need, reason = M.column_need(view, G.all(a))
    if not need then return reason end
    if view.army_count < need then return "army", view.army_count, need end
    local ids, _, classes = ARMY.push_candidates(view, a)
    local reserve = {minimum=column_guard(view)}
    local ready = M.guard_count(view, ids, classes, reserve)
    if ready < need then return "guard", ready, need end
    reserve.available = ready - need
    -- Until ranged siege is available, leave a fortified opponent
    -- to the raids against exposed gatherers. A Copper end date
    -- cannot wait for an age the game forbids.
    local screen = view.era == ERA.copper and (memory.t.era_end or ERA.copper) > ERA.copper
    -- While saving for Bronze, keep the formation free for defense
    -- and raids if the only towns we could attack are already ahead.
    -- Use the target's public age. Other opponents remain eligible.
    local ahead, wait
    if screen and memory.civ and memory.civ.advancing then
        ahead = {}
        for _, enemy in ipairs(view.enemies or {}) do
            if (enemy.epoch or 0) > view.epoch then ahead[enemy.player] = true end
        end
    end
    -- The controller chooses a building region at departure. A former
    -- town coordinate cannot launch a column if no such target remains.
    local target = M.attack_target(view, memory, a, function(player)
        if screen and R.known_fortification(player) then return false end
        for _, site in ipairs(ARMY.enemy_file(memory, player).buildings or {}) do
            if Dispatch.objective_ready(memory, site.x, site.y) then
                if not ahead or not ahead[player] then return true end
                wait = true
                return false
            end
        end
        return false
    end)
    if not target and wait then return "bronze", ready, need end
    if not target then return "target" end
    local formed = ARMY.attack_player(view, memory, target, reserve)
    if not formed then return "capacity" end
    if not formed.sea and not formed.air then
        formed.minimum = column_guard(view)
        formed.march_size = M.march_size(formed.minimum, #formed.slots + #formed.units)
        if view.era >= ERA.bronze and view.era <= ERA.industrial and R.known_fortification(target) then
            formed.breach = true
        end
    end
    memory.cp.attack_started = true
    return "ordered", ready, need
end

-- A wonder response can interrupt either ordinary plan.
function M.order_attack(view, memory, a)
    if town_orders(view, memory) then
        memory.cp.next_attack = 0
        if R.town(view) == nil then return end
        if a.was_attacked then
            if Dispatch.offense_ready(memory, "attack") then ARMY.attack_wonder_racer(view, memory) end
        else
            M.note_operation(view, a, "column", M.plan_column(view, memory, a))
        end
        return
    end
    if R.town(view) == nil or view.time < memory.cp.next_attack and not a.was_attacked then return end
    if not Dispatch.offense_ready(memory, "attack") then return end
    if a.was_attacked then
        ARMY.attack_wonder_racer(view, memory)
    else
        local target = M.attack_target(view, memory, a)
        local p = memory.t.personality
        local peace = view.era <= ERA.prehistoric and not p.prehistoric_attacks
            or view.era == ERA.stone and not p.stone_attacks
        if target and not peace then ARMY.attack_player(view, memory, target) end
    end
    return true
end

-- Review the whole player's commitments on one clock, including allied
-- aid and specialist forces. The initial stagger prevents every seat
-- from running its first town review on the same tick.
function M.reinforce(view, memory, a)
    if view.time < (memory.me + 5) * 1000 then return end
    local cp, b = memory.cp, memory.t.behavior
    if not cp.next_aid then
        cp.next_aid = view.time + T.random(b.replenish_delay_min, b.replenish_delay_max) * 60000
    end
    if view.time < a.next_defense or not cp.defense_enabled or R.town(view) == nil then return end
    a.next_defense = view.time + 8000
    ARMY.support_towns(view, memory)
    ARMY.aid_allies(view, memory)
    if view.time >= cp.next_aid then ARMY.plan_aid(view, memory) end
    ARMY.retaliate(view, memory)
    ARMY.naval_defense(view, memory)
    ARMY.space_defense(view, memory)
    ARMY.specials(view, memory)
end

-- Decide how large a lead the departing troops need. An economy
-- that can replace the column quickly can press a smaller advantage.
function M.push_margin(seconds, sites, trainable, n)
    if not seconds or seconds > 360 or sites < 2 then return ARMY.PUSH.ratio end
    if seconds <= 240 and sites >= 3 and trainable * 4 >= n * 3 then return 125 end
    return 150
end

-- A raid already harassing the same opponent can keep it occupied.
-- Only use the reserve if a separate, healthy guard remains near home.
local HOME_GUARD = 12
local function cover_home(view, ids, n)
    if #ids - n < HOME_GUARD then return false end
    local stay = {}
    for i = n + 1, #ids do stay[#stay+1] = ids[i] end
    return M.guard_count(view, stay) >= HOME_GUARD
end

-- A quick rebuild can justify attacking towers with less than
-- double their strength. If the smaller force still qualifies,
-- keep a healthy home guard. Never take guns out of the column.
local function guarded_push(view, ids, classes, strength, n, o, resistance)
    local send = #ids - HOME_GUARD
    if send < o.min or send >= n then return end
    local siege = require("lib.tactics").SIEGE
    for i = 1, n do
        if siege[classes[i]] then return end
    end
    if not cover_home(view, ids, send) then return end
    local seconds, sites, trainable, slow = P.replacement(view, classes, send)
    local margin = M.push_margin(seconds, sites, trainable, send)
    if strength[send] * 100 >= resistance * margin then
        return send, margin, seconds, sites, trainable, slow
    end
end

-- Check the large assault first. An active push or a force being held
-- for it takes precedence over a small raid. Tactics continue to drive
-- existing columns even when strategy has suspended new departures.
function M.push(view, memory)
    local a, o = memory.army, ARMY.PUSH
    if o.min <= 0 or view.town_x < 0 then
        a.push_hold = nil
        return "unavailable"
    end
    local g = G.role(a, "push")
    if g then
        a.push_hold = true
        -- A straggler can keep the group's centre outside the arrival
        -- radius forever. Give the column three minutes to route back
        -- and two to walk straight home, as for a recalled siege escort.
        local why
        if g.task == "retreat" then
            g.direct_home_t = g.direct_home_t or view.time + 3 * 60000
            if view.time >= g.direct_home_t + 2 * 60000 then why = "return_timeout" end
        end
        why = why or ARMY.follow_push(view, memory, g)
        if why then
            ARMY.release_push(view, memory, g, why)
            a.next_push = view.time + (why == "nowhere" and o.check_ms or o.gap_ms)
            a.push_hold = nil
            return why == "home" and "released" or why
        end
        return g.task == "retreat" and "returning" or "active"
    end
    if view.era < ERA.stone or view.time < o.start or view.time < (a.next_push or 0) then
        a.push_hold = nil
        return "timer"
    end
    if not Dispatch.offense_ready(memory, "push") then
        a.push_hold = nil
        return "home"
    end
    if view.time - (a.push_t or 0) < o.check_ms then return end
    a.push_t, a.push_hold = view.time, nil
    local e, bx, by = ARMY.push_target(view, memory, a)
    if not e then return "target" end
    a.cit_seen = a.cit_seen or {}
    local peak = math.max(a.cit_seen[e.player] or 0, e.citizens_seen or 0)
    a.cit_seen[e.player] = peak
    if (e.epoch or 0) > view.epoch then return "epoch" end
    if view.citizens < peak then return "citizens", view.citizens, peak end
    local ids, strength, classes, upgrades = ARMY.push_candidates(view, a)
    if #ids < o.min then return "muster", #ids, o.min end
    local keep = math.max(o.keep_min, #ids * o.keep_pct // 100)
    local n = math.min(o.max, #ids - keep)
    if n < o.min then return "reserve", n, o.min end
    local enemy, towers = ARMY.resistance(view, memory, e, bx, by)
    local seconds, sites, trainable, slow
    local own, margin = strength[#ids], o.ratio
    if view.era >= ERA.bronze and view.era <= ERA.industrial and U.hire_for_jobs(memory) then
        own = strength[n]
        seconds, sites, trainable, slow = P.replacement(view, classes, n)
        margin = M.push_margin(seconds, sites, trainable, n)
    end
    local ahead = own * 100 >= (enemy + towers) * margin
    local raid = G.role(a, "raid")
    if ahead and not raid and towers > 0 and margin < o.ratio and own * 100 < (enemy + towers) * o.ratio then
        local send, need, duration, yards, ready, bottleneck =
            guarded_push(view, ids, classes, strength, n, o, enemy + towers)
        if send then
            print(string.format("classic_lua push.protect old=%d send=%d home=%d own=%d army=%d towers=%d margin=%d",
                n, send, #ids - send, strength[send], enemy, towers, need))
            n, own, margin = send, strength[send], need
            seconds, sites, trainable, slow = duration, yards, ready, bottleneck
        end
    end
    local reinforce = raid and raid.task == ARMY.RAID.task and raid.target == e.player
        and #raid.units > 0 and margin < o.ratio
        and own >= 2 * (enemy + towers) and cover_home(view, ids, n)
    if view.time % 60000 < o.check_ms or ahead and (not raid or reinforce) then
        print(string.format("classic_lua army.push look n=%d own=%d army=%d towers=%d ratio=%d cit=%d/%d epoch=%d/%d send=%d power=%d margin=%d pay=%d slow=%s sites=%d trainable=%d%s",
            #ids, own, enemy, towers, (own * 100) // math.max(enemy + towers, 1), view.citizens,
            peak, view.epoch, e.epoch or 0, n, strength[n], margin, seconds or -1, slow or "off",
            sites or 0, trainable or 0, ahead and " ahead" or ""))
    end
    if not ahead then return "strength" end
    -- Reserve the pool only for an assault we can actually send.
    a.push_hold = true
    if raid then
        if not reinforce then return "raid" end
        print(string.format("classic_lua strategy.reinforce raid=%d enemy=%d ready=%d send=%d pay=%d",
            raid.id, e.player, #ids, n, seconds))
    end
    local sent = ARMY.send_push(view, memory, e, bx, by, ids, n, enemy, towers, upgrades)
    return "sent", sent, o.min
end

function M.raid(view, memory)
    local a, o = memory.army, ARMY.RAID
    if o.min <= 0 or view.town_x < 0 then return "unavailable" end
    ARMY.observe_spots(view, a)
    if view.time - (a.raid_t or 0) < o.check_ms then return end
    a.raid_t = view.time
    local g = G.role(a, "raid")
    if g then
        -- Start one cooldown at the beginning of a retreat. Releasing
        -- the group at home must not start a second cooldown.
        local leaving = g.escape_t
        local released = ARMY.follow_raid(view, memory, g)
        if not leaving and (g.escape_t or released) then a.next_raid = view.time + o.gap_ms end
        if released then return "released" end
        return g.task == "retreat" and "returning" or "active"
    end
    if view.era < ERA.stone or view.time < o.start or view.time < (a.next_raid or 0) then return "timer" end
    if a.push_hold then return "push" end
    local pool = G.role(a, "pool")
    if not pool then return "pool" end
    if not Dispatch.offense_ready(memory, "raid") then return "home" end
    local alarm = memory.militia and memory.militia.home_evacuation
    if alarm and view.time - alarm < o.gap_ms then return "alarm" end
    local small = memory.spears and view.era == ERA.stone and view.threat_strength == 0 and pool.state == "arrived"
    local minimum = small and 10 or o.min
    if #pool.units < minimum then return "muster", #pool.units, minimum end
    local ids = {}
    local available = ARMY.muster(pool, ids)
    local e, warning, x, y
    local eligible = Dispatch.objective_filter(memory)
    if small and available >= 10 then
        for _, enemy in ipairs(view.enemies or {}) do
            local gx, gy = G.raid_place(view, a, enemy.player, -1, -1, {view.town_x, view.town_y}, eligible)
            if gx and (gx ~= enemy.town_x or gy ~= enemy.town_y) then
                e, x, y = enemy, gx, gy
                break
            end
        end
    end
    if not e then
        -- Ten soldiers suffice only for an exposed gathering site. If
        -- there isn't one, the larger town raid still needs its full force.
        if small and available >= 10 and available < o.min then return "no_outpost", available, o.min end
        if available < o.min then return "muster", available, small and 10 or o.min end
        e, warning = ARMY.raid_target(view, memory, a, eligible)
    end
    if not e then return "target" end
    if view.threat_strength > 0 and view.threat_strength >= view.army_strength then return "strength" end
    local n = math.min(o.max, available - o.keep, x and 7 or o.max)
    if view.time < (a.cover_until or 0) then
        n = math.min(n, available - a.cover_n)
        if n < o.min - o.keep then return "cover", n, o.min - o.keep end
    end
    if n <= 0 then return "cover" end
    for k = available, n + 1, -1 do ids[k] = nil end
    local sent = ARMY.send_raid(view, memory, pool, ids, e, warning, x, y)
    return "sent", sent, x and 7 or o.min - o.keep
end

-- Finish exposed survivors of the last known town. If contact
-- is lost, look offshore at the ordinary 30-second patrol interval.
local SCOUT_SCAN_MS = 3000
function M.sweep(view, memory)
    if view.era < ERA.bronze or view.threat_strength ~= 0 or not memory.ex
            or not view.enemies or #view.enemies ~= 1 or Dispatch.home_under_attack(memory) then return end
    local water = view.time % 30000 < 1000 and (memory.t.water_tiles or 0) > 50
    if not water and #memory.ex.ids == 0 then return end
    local e = view.enemies[1]
    if (e.town_x or -1) < 0 or #ai.memory{player=e.player, buildings=true, limit=1} > 0 then return end
    if water and #ai.memory{player=e.player, limit=1} == 0 and #ai.seen{player=e.player, limit=1} == 0 then
        EXPLORE.search_water(memory)
        if memory.spears and U.hire_for_jobs(memory) then
            Dispatch.needs(view).water_scout = true
        end
    end
    EXPLORE.intercept(memory, e.player)
end

-- One opponent is left, two ages behind a large army and with few
-- soldiers known. Fog hides an army but not the age. A ship or fishing
-- boat can then be the last thing between us and the win.
function M.beaten(view, memory)
    local a = memory.army
    if view.time - (a.beaten_t or -10000) < 10000 then return a.beaten end
    a.beaten_t = view.time
    local last
    if view.era >= ERA.copper and not memory.t.deathmatch and view.army_count >= (a.beaten and 24 or 50) then
        for _, p in ipairs(ai.players()) do
            if p.enemy and p.alive and not p.me then
                if last then last = nil; break end
                last = p.id
            end
        end
    end
    local now
    if last then
        for _, e in ipairs(view.enemies or {}) do
            if e.player == last and e.epoch and view.epoch - e.epoch >= 2 then
                -- Three times what we know of, then half that, so that one sighting does not end it.
                local foe = ARMY.resistance(view, memory, e, view.town_x, view.town_y)
                if 2 * view.army_strength >= (a.beaten and 3 or 6) * math.max(foe, view.threat_strength) then
                    now = last
                end
            end
        end
    end
    if now ~= a.beaten then
        print(string.format("classic_lua sea.%s enemy=%d army=%d strength=%d", now and "mop_up" or "mop_end",
            now or a.beaten, view.army_count, view.army_strength))
        a.beaten = now
    end
    return now
end

function M.navy(view, memory)
    M.beaten(view, memory)
    local s = SEA.move(view, memory)
    if not s or view.time - (s.check_t or 0) < SEA.RAID.check_ms then return end
    s.check_t = view.time
    if not Dispatch.offense_ready(memory, "landing") then return end
    if view.era >= ERA.stone and view.time >= SEA.RAID.start and view.time >= (s.next_raid or 0)
            and view.town_x >= 0 then SEA.land(view, memory, s) end
end

-- A transition identifies the blocking condition. A repeated minute
-- sample distinguishes a long wait from a brief interruption.
function M.note_operation(view, a, kind, state, available, needed)
    if not state then return end
    a.operations = a.operations or {}
    local last = a.operations[kind]
    if last and last.state == state and view.time < last.t + 60000 then return end
    a.operations[kind] = {t=view.time, state=state}
    print(string.format("classic_lua strategy.operation kind=%s state=%s have=%d need=%d",
        kind, state, available or 0, needed or 0))
end

-- A successful withdrawal buys time to replace the escort. Hold that
-- many at home while a new raid forms. A timeout buys no extra cover.
function M.review_columns(view, memory)
    local a = memory.army
    for _, g in ipairs(G.all(a)) do
        -- A request can expire or lose soldiers while assembling.
        -- Send survivors back to the free pool instead of marching a
        -- depleted detachment. Check again at the rally point.
        if g.minimum and g.mission == 2 and (g.phase == "gather"
                or g.phase == "wait" and #g.slots == 0) then
            local n = ARMY.muster(g)
            if g.stalled or n < g.minimum or Dispatch.home_under_attack(memory) then
                print(string.format("classic_lua strategy.cancel id=%d have=%d need=%d why=%s",
                    g.id, n, g.minimum, g.stalled and "stalled" or n < g.minimum and "short" or "home"))
                G.disband(a, g, g.state == "fighting")
            end
        end
    end
end

-- A formed battery can lose its catapults during the paid
-- transition to Trebuchets. Wait at the rally only if current
-- deposits put Middle within reach. Once committed, tolerate a
-- dip in deliveries. Never extend the original muster deadline.
local function delay_for_middle(view, memory, g)
    if view.era ~= ERA.dark or not g.breach or not g.march_size or g.mission ~= 2
            or g.sea or not U.hire_for_jobs(memory) then return false, "mission" end
    if not memory.rs or memory.rs.pending ~= view.epoch + 1 then return false, "research" end
    if not g.deadline or view.time >= g.deadline then return false, "deadline" end
    if g.state == "fighting" or view.threat_strength > 0 then return false, "contact" end
    local age = ai.epoch(view.epoch + 1)
    if not age or not age.cost then return false, "price" end
    local minutes = g.waiting_for_middle and 4 or 2
    for r, price in pairs(age.cost) do
        if price > (view.stock[r] or 0) + minutes * (view.income[r] or 0) then
            return false, "income"
        end
    end

    -- Army has just removed missing, converted and duplicate IDs.
    local guns, units = 0, ai.get(g.units, {"type", "inside"})
    for i in ipairs(g.units) do
        if units.type[i] == "gun_siege04_catapult" and not units.inside[i] then guns = guns + 1 end
    end
    if guns < 2 then return false, "guns" end
    if not g.waiting_for_middle then
        g.waiting_for_middle = view.time
        print(string.format("classic_lua column.upgrade id=%d n=%d guns=%d gold=%d iron=%d food=%d",
            g.id, #g.units, guns, view.stock.gold, view.stock.iron, view.stock.food))
    end
    return true
end

function M.column_ready(view, memory, g)
    local waiting, why = delay_for_middle(view, memory, g)
    if waiting then return false end
    if g.waiting_for_middle then
        print(string.format("classic_lua column.depart id=%d elapsed=%d why=%s",
            g.id, view.time - g.waiting_for_middle, why))
        g.waiting_for_middle = nil
    end
    return true
end

local Lift = require("classic_lua.lift")
local Navy = require("lib.navy")
local Ferry = require("classic_lua.ferry")

-- The same ship belongs to only one operation. Borrow idle ships
-- or take a pair from the patrol in this sea. A home alarm releases
-- the escort and the guns together.
local function landing_ships(a, role, classes, id, sea, now, target)
    local wing = G.role(a, role)
    if wing and (not sea or wing.objective ~= id or wing.water ~= sea) then
        G.disband(a, wing)
        wing = nil
    end
    if not sea then return end
    local have = wing and #wing.units or 0
    if have >= 2 or wing and now < (wing.recruit or 0) then return wing end
    local offered, free, allowed = {}, {}, {}
    local function offer(uid)
        if have + #free >= 2 or offered[uid] then return end
        local u = ai.unit(uid)
        if not u or u.player ~= ai.me() or u.inside or not allowed[u.type] then return end
        if target and not ai.can_hurt(u.type, target.type) then return end
        local t = ai.tile(u.x,u.y)
        if t and t.sea == sea then
            free[#free+1], offered[uid] = uid, true
        end
    end
    for _, name in ipairs(classes) do
        if ai.class(name) then
            allowed[name] = true
            for _, uid in ipairs(ai.units{type=name,held="engine"}) do offer(uid) end
        end
    end
    for _, group in ipairs(G.all(a)) do
        if group.role == "fleet" or group.role == "army" and group.sea and not group.wonder_id
                and (target or group.task == "defend" and not group.sub) then
            for _, uid in ipairs(group.units) do offer(uid) end
        end
    end
    if #free > 0 then
        wing = wing or G.create(a, {task="defend",role=role,manual=true})
        wing.objective, wing.water, wing.state = id, sea, "escort"
        G.add(a, wing, free)
        print(string.format("classic_lua embark.escort id=%d group=%d ships=%d role=%s",id,wing.id,#wing.units,role))
    end
    if wing then wing.recruit = now + 5000 end
    return wing
end

function M.landing_cover(view, memory, g)
    local a, now = memory.army, view.time
    if not a then return end
    local c, id = g and g.crossing, g and g.id
    local L = c and not c.home and (c.L or c.approach)
    local gun = L and L.blocker
    if gun and c.flight and not c.L then
        -- A lift by air keeps the original approach for fire support.
        -- The convoy is not there to refresh its list of targets.
        local known = false
        for _, enemy in ipairs(ai.memory{buildings=true, armed=true, enemy=true}) do
            if enemy.id == gun.id then known = true break end
        end
        if not known then L.blocker, gun = nil, nil end
    end
    local objective = id
    if not gun and not Dispatch.home_under_attack(memory) then
        for _, group in ipairs(G.all(a)) do
            if group.landing then
                gun = ARMY.coast.counterfire(group)
                if gun then objective = group.id break end
            end
        end
    end
    local guns = landing_ships(a, "landing_guns", Lift.batteries, objective, gun and gun.sea, now, gun)
    if guns then ARMY.coast.shoot(guns, gun, now) end
    local sea = L and not Lift.submarines(L, now) and L.sea
    local screen = landing_ships(a, "landing_screen", Lift.destroyers, id, L and L.sea, now)
    if screen then ARMY.coast.screen(screen, L, now) end
    local escort = landing_ships(a, "landing_cover", Lift.cruisers, id, sea, now)
    if escort then ARMY.coast.guard(escort, L, now) end
    return escort
end
-- Request a sortie only for a whole force the helicopters can
-- actually deliver. Keep a second pair available for a long crossing.
function M.landing_patrol(view, memory, g, zone, launch)
    local a = memory.army
    local wing = G.role(a, "landing_patrol")
    if wing and (not g or wing.objective ~= g.id) then
        G.disband(a, wing, true)
        wing = nil
    end
    if not g then return end
    local c = g.crossing
    if wing and zone then ARMY.coast.patrol(wing, zone.x, zone.y, view.time) end
    if not launch or not zone or c[launch] or view.time < (c.patrol_review or 0) then return end
    c.patrol_review = view.time + 5000
    local ready, based, flying = ARMY.ready_fighters(zone.x, zone.y)
    if #ready ~= 2 then
        if c.awaiting ~= #ready then
            print(string.format("classic_lua embark.ready id=%d pair=%d based=%d flying=%d",
                g.id, #ready, based or 0, flying or 0))
            c.awaiting = #ready
        end
        return
    end
    wing = wing or G.create(a, {task="defend",role="landing_patrol",manual=true})
    wing.objective, wing.state = g.id, "escort"
    G.add(a, wing, ready)
    if ARMY.coast.launch(ready, zone.x, zone.y) then
        c[launch] = true
        print(string.format("classic_lua embark.patrol id=%d flight=%s at=%d,%d", g.id, launch, zone.x, zone.y))
    else
        G.disband(a, wing, true)
    end
end

-- A scout party should not occupy the transport a full army
-- needs. Combine small groups only if they share an objective.
function M.assemble_crossing(view, memory)
    if not (memory.t and memory.t.island and memory.t.deathmatch) or view.era < ERA.atomic_modern then return end
    if view.time and view.time % 30000 < 1000 then M.report_yards() end
    view.embark = false
    if not memory.army then return end
    local active
    for _,g in ipairs(G.all(memory.army)) do
        if g.crossing and (g.crossing.L or g.crossing.flight) then active = g break end
    end
    local defend = Dispatch.home_under_attack(memory)
    if active or defend then
        if defend then
            M.landing_cover(view, memory)
            M.landing_patrol(view, memory)
        else
            M.landing_cover(view, memory, active)
            local c = active.crossing
            local f = c.flight
            if f and not c.recalled and not f.stand_down and not c.air_done then
                local moving = f.gap or f.state == "ready" or f.state == "fly"
                    or f.aboard * 2 >= #f.ids
                M.landing_patrol(view, memory, active, f.zone, moving and "relief")
            else M.landing_patrol(view, memory) end
        end
        return
    end
    local pending, best, count = {}, nil, 0
    for _, g in ipairs(G.all(memory.army)) do
        if g.role == "army" and g.phase == "task" and g.task == "attack"
                and g.crossing and not g.crossing.L and not g.sea and not g.air
                and #g.units > 0 and g.mission ~= 3 then
            local foot = Ferry.passengers(g.units)
            local n = #foot
            if n > 0 then
                pending[#pending+1] = {group=g, n=n, foot=foot}
                if n > count then best, count = g, n end
            end
        end
    end
    if count < 8 then
        for _, entry in ipairs(pending) do
            local g = entry.group
            if g ~= best and g.enemy == best.enemy and g.x == best.x and g.y == best.y
                    and #(g.slots or {}) == 0 and g.cx and best.cx
                    and Navy.same_island(g.cx, g.cy, best.cx, best.cy) then
                G.add(memory.army, best, g.units)
                count = count + entry.n
                print(string.format("classic_lua embark.join id=%d from=%d n=%d added=%d", best.id, g.id, count, entry.n))
                if count >= 8 then break end
            end
        end
    elseif #pending > 1 then
        -- An army too big for every available vessel must not
        -- strand another complete force behind it.
        local chosen, size = nil, 0
        local ships, planes = Dispatch.free_transports(memory), Navy.transports("air")
        for _, entry in ipairs(pending) do
            if entry.n >= 8 and entry.n > size then
                local sea, air = Lift.routes(entry.foot, ships, planes, {sea=true, air=true})
                if sea or air then chosen, size = entry.group, entry.n end
            end
        end
        if chosen then best = chosen end
    end
    if count >= 8 then
        M.choose_lift(view, memory, best, Ferry.passengers(best.units), pending)
    else
        M.landing_cover(view, memory)
        M.landing_patrol(view, memory)
    end
end

-- A payment need not produce a ship. Include the slipway and
-- serving hulls in the same playtest sample to spot blocked yards.
function M.report_yards()
    for _, id in ipairs(ai.units{type=C.navy_yard}) do
        local u = ai.unit(id)
        if u then
            print(string.format("classic_lua ferry.yard id=%d at=%d,%d built=%d active=%d queue=%d",
                id, u.x, u.y, u.built and 1 or 0, u.producing or 0, u.queue or 0))
        end
    end
    for _, name in ipairs(Lift.batteries) do
        if ai.class(name) then
            local ids = ai.units{type=name}
            if #ids > 0 then
                print(string.format("classic_lua ferry.battery type=%s n=%d ids=%s", name,#ids,table.concat(ids,",")))
            end
        end
    end
end

-- An isolated gun can wait for a lift for the whole battle. Give it
-- an escort on the same mission when there is room on a departing
-- ship or helicopter. Never displace a soldier or change the route.
function M.escort_guns(memory, g, foot, pending, sea, air)
    if not pending then return end
    local weapons = require("lib.tactics").SIEGE
    local have = 0
    for _, id in ipairs(foot) do
        local u = ai.unit(id)
        if u and weapons[u.type] then have = have + 1 end
    end
    if have >= 2 then return end
    local added = {}
    for _, entry in ipairs(pending) do
        local other = entry.group
        if other ~= g and #other.units > 0 and #other.units < 8 and not other.wonder_id
                and not other.wonder_defend and other.x and g.x and g.enemy == other.enemy
                and Navy.same_island(other.x, other.y, g.x, g.y) then
            for _, id in ipairs(other.units) do
                local u = ai.unit(id)
                if u and u.player == ai.me() and weapons[u.type] and not u.inside
                        and Navy.same_island(u.x, u.y, g.cx, g.cy) then
                    for _, lift in ipairs({sea or false, air or false}) do
                        if lift then
                            local ids = {table.unpack(lift.units)}
                            ids[#ids+1] = id
                            local trial = Navy.manifest(ids, lift.ships, lift == sea and "sea" or "air")
                            if #trial.units == #ids then
                                lift.units, lift.ships = trial.units, trial.ships
                                added[#added+1] = id
                                break
                            end
                        end
                    end
                end
                if have + #added >= 2 then break end
            end
        end
        if have + #added >= 2 then break end
    end
    if #added > 0 then
        G.add(memory.army, g, added)
        print(string.format("classic_lua embark.guns id=%d began=%d added=%d ids=%s",
            g.id, have, #added, table.concat(added, ",")))
    end
end

-- Screen a single crossing before the loading orders go out.
-- A survey lasts one decision. Later groups cannot reuse a route
-- or the same empty hulls during the resurvey interval.
function M.choose_lift(view, memory, g, foot, pending)
    local c = g.crossing
    if not g.cx then c.delay = "position" return end
    local N, route = Navy, Lift
    if view.time < (c.resurvey or 0) then
        M.landing_cover(view, memory, g)
        return
    end
    c.resurvey = view.time + 3000
    local ships, planes = Dispatch.free_transports(memory), N.transports("air")
    local L, failure = c.approach
    if L then
        local same = false
        for _, s in ipairs(ships) do
            if s.id == L.ships[1] then same = true break end
        end
        if not same or g.x ~= L.tx or g.y ~= L.ty then L, c.approach = nil, nil end
    end
    if not L and #ships > 0 then
        L, failure = N.plan(g, foot, ships, {crossing=true})
        if L then
            L.t = view.time
            c.approach = L
        end
    end
    local available = {}
    if L then
        for _, s in ipairs(ships) do
            local tile = ai.tile(s.x,s.y)
            if tile and tile.sea == L.sea then available[#available+1] = s end
        end
        ARMY.coast.check(L, view.time, g.id)
    end
    local escort = M.landing_cover(view, memory, g)
    local hull = available[1] and ai.unit(available[1].id)
    local helo = planes[1] and ai.unit(planes[1].id)
    local ship = hull and hull.type or "s10_atomic_age_transport"
    local sky = helo and helo.type or "a_helicopterxprt12_chinook_transport_12"
    local x, y
    if L then
        x, y = L.site_x, L.site_y
    else
        -- If the dock or the last hull was lost, a flight can still
        -- land at an explored shore on the objective's island.
        if #ships == 0 then Dispatch.needs(view).crossing = #foot end
        if not helo then
            local why = failure or "no_ships"
            if c.delay ~= why then
                print(string.format("classic_lua embark.wait id=%d n=%d ships=%d why=%s",g.id,#foot,#ships,why))
            end
            c.delay = why
            return
        end
        x, y = N.beach(g)
    end
    if not x or not N.same_island(x, y, g.x, g.y) then c.delay = "no_beach" return end
    local start = route.zone(g.cx, g.cy, view.town_x, view.town_y)
    local dest = route.zone(x, y, g.x, g.y)
    local status = route.survey(start, dest, ship, sky, L)
    local wait = L and escort and escort.cover ~= #escort.units and view.time-L.t < 90000
    local sea, air, short = route.routes(foot, available, planes, status)
    -- Keep mixed landings on one beach. A full flight can look
    -- beyond the convoy's shore before giving up the operation.
    if not sea and not air and #planes > 0 and (status.aa or c.drop) then
        local full = N.manifest(foot, planes, "air")
        if #full.units == #foot then
            if not c.drop and not c.sweep and view.time >= (c.drop_review or 0) then
                c.drop_review = view.time + 15000
                c.drop = route.air_beach(start, g, sky)
                if c.drop then
                    print(string.format("classic_lua embark.alternate id=%d avoid=%s from=%d,%d at=%d,%d",
                        g.id, status.aa, x, y, c.drop.x, c.drop.y))
                end
            end
            if c.drop then
                local other = route.survey(start, c.drop, ship, sky)
                if not other.aa then
                    dest, x, y = c.drop, c.drop.x, c.drop.y
                    status, wait = other, false
                    status.sea = false
                    if status.air then air, short = full, nil end
                else
                    c.drop = nil
                end
            end
        end
    end
    local scout
    if not status.aa and not air and not sea and #planes > 0 then
        local _, potential = route.routes(foot, available, planes, {sea=status.sea,air=true})
        if potential then scout = "sweep" end
    end
    M.landing_patrol(view, memory, g, dest, scout)
    if L and L.blocker and not air and not Dispatch.home_under_attack(memory)
            and ARMY.shore_guns.bombard(view, memory, g, L) then
        c.delay = "guarded"
        return
    end
    if air and c.sweep and not route.swept(status) then
        wait = true
    end
    if short and short.missing > 0 then
        if L then Dispatch.needs(view).crossing = short.missing end
        if not status.aa then
            local room = N.manifest(foot, planes, "air")
            if room.excluded == 0 and room.missing > 0 then Dispatch.needs(view).airlift = room.missing end
        end
    end
    local decision = (wait or scout and c.sweep) and "scout"
        or air and (sea and "mixed" or "air") or sea and "sea" or "hold"
    c.delay = wait and "scout" or status.gun and "blockade" or not L and "no_route"
        or short and short.missing > 0 and "capacity" or "no_lift"
    if decision ~= c.decision or c.threat ~= status.gun then
        print(string.format("classic_lua embark.survey id=%d route=%s visible=%d cover=%d air=%s sea=%s craft=%d ships=%d fly=%d at=%d,%d",
            g.id,decision,status.visible and 1 or 0,status.cover,status.aa or "-",status.gun or "-",
            #planes,#available,air and #air.units or 0,x,y))
        c.decision, c.threat = decision, status.gun
    end
    if wait or not (air or sea) then return end
    M.escort_guns(memory, g, foot, pending, sea, air)
    view.embark = g.id
    view.voyage = {air=air, sea=sea, home=start, zone=dest, air_type=sky, ship_type=ship}
end

function M.regroup(view, memory)
    if town_orders(view, memory) then M.review_columns(view, memory) end
    M.assemble_crossing(view, memory)
    local returned = ARMY.update_groups(view, memory, M.column_ready)
    ARMY.shore_guns.release(memory)
    if returned then
        local a = memory.army
        a.cover_n, a.cover_until = returned, view.time + 10 * 60000
    end
end

-- Strategy invokes field operations explicitly. Existing groups still
-- need navigation and retreat orders while new attacks are suspended.
-- Finish assigning free troops before pricing any remaining vacancies.
function M.direct_forces(view, memory)
    MIL.counter_siege(view, memory)
    P.prefer_line(view, memory)
    local a = ARMY.prepare(view, memory)
    M.note_operation(view, a, "push", M.push(view, memory))
    M.note_operation(view, a, "raid", M.raid(view, memory))
    if memory.t.deathmatch and not a.built_up then
        a.built_up = true
        for _ = 1, 3 do ARMY.form_reserve(view, memory) end
    end
    M.complete_column(view, memory, a)
    ARMY.fill_requests(view, memory)
    M.regroup(view, memory)
    M.reinforce(view, memory, a)
    ARMY.protect_wonders(view, memory)
    local renew = M.order_attack(view, memory, a)
    ARMY.move_groups(view, memory)
    if renew then set_next_attack(view, memory) end
    M.navy(view, memory)
end

function M.step(view, memory)
    R.bind_classes(memory)
    U.bind_tree(memory)
    R.begin_step(view)
    view.needs = {}
    local cp = memory.cp
    local before = memory.t
    local t = T.load(memory)
    if t ~= before and cp.started then
        retime(view, memory, before)
    end
    R.sees_all = t.sees_all == true and ai.enemy_near ~= nil
    if not cp.started then
        if nomad_needed(view) then
            nomad_bootstrap(view, memory)
            return {}
        end
        P.priorities(view, memory)
        set_next_attack(view, memory)
        cp.next_expansion = view.time + T.expansion_timer(memory) * 1000
        R.update_groups(view, memory)
        P.choose_favorites(view, memory)
        if view.era == ERA.prehistoric then
            require("classic_lua.spears").start(view, memory)
        end
        -- The opening keeps its ordinary schedule through Stone.
        -- Once the town reaches Copper, strength controls departure.
        if town_orders(view, memory) then cp.next_attack = 0 end
        cp.started = true
    end
    -- a settlement can stand while the transport that brought the citizens is still loaded: with no Town Center or
    -- Capitol the seat is still a nomad, so finish the unloading before the normal step
    if nomad_townless() and nomad_aboard() then
        nomad_sail(view, memory)
        return {}
    end
    -- who is who (the militia's tests in the micro step read them)
    memory.me = ai.me()
    memory.town_x, memory.town_y = view.town_x, view.town_y
    if memory.humans == nil or view.time % 10000 < 1000 then
        memory.humans, memory.allies = {}, {}
        for _, p in ipairs(ai.players()) do
            if p.human then
                memory.humans[p.id] = true
            end
            if p.ally then
                memory.allies[p.id] = true
            end
        end
    end
    events(view, memory)
    U.active_lines(view, cp)
    MIL.flee(view, memory)
    -- the combat state (EEPlayer: 1 once another player's unit was seen, 2 under attack; 2 decays to 1 a minute after
    -- the last damage with no attack group out)
    if cp.combat_state == 0 and #ai.seen{limit = 1} > 0 then
        cp.combat_state = 1
        cp.next_enable = 0
    end
    if cp.combat_state == 2 and view.time - (cp.last_damaged or 0) > 60000 then
        cp.combat_state = 1
        cp.building_damaged = false
        cp.citizen_damaged = false
        cp.next_enable = 0
    end
    if view.time >= cp.next_enable then
        P.priorities(view, memory)
    end
    if view.time >= cp.next_expansion then
        R.flag_group(view, memory)
        cp.next_expansion = view.time + T.expansion_timer(memory) * 1000
    end
    -- the citizens and boats are the script's (the classic runners never take them)
    local free = ai.units{category = "citizen", held = "engine"}
    for _, id in ipairs(ai.units{category = "boat", held = "engine"}) do
        free[#free + 1] = id
    end
    if #free > 0 then
        ai.take(free)
    end
    if cp.epoch ~= view.epoch then
        cp.epoch, cp.era = view.epoch, view.era
        CIV.epoch_reached(view, memory)
        ARMY.epoch_reached(view, memory)   -- (EECPCombatManager::EpochReached: the WW1 groups)
        P.choose_favorites(view, memory)
        if memory.spears and view.era == ERA.stone then
            Dispatch.needs(view).stone = true
        end
    end

    -- A single shared picture of home, the free pool and open jobs.
    -- Movement reports unmet needs. Buying follows assignment so an
    -- existing recruit always gets a chance to fill a slot for free.
    P.forecast(view, memory)
    E.update(view, memory)
    EXPLORE.step(view, memory)
    if view.time % SCOUT_SCAN_MS < 1000 then M.sweep(view, memory) end
    M.direct_forces(view, memory)
    P.step(view, memory)

    if view.time % 60000 < 1000 then
        local rm = R.state(memory)
        local w = rm.wanted
        local land = P.land_target(P.wanted_citizens(view, memory), view.boats)
        print(string.format("classic_lua t=%d e=%d cit=%d/%d pop=%d/%d gat=%d/%d/%d/%d/%d/%d want=%d/%d/%d/%d/%d stock=%d/%d/%d/%d/%d centres=%d need=%d/%d/%d/%d/%d adv=%s boats=%d",
            view.time // 1000, view.epoch, view.citizens, land, view.population,
            view.population_cap, #rm.lists.idle, #rm.lists.food, #rm.lists.wood, #rm.lists.stone, #rm.lists.gold,
            #rm.lists.iron, w.food, w.wood, w.stone, w.gold, w.iron, view.stock.food, view.stock.wood, view.stock.stone,
            view.stock.gold, view.stock.iron, #rm.centres, rm.needs.food, rm.needs.wood, rm.needs.stone, rm.needs.gold,
            rm.needs.iron, tostring(CIV.state(memory).advancing), view.boats))
    end
    if view.time % 30000 < 1000 then R.supply(view, memory) end
    return {}
end

return M
