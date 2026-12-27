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
local TAC = require("lib.tactics")
local C = T.C

-- stage 5 (AI_RESEARCH §8.90): the C++ attack commander that drafted the free soldiers into its continent groups is
-- deleted, so the script holds them itself: lib.tactics POOL, a defence group at the town (army.lua pool_step)
TAC.configure({pool = true})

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

-- ChooseFavoriteLandType, ChooseFavoriteSeaType and ChooseFavoriteSpaceType (EnterEpoch): EEAIFOFavoriteUnitScreener
-- with an epoch span of 0 (only the classes of the current epoch, moving, attacking, not citizens, their node not
-- obsolete) and the domain's IsFavorite screen, grouped by AI line (GetScreenedTypesByLine: a class with no line is
-- left out); a random line, then a random class of it. Left as it was when none passes. The port had drawn among every
-- soldier class it could train now: in the Stone Age half its favourites were Prehistoric clubmen and rock throwers,
-- which its standing army then kept training (AI_RESEARCH 8.83)
local function choose_favorite(view, domain, ok)
    local lines = {}
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k = R.class_of(c.type)
            local t = U.class_tech(view, c.type)
            local ak = k.ai_kind or 0
            if (k.epoch or -1) == view.epoch and k.domain == domain and ak ~= 0 and (k.speed or 0) > 0
                    and (k.attack or 0) > 0 and k.category ~= "citizen" and k.category ~= "boat"
                    and t ~= nil and not t.obsolete and ok(c.type) then
                lines[ak] = lines[ak] or {}
                local l = lines[ak]
                l[#l + 1] = c.type
            end
        end
    end
    local keys = ai.keys(lines)
    if #keys == 0 then
        return nil
    end
    table.sort(keys)
    local l = lines[keys[ai.random(1, #keys)]]
    table.sort(l)
    return l[ai.random(1, #l)]
end

local function choose_favorite_land(view, memory)
    local cp = memory.cp
    cp.favorite_land = choose_favorite(view, "land", ARMY.favorite_land_ok) or cp.favorite_land
    cp.favorite_sea = choose_favorite(view, "sea", ARMY.favorite_sea_ok) or cp.favorite_sea
    cp.favorite_space = choose_favorite(view, "space", ARMY.favorite_space_ok) or cp.favorite_space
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
        if e.kind == "attacked" then
            cp.last_damaged = view.time
            local u = ai.unit(e.unit)
            if u ~= nil then
                if u.category == "building" then
                    cp.building_damaged = true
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
function M.attack_target(view, memory, a)
    local b = memory.t.behavior
    local humans, computers = ARMY.enemies()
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

-- Emergency defense keeps the attack timer due. A delayed attack can
-- resume immediately after the alert clears. Renew the timer only after
-- a normal evaluation or a wonder response.
function M.order_attack(view, memory, a)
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

-- Strategy invokes field operations explicitly. Existing groups still
-- need navigation and retreat orders while new attacks are suspended.
-- Finish assigning free troops before pricing any remaining vacancies.
function M.direct_forces(view, memory)
    MIL.counter_siege(view, memory)
    local a = ARMY.prepare(view, memory)
    ARMY.push(view, memory)
    ARMY.raid(view, memory)
    if memory.t.deathmatch and not a.built_up then
        a.built_up = true
        for _ = 1, 3 do ARMY.form_reserve(view, memory) end
    end
    ARMY.fill_requests(view, memory)
    ARMY.update_groups(view, memory)
    M.reinforce(view, memory, a)
    ARMY.protect_wonders(view, memory)
    local renew = M.order_attack(view, memory, a)
    ARMY.move_groups(view, memory)
    if renew then set_next_attack(view, memory) end
    SEA.step(view, memory)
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
        choose_favorite_land(view, memory)
        if view.era == ERA.prehistoric then
            require("classic_lua.spears").start(view, memory)
        end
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
        choose_favorite_land(view, memory)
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
    M.direct_forces(view, memory)
    P.step(view, memory)

    if view.time % 60000 < 1000 then
        local rm = R.state(memory)
        local w = rm.wanted
        print(string.format("classic_lua t=%d e=%d cit=%d/%d pop=%d/%d gat=%d/%d/%d/%d/%d/%d want=%d/%d/%d/%d/%d stock=%d/%d/%d/%d/%d centres=%d need=%d/%d/%d/%d/%d adv=%s",
            view.time // 1000, view.epoch, view.citizens, P.wanted_citizens(view, memory), view.population,
            view.population_cap, #rm.lists.idle, #rm.lists.food, #rm.lists.wood, #rm.lists.stone, #rm.lists.gold,
            #rm.lists.iron, w.food, w.wood, w.stone, w.gold, w.iron, view.stock.food, view.stock.wood, view.stock.stone,
            view.stock.gold, view.stock.iron, #rm.centres, rm.needs.food, rm.needs.wood, rm.needs.stone, rm.needs.gold,
            rm.needs.iron, tostring(CIV.state(memory).advancing)))
    end
    if view.time % 30000 < 1000 then R.supply(view, memory) end
    return {}
end

return M
