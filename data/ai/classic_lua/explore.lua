-- EECPExplorationManager in Lua (the classic port; ORIGIN in this folder): every 30 s with exploration enabled, the
-- land explorers kept at num_land_explorers (the fastest land class the player can train: a free unit of it drafted,
-- else one requested), the idle ones sent exploring (ai.explore: the engine's explore goal) with the difficulty's
-- stance (Easy scout, Hard harass); the sea explorers likewise (num_sea_explorers of the fastest warship class, once
-- the dock is researched, with water on the map); the space explorers (as many as the sea explorers, the fastest
-- space class, once the space dock is researched, with space on the map); the air explorers (num_air_explorers of the
-- fastest air class once the first attack has started and the airport is researched).
-- require("classic_lua.explore").
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")

local M = {}
local D = require("classic_lua.dispatch")

local LAND_TRAINERS = {b_barracks = true, b_archery_range = true, b_stable = true, b_siege_factory = true,
                       b_tank_factory = true, b_cyber_factory = true}

-- the fastest land class trainable now (RequestExplorer's screen. DEVIATION: the explorer screener's classes are not
-- exposed; the land classes the military buildings train)
local function best_class(view)
    local best, bs
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local t = U.class_tech(view, c.type)
            local land = false
            for _, p in ipairs(t ~= nil and t.producers or {}) do
                if LAND_TRAINERS[p] then
                    land = true
                end
            end
            local cls = ai.class(c.type)
            if land and cls ~= nil and (cls.speed or 0) > 0 and (bs == nil or cls.speed > bs or (cls.speed == bs and c.type < best)) then
                best, bs = c.type, cls.speed
            end
        end
    end
    return best
end

-- the fastest warship class trainable now (RequestExplorer(kExplorerSea): a sea class, no fishing boat)
local function best_sea_class(view)
    local best, bs
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local cls = ai.class(c.type)
            if cls ~= nil and cls.domain == "sea" and cls.category ~= "boat" and not cls.is_transport
                    and (cls.speed or 0) > 0 and (bs == nil or cls.speed > bs or (cls.speed == bs and c.type < best)) then
                best, bs = c.type, cls.speed
            end
        end
    end
    return best
end

-- the fastest air or space class trainable now (RequestExplorer(kExplorerAir / kExplorerSpace): a class of the
-- domain; the air explorer may be a carrier fighter, whose request then asks for the carrier, as the C++'s does)
local function best_domain_class(view, domain)
    local best, bs
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local cls = ai.class(c.type)
            if cls ~= nil and cls.domain == domain and not cls.is_transport
                    and (cls.speed or 0) > 0 and (bs == nil or cls.speed > bs or (cls.speed == bs and c.type < best)) then
                best, bs = c.type, cls.speed
            end
        end
    end
    return best
end

local function aircraft(name)
    local c = ai.class(name)
    return c and (c.domain == "air" or c.planet_spaceship)
end

-- Exploration runs just before army recruitment. Leave a plane that
-- has already been ordered for a group available to that group.
local function parked_scout(memory, class)
    local ids = ai.units{type = class, held = "engine", action = "inside"}
    if #ids == 0 or not memory.army then return ids end
    local reserved = 0
    for _, g in ipairs(require("lib.groups").all(memory.army)) do
        if g.air then
            for _, slot in ipairs(g.slots or {}) do
                if (slot.c or slot) == class then
                    reserved = reserved + 1
                    if reserved == #ids then return {} end
                end
            end
        end
    end
    return {ids[reserved + 1]}
end

-- one explorer of a class kept: a free unit of it drafted, else one requested
local function draft(view, memory, ex, class, hangar)
    local free = ai.units{type = class, held = "engine", idle = true}
    if #free == 0 and hangar and aircraft(class) then
        free = parked_scout(memory, class)
    end
    local pooled = #free == 0 and require("classic_lua.army").pool_take(memory, class) or nil   -- (lib.tactics POOL)
    if #free > 0 then
        ex.ids[#ex.ids + 1] = free[1]
        ai.take({free[1]})
    elseif pooled ~= nil then
        ex.ids[#ex.ids + 1] = pooled
    else
        local needs = D.needs(view)
        needs.scouts = needs.scouts or {}
        needs.scouts[#needs.scouts+1] = class
    end
end

-- The ordinary exploration manager waits for metal. A Canine Scout
-- costs food and can find the first mines before either metal arrives.
local function canine(view, memory, ex)
    local dog = "domestic_wolf"
    local id = R.of_type(dog)[1]
    if id then
        -- The five-second army pass can claim the dog between scout
        -- checks. Taking it from the engine leaves group orders intact.
        id = require("classic_lua.army").pool_take(memory, dog) or id
        ex.ids[#ex.ids + 1] = id
        ai.take({id})
        print(string.format("classic_lua scout.dog id=%d", id))
        return true
    end
    if ex.dog_time then return view.time - ex.dog_time < 120000 end
    local tech = U.class_tech(view, dog)
    if not tech or not tech.producible or tech.obsolete then return false end
    D.needs(view).opening_scout = true
    return true
end

-- A scout can pass an unarmed survivor without fighting. Check a
-- bounded list in its own sight. Ground scouts must have a route.
-- See docs/Ai/CLASSIC_FINAL_TARGETS.md for the two approaches.
local CONTACTS = 8
local function exposed(memory, u, player)
    local near = {u.x, u.y, u.sight // 100}
    for _, id in ipairs(ai.seen{player=player, enemy=true, near=near, limit=CONTACTS}) do
        local t = R.unit(id)
        -- Exploring ships can keep sailing after the first kill,
        -- leaving a second ship alive on the same patch of water.
        -- Finish visible targets already in gun range. The land
        -- search and the player's other fleets keep their orders.
        if u.category == "ship" and t and (t.category == "ship" or t.category == "boat")
                and (u.range or 0) > 0
                and R.d2(u.x, u.y, t.x, t.y) * 10000 <= u.range^2
                and D.objective_ready(memory, t.x, t.y) and ai.can_hurt(u.type, t.type) then
            return t
        end
        if t and (t.category == "soldier" or t.category == "citizen" or t.category == "priest")
                and (t.attack or 0) == 0 and D.objective_ready(memory, t.x, t.y)
                and ai.can_hurt(u.type, t.type) and (u.category == "ship" or ai.reach(u.x, u.y, t.x, t.y)) then
            return t
        end
    end
end

function M.intercept(memory, player)
    local ex = memory.ex
    for _, id in ipairs(ex.ids) do
        local u = R.unit(id)
        if u and u.player == memory.me and (u.category == "ship" or u.category == "soldier")
                and not u.inside and (u.attack or 0) > 0
                and (u.action == "idle" or u.action == "move" or u.action == "explore") then
            local t = exposed(memory, u, player)
            if t then
                local result = ai.attack({u.id}, t.id)
                print(string.format("classic_lua sweep.scout id=%d target=%d class=%s at=%d,%d result=%s",
                    u.id, t.id, t.type, t.x, t.y, result))
                if result == "ok" then
                    ex.interrupted = ex.interrupted or {}
                    ex.interrupted[u.id] = ex.interrupted[u.id] or {u.x, u.y}
                    R.touch(u.id)
                end
            elseif u.action == "idle" and ex.interrupted and ex.interrupted[u.id] then
                -- After a chase, pass the point where we first fired
                -- once before exploring elsewhere. Never target fog.
                local origin = ex.interrupted[u.id]
                if origin ~= "returning" and (origin[1] ~= u.x or origin[2] ~= u.y)
                        and ai.move({u.id}, origin[1], origin[2]) == "ok" then
                    ex.interrupted[u.id] = "returning"
                else
                    ex.interrupted[u.id] = nil
                    ai.explore({u.id})
                end
            end
        end
    end
end

-- One idle hull is spare when two other armed ships are already
-- on guard. Only count distinct, live defenders. An unfilled slot
-- for a different class in a defensive patrol cannot use this hull.
local function spare_ship(memory, id, groups)
    if not memory.spears or not U.hire_for_jobs(memory) then return end
    local ship = R.unit(id)
    if not ship then return end
    local guards, seen = 0, {}
    for _, g in ipairs(groups) do
        if g.sea then
            local defending = g.mission == 1 and g.task == "defend"
            for _, slot in ipairs(g.slots or {}) do
                if not defending or slot.c == ship.type then return end
            end
            if defending and guards < 2 then
                for _, held in ipairs(g.units) do
                    local u = R.unit(held)
                    if u and u.player == memory.me and u.category == "ship" and u.id ~= id
                            and not seen[u.id] and not u.inside and (u.attack or 0) > 0
                            and not ai.class(u.type).is_transport then
                        seen[u.id] = true
                        guards = guards + 1
                        if guards == 2 then break end
                    end
                end
            end
        end
    end
    return guards >= 2
end

-- A late scout may finish exploring one part of the sea while
-- ordinary exploration is disabled. Resume it or draft a spare.
-- The single ship ordered for an empty fleet is itself the patrol.
-- See docs/Ai/CLASSIC_FINAL_TARGETS.md for the galleon on 49011.
function M.search_water(memory)
    local ex = memory.ex
    for _, id in ipairs(ex.ids) do
        local u = R.unit(id)
        if u and u.player == memory.me and u.category == "ship" then
            ex.patrol = nil
            if u.action == "idle" and not u.inside and not memory.cp.explore_enabled
                    and not (ex.interrupted and ex.interrupted[u.id]) then
                ai.explore({u.id})
            end
            return
        end
    end
    local free = ai.units{category="ship", held="engine", idle=true, limit=8}
    if #free == 0 then return end
    local groups = memory.army and require("lib.groups").all(memory.army) or {}
    local spare = #free == 1 and spare_ship(memory, free[1], groups)
    if #free < 2 and not ex.patrol and not spare then return end
    -- The army fills waiting slots just after this check.
    if not spare then
        for _, g in ipairs(groups) do
            if g.sea and g.slots and #g.slots > 0 then return end
        end
    end
    for _, id in ipairs(free) do
        local u = R.unit(id)
        if u and (#free >= 2 or u.type == ex.patrol or spare)
                and (u.attack or 0) > 0 and not u.inside and not ai.class(u.type).is_transport then
            if ai.take({id}) ~= 1 then return end
            if ai.explore({id}) == "ok" then
                ex.patrol = nil
                ex.ids[#ex.ids + 1] = id
                print(string.format("classic_lua sweep.water id=%d class=%s", id, u.type))
            else
                ai.release({id})
            end
            R.touch(id)
            return
        end
    end
end

-- Cover the near side of the map with the opening dog before
-- letting it follow the engine's general exploration goal.
local function survey(view, memory, u)
    if u.type ~= "domestic_wolf" or not memory.spears or view.era > ERA.stone
            or not U.hire_for_jobs(memory) then return false end
    local tx, ty = R.town(view)
    if not tx then return false end
    -- A movement order may be accepted without revealing the tile.
    -- Move on to a different patch when that happens.
    local ex = memory.ex
    local skip = ex.survey_skip or {}
    local x, y = ai.unexplored(tx, ty, {grid = 4, skip = skip})
    if not x or R.d2(tx, ty, x, y) > D.MINE_RADIUS^2 or R.enemy_near(x, y) or R.danger_at(memory, x, y)
            or not ai.reach(u.x, u.y, x, y) then return false end
    if ai.move({u.id}, x, y) ~= "ok" then return false end
    if #skip == 8 then table.remove(skip, 1) end
    skip[#skip + 1] = {x, y}
    ex.survey_skip = skip
    print(string.format("classic_lua scout.survey id=%d x=%d y=%d", u.id, x, y))
    return true
end

function M.step(view, memory)
    local cp = memory.cp
    local ex = memory.ex
    if ex == nil then
        ex = {ids = {}, next = 0}
        memory.ex = ex
    end
    local opening = memory.spears and view.era == ERA.prehistoric
    local active = cp.explore_enabled or opening
    if view.time < ex.next or (not active and view.time % 30000 >= 1000) then return end
    -- An upgrade forwards the old ID temporarily. Keep the new one
    -- before the old lookup expires. A conversion can also forward.
    local keep, seen, interrupted = {}, {}, nil
    for _, id in ipairs(ex.ids) do
        local u = R.unit(id)
        if u and u.player == memory.me and not seen[u.id] then
            seen[u.id] = true
            keep[#keep + 1] = u.id
            if ex.interrupted and (ex.interrupted[id] or ex.interrupted[u.id]) then
                interrupted = interrupted or {}
                interrupted[u.id] = ex.interrupted[id] or ex.interrupted[u.id]
            end
        end
    end
    ex.ids, ex.interrupted = keep, interrupted
    if not active then return end
    ex.next = view.time + 30000
    local land, sea, air, space = 0, 0, 0, 0
    for _, id in ipairs(ex.ids) do
        local u = R.unit(id)
        local d = u ~= nil and ai.class(u.type).domain or "land"
        if d == "sea" then
            sea = sea + 1
        elseif d == "air" then
            air = air + 1
        elseif d == "space" then
            space = space + 1
        else
            land = land + 1
        end
    end
    local dog = opening and land == 0 and canine(view, memory, ex)
    if cp.explore_enabled and not dog and land < T.b(memory, "num_land_explorers") then
        local class = best_class(view)
        if class ~= nil then
            -- the personnel's draft: a free unit of the class, else one requested (picked up when it is trained)
            draft(view, memory, ex, class)
        end
    end
    -- the sea explorers: the dock researched, water on the map (gDCGameSpeed: the water tiles)
    local dock = U.class_tech(view, "b_dock")
    if cp.explore_enabled and sea < T.b(memory, "num_sea_explorers") and dock ~= nil and dock.researched and not dock.obsolete
            and (memory.t.water_tiles or 0) > 0 then
        local class = best_sea_class(view)
        if class ~= nil then
            draft(view, memory, ex, class)
        end
    end
    -- the space explorers: as many as the sea explorers (the C++ reads num_sea_explorers here), once the space dock
    -- is researched, with space on the map
    local sdock = U.class_tech(view, "b_space_dock")
    if cp.explore_enabled and space < T.b(memory, "num_sea_explorers") and sdock ~= nil and sdock.researched and not sdock.obsolete
            and (memory.t.space_tiles or 0) > 0 then
        local class = best_domain_class(view, "space")
        if class ~= nil then
            draft(view, memory, ex, class, true)
        end
    end
    -- the air explorers: once the first attack has started, the airport researched
    local airport = U.class_tech(view, "b_airport")
    if cp.explore_enabled and cp.attack_started and air < T.b(memory, "num_air_explorers") and airport ~= nil and airport.researched
            and not airport.obsolete then
        local class = best_domain_class(view, "air")
        if class ~= nil then
            draft(view, memory, ex, class, true)
        end
    end
    local stance = memory.t.difficulty == 0 and 0 or (memory.t.difficulty == 2 and 3 or nil)
    for _, id in ipairs(ex.ids) do
        local u = R.unit(id)
        -- (an aircraft inside its airport or carrier goes out too: the C++'s air traffic type)
        if u ~= nil and (u.action == "idle" and u.inside == nil
                or u.action == "inside" and aircraft(u.type)) then
            if stance ~= nil and u.inside == nil then
                ai.stance({id}, stance)
            end
            if ex.interrupted then ex.interrupted[id] = nil end
            if not survey(view, memory, u) then ai.explore({id}) end
        end
    end
end

return M
