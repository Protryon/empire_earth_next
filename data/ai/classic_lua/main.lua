-- The classic computer player in Lua: a port of the original's managers (src/Empire Earth/AI Thread/EEComputerPlayer
-- and the EECP* managers) on the per-unit interface (docs/Ai/AI_LUA_UNITS.md). ORIGIN in this folder maps every C++ file
-- to its module here (PORTED / PARTLY / ENGINE / NOT STARTED) and lists the deviations. require("classic_lua.main").
--
-- The personality and the difficulty come from the rules data, as for the C++ classic: ai.tuning() (aipersonalities
-- .yaml with EE_AI_PERSONALITY, gameoptions.yaml's ai_cheats with EE_AI_CHEATS, the dbcpbehavior values). The cheats
-- that change the engine (cost, reveal, extra, popband, epochs' payment, retire) act on this seat in C++ as on a
-- classic seat; the decisions they change (the epoch timer's catch-up, the free epoch's affordability) are here.
--
-- EEComputerPlayer::Update's order: the start (the managers enabled, the attack and expansion times, the resource
-- centres grouped), then every game second: the combat state, EnableManagers on its timer, FlagGroup on the
-- expansion timer, the civilization manager (units, resources, builds, research, the epoch, the building counts,
-- repairs, the garrisons, the houses), the standing army every 30 s.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local CIV = require("classic_lua.civ")
local RS = require("classic_lua.research")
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

-- ---------------------------------------------------------------------------------------------------------------
-- EnableManagers: the managers that run, by the combat state's priority list, each only with its stock threshold
-- (the resource's stock for the manager kind: production 2 = food ... CanEnableManager), the "other" managers
-- shuffled and appended only behind a priority one; at most max_enabled_managers + 1

local RES_INDEX = {[2] = "food", [3] = "wood", [4] = "stone", [5] = "gold", [6] = "iron"}

local function can_enable(view, memory, kind, r)
    local b = memory.t.behavior
    local v = view.stock[RES_INDEX[r]]
    local th = ({civilization = b.enable_stock_civilization, resource = b.enable_stock_resource,
                 research = b.enable_stock_research, production = b.enable_stock_production,
                 build = b.enable_stock_build, five = b.enable_stock_5, defense = b.enable_stock_defense,
                 exploration = b.enable_stock_exploration, combat = b.enable_stock_combat,
                 morale = b.enable_stock_build})[kind] or 0
    return v >= th
end

local function enable_managers(view, memory)
    local cp = memory.cp
    local b = memory.t.behavior
    local now = view.time
    local wait = cp.next_attack > now and cp.next_attack - now or 0
    local civ = CIV.state(memory)
    local adv_wait = civ.next_advance > now and civ.next_advance - now or 0
    local adv_limit = b.manager_epoch_advance_wait * 1000
    local wait_limit = b.manager_attack_wait * 1000
    local limit = b.max_enabled_managers + 1
    civ.enabled_advance = false
    R.state(memory).settle_enabled = false
    RS.state(memory).enabled = false
    U.state(memory).enabled = false
    civ.counts_enabled = false
    civ.morale_enabled = false
    cp.defense_enabled = false
    cp.explore_enabled = false
    cp.improve_enabled = false
    local prio, other = {}, {}
    local function add(list, v)
        list[#list + 1] = v
    end
    local defense = (can_enable(view, memory, "defense", 2) and can_enable(view, memory, "defense", 5)
        and can_enable(view, memory, "defense", 6)) or cp.building_damaged or cp.citizen_damaged
    local explore = can_enable(view, memory, "exploration", 2) and can_enable(view, memory, "exploration", 5)
        and can_enable(view, memory, "exploration", 6)
    -- New (AI_RESEARCH 8.99): the building counts on wood or stone at the threshold, not both (the classic: both). Most
    -- buildings cost wood alone; stone went to towers and walls and stayed under 300, and the first granary came a
    -- median 17 minutes after the Copper Age. civ.lua's counts now queue a building only when the stock pays for it
    local build = can_enable(view, memory, "build", 3) or can_enable(view, memory, "build", 4)
    if memory.t.all_managers then
        prio = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9}
        limit = #prio
    else
        local s = cp.combat_state
        if s == 0 then
            if wait > wait_limit and can_enable(view, memory, "production", 2) then add(prio, 3) end
            if can_enable(view, memory, "resource", 3) then add(prio, 1) end
            if adv_wait < adv_limit and wait > wait_limit then add(prio, 0) end
            if defense then add(prio, 6) end
            if build then add(prio, 4) end
            if explore then add(prio, 7) end
            if can_enable(view, memory, "morale", 3) then add(other, 9) end
            if can_enable(view, memory, "research", 5) then add(other, 2) end
            if can_enable(view, memory, "combat", 5) then add(other, 8) end
        elseif s == 1 then
            if adv_wait < adv_limit and wait > wait_limit then add(prio, 0) end
            if can_enable(view, memory, "research", 5) then add(prio, 2) end
            if can_enable(view, memory, "resource", 3) then add(prio, 1) end
            if wait > wait_limit and can_enable(view, memory, "production", 2) then add(prio, 3) end
            if build then add(prio, 4) end
            if can_enable(view, memory, "morale", 3) then add(prio, 9) end
            if defense then add(other, 6) end
            if explore then add(other, 7) end
            if can_enable(view, memory, "combat", 5) then add(other, 8) end
        else
            if can_enable(view, memory, "combat", 5) then add(prio, 8) end
            if defense then add(prio, 6) end
            if build then add(prio, 4) end
            if wait > wait_limit and can_enable(view, memory, "production", 2) then add(prio, 3) end
            if can_enable(view, memory, "resource", 3) then add(prio, 1) end
            if can_enable(view, memory, "morale", 3) then add(prio, 9) end
            if can_enable(view, memory, "research", 5) then add(other, 2) end
            if adv_wait < adv_limit and wait > wait_limit then add(other, 0) end
            if explore then add(other, 7) end
        end
        if #prio > 0 and #other > 0 then
            -- EEAIRandomShuffle (DEVIATION: the script's own stream)
            for k = #other, 2, -1 do
                local j = ai.random(1, k)
                other[k], other[j] = other[j], other[k]
            end
            for _, v in ipairs(other) do
                add(prio, v)
            end
        end
    end
    for n, v in ipairs(prio) do
        if n > limit then
            break
        end
        if v == 0 then civ.enabled_advance = true
        elseif v == 1 then R.state(memory).settle_enabled = true
        elseif v == 2 then RS.state(memory).enabled = true
        elseif v == 3 then U.state(memory).enabled = true
        elseif v == 4 then civ.counts_enabled = true
        elseif v == 6 then cp.defense_enabled = true
        elseif v == 7 then cp.explore_enabled = true
        elseif v == 8 then cp.improve_enabled = true
        elseif v == 9 then civ.morale_enabled = true
        end
    end
    cp.next_enable = now + b.enable_interval_k   -- SetEnableTime: mEnableInterval seconds
end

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
M.set_next_attack = set_next_attack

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

-- KeepStandingArmy: the personality's standing_army per worker, up to the military room, 5 at a time, of the favourite
local function keep_standing_army(view, memory)
    local cp = memory.cp
    local fav = cp.favorite_land
    local k = memory.t.personality.standing_army_k or 0
    if fav == nil or k <= 0 then
        return
    end
    local target = k * U.workers(view, memory) // 1000
    -- (CountMilitaryUnits(false, true): the C++ counts the military asked for and being made, not the units standing
    -- - inByClass false skips the unit lists - so it keeps a steady trickle of the favourite up to the military room.
    -- The port counts the same, for parity: AI_RESEARCH 8.80, 64 land seeds no worse, the late-start army closer)
    local army = U.military(view, memory, true) - U.military(view, memory, false) + U.military_in_production(view)
    -- GetUnitsAvailable: (1 - citizen share - military / cap) x cap
    local cap = view.population_cap
    local room = (cap * (1000 - memory.t.behavior.citizen_percentage_k) + 999) // 1000 - army
    local wanted = math.min(target - army, room, 5)
    if wanted > 0 then
        U.request(view, memory, fav, wanted)
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- the hooks

function M.init(view, memory)
    T.load(memory)
    memory.cp = {started = false, combat_state = 0, next_enable = 0, next_attack = 0, next_expansion = 0,
                 attack_started = false, epoch = view.epoch, era = view.era}
    -- Keep naval flight for units still on the engine's roster.
    -- The script handles its own militia, danger zones and fishing boats.
    if ai.reflex ~= nil then
        ai.reflex{militia = false, danger = false}
    end
    print(string.format("classic_lua init personality=%s difficulty=%d cheats=%s%s%s%s%s%s%s",
        memory.t.personality.id, memory.t.difficulty,
        T.cheat(memory, "cost") and "cost," or "", T.cheat(memory, "reveal") and "reveal," or "",
        T.cheat(memory, "epochs") and "epochs," or "", T.cheat(memory, "extra") and "extra," or "",
        T.cheat(memory, "popband") and "popband," or "", T.cheat(memory, "catchup") and "catchup," or "",
        T.cheat(memory, "retire") and "retire" or ""))
    local b = memory.t.behavior
    print(string.format("classic_lua tuning drop=%d mining=%d citizen_k=%d epoch_freq=%d-%d mod_k=%d research=%d max_mgr=%d enable_k=%d expansion=%d attack=%d-%d",
        b.drop_off_distance, b.mining_limit, b.citizen_percentage_k, b.epoch_frequency_min, b.epoch_frequency_max,
        T.epoch_frequency_modifier_k(memory), b.research_frequency, b.max_enabled_managers, b.enable_interval_k,
        T.expansion_timer(memory), b.initial_attack_delay_min, b.initial_attack_delay_max))
    return {}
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
    local storage = U.drop_class(view)
    for _, site in ipairs(sites) do
        if site[1] ~= nil and site[1] >= 0 then
            local x, y = ai.find_site(storage, site[1], site[2], {min = 0, max = 8, margin = true})
            if x ~= nil then
                local builder = nil
                for _, id in ipairs(avail) do
                    local u = ai.unit(id)
                    if u ~= nil and u.inside == nil and u.action ~= "build" then
                        builder = id
                        break
                    end
                end
                if builder ~= nil then
                    R.send_crew(memory, {builder}, ai.build, storage, x, y)
                end
                return
            end
        end
    end
end

function M.step(view, memory)
    R.bind_classes(memory)
    U.bind_tree(memory)
    R.begin_step(view)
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
        enable_managers(view, memory)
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
        enable_managers(view, memory)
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
            require("classic_lua.spears").stone(view, memory)
        end
    end
    CIV.update(view, memory)
    EXPLORE.step(view, memory)   -- (ExplorationManager: before the combat's defence takes the free soldiers)
    MIL.counter_siege(view, memory)
    ARMY.step(view, memory)   -- (EECPCombatManager::Tick: army.lua)
    SEA.step(view, memory)   -- (New: the sea raids and the fleet, after the army's pool)
    -- (the standing army's check at the next 30 s when the step has used most of its instruction budget: a large
    -- game's step passed it here)
    if view.time % 30000 < 1000 and not require("lib.groups").over_share(800) then
        keep_standing_army(view, memory)
    end
    if view.time % 60000 < 1000 then
        local rm = R.state(memory)
        local w = rm.wanted
        print(string.format("classic_lua t=%d e=%d cit=%d/%d pop=%d/%d gat=%d/%d/%d/%d/%d/%d want=%d/%d/%d/%d/%d stock=%d/%d/%d/%d/%d centres=%d need=%d/%d/%d/%d/%d adv=%s",
            view.time // 1000, view.epoch, view.citizens, U.wanted_citizens(view, memory), view.population,
            view.population_cap, #rm.lists.idle, #rm.lists.food, #rm.lists.wood, #rm.lists.stone, #rm.lists.gold,
            #rm.lists.iron, w.food, w.wood, w.stone, w.gold, w.iron, view.stock.food, view.stock.wood, view.stock.stone,
            view.stock.gold, view.stock.iron, #rm.centres, rm.needs.food, rm.needs.wood, rm.needs.stone, rm.needs.gold,
            rm.needs.iron, tostring(CIV.state(memory).advancing)))
    end
    if view.time % 30000 < 1000 then R.supply(view, memory) end
    return {}
end

-- every 250 game ms: hits on citizens and boats answered at once (the classic answers in DamageTaken); the events are
-- kept for the step
function M.micro(info, memory)
    if memory.t == nil then
        return nil
    end
    R.bind_classes(memory)
    U.bind_tree(memory)
    R.begin_step(info)   -- (not the last step's records: a loaded game has none)
    memory.hits = memory.hits or {}
    local list = ai.events()
    local now = ai.time()
    for _, e in ipairs(list) do
        memory.hits[#memory.hits + 1] = e
    end
    MIL.on_events(memory, list, now)
    TAC.counterfire(memory, list, now)   -- (lib.tactics COUNTERFIRE: off unless configured)
    return nil
end

-- a variant's switches (a script of its own in ai/ais.json: return require("classic_lua.main").configure{...}):
-- tactics = lib.tactics' options (Age of AI's combat tactics, all off by default; AI_RESEARCH §8.86)
function M.configure(opts)
    opts = opts or {}
    if opts.tactics ~= nil then
        TAC.configure(opts.tactics)
    end
    return M
end

return M
