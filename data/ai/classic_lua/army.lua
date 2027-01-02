-- The classic's army in Lua (the classic port; ORIGIN in this folder): EECPCombatManager::Update's attack,
-- EECPAttackCommander's groups (CreateGroup, MakePlan, DropSpentGroups), EECPUnitSelector's composition
-- (ComputeGroupSize, the held, counter and favourite requirements), EECPPersonnel's requests (a slot per class: a free
-- unit of the class, else one ordered; the deadline), the sub-groups' life (wait for units, gather at the rally
-- point, the task: AssignLandTask's territory target, else EECPDefenseCommander::AssignSubGroupTask's ladder) and
-- EECPDefenseCommander with its EECPMilitaryAidPackages (AidOwnTowns, SendAid, SendBestSubGroup, CounterAttack,
-- PlanAid, CreateDefendGroup, GetUnitAllowance, ComputeTownThreat, Gather, Deploy, Recall).
--
-- A sub-group is a lib.groups group (its soldiers held by the script) with the classic's fields: kind (0 attack,
-- 1 defence), mission (0 none, 1 defend, 2 attack, 3 aid), the Personnel slots, the phase (wait, gather, task).
-- lib.groups moves and fights it: attack (a territory target, then what it meets), defend (a place and a radius).
-- require("classic_lua.army").
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local G = require("lib.groups")
local SIEGE = require("classic_lua.siege")
local NAVY = require("lib.navy")
local FERRY = require("classic_lua.ferry")
local TAC = require("lib.tactics")   -- Age of AI's combat tactics, each off unless a variant turns it on (main.configure)
local C = T.C

local M = {}
M.dispatch = require("classic_lua.dispatch")

local REQUEST_MS = 600000        -- EECPPersonnelRequest's deadline
local GROUPS_A_STEP = 8           -- lib.groups' step_max (the instruction budget)
local GROUPS_USED_K = 550         -- lib.groups' step_used_k: no further group past 55% of the step's budget
local GATHER_MS = 30000          -- EECPAttackSubGroup::HasGathered: the longest wait at the rally point
local DROP_MS = 45000            -- EECPAttackCommander::DropSpentGroups' period
local REGION = 9                 -- EEInfluenceTable's region size (tiles)
local ARMY_JOIN2 = 144           -- EECPIArmy::mJoinDistanceSq
local OWN_ARMY_RANGE2 = 225      -- kDCOwnArmyRange (and 1 / kDCOwnArmyFactor)
local DEPLOY_RANGE2 = 1200       -- MilitaryAidPackage::Deploy: groups this near the town's hull answer
local DEPLOY_NEAR2 = 144
local GUARD_RADIUS = 12          -- DEVIATION: a defence task's reach (the sub-group's target scan), lib.groups defend
local FOREST_RANGE = 35          -- AssignSubGroupTask: forests within squared distance 1225
local CITIZEN_DEATHS = 20        -- NoteThreat: more citizens lost in a region than this sends the army there

local KIND_SPECIAL, KIND_SIEGE, KIND_ARTILLERY, KIND_HERO, KIND_ANTI_TANK, KIND_ANTI_AIR = 3, 0x14, 0x10, 0x1b, 1, 0xd
local KIND_ANTI_SUB_HELICOPTER, KIND_MECH_ZEUS, KIND_SUBMARINE = 0x1c, 0x1e, 0x15
local KIND_CARRIER = 0xf                -- kAIKindAircraftCarrier
local CARRIER = "s11_enterprise_aircraft_carrier"
-- A sea carrier is a mobile flight deck. The engine lists it as a building.
local DECKS = {CARRIER, "s13_nexus_carrier", "s11_japanese_flattop_carrier"}
local SPACE_CARRIER = C.space_carrier
-- EECPUGatherCarrierFightersCount's carrier fighters (the three the data has)

local function army(memory)
    local a = memory.army
    if a == nil then
        a = {next_drop = 0, next_defense = 0, packages = {}, deaths = {}, damage = {}, hits = {}, files = {}}
        memory.army = a
    end
    return a
end

local function d2(ax, ay, bx, by)
    local dx, dy = ax - bx, ay - by
    return dx * dx + dy * dy
end

local function cls(name)
    return R.class_of(name)
end

-- ---------------------------------------------------------------------------------------------------------------
-- What is seen (EECPIntelligence, fog-honest: DEVIATION, the classic's files read every unit of a player)

-- the own military (CountMilitaryUnits' land units: soldiers and siege), records
local function own_military()
    return R.memo("army_own", function()
        local ids = ai.units{category = "soldier"}
        for _, id in ipairs(ai.units{category = "siege"}) do
            ids[#ids + 1] = id
        end
        local out = {}
        if #ids == 0 then
            return out
        end
        local cols = ai.get(ids, {"x", "y", "type", "held", "inside"})
        for k = 1, #ids do
            if cols.x[k] ~= nil then
                out[#out + 1] = {id = ids[k], x = cols.x[k], y = cols.y[k], type = cols.type[k], held = cols.held[k],
                                 inside = cols.inside[k]}
            end
        end
        return out
    end)
end

-- the own aircraft and helicopters (category "air"), records with their base (the airport or carrier they return to)
local function own_air()
    return R.memo("army_air", function()
        local ids = ai.units{category = "air"}
        local out = {}
        if #ids == 0 then
            return out
        end
        local cols = ai.get(ids, {"x", "y", "type", "held", "inside", "base"})
        for k = 1, #ids do
            if cols.x[k] ~= nil then
                out[#out + 1] = {id = ids[k], x = cols.x[k], y = cols.y[k], type = cols.type[k], held = cols.held[k],
                                 inside = cols.inside[k], base = cols.base[k]}
            end
        end
        return out
    end)
end

-- the own land strength (the file's land strength: the classes' influence)
local function own_strength()
    return R.memo("army_strength", function()
        local s = 0
        for _, u in ipairs(own_military()) do
            s = s + (cls(u.type).influence or 0)
        end
        return s
    end)
end

-- the own warships (the sea units of the classic's files: ships, not fishing boats or transports), records
local function own_ships()
    return R.memo("army_ships", function()
        local ids = ai.units{category = "ship"}
        for _, id in ipairs(ai.units{category = "building", type = DECKS, built = true}) do
            ids[#ids + 1] = id
        end
        local out = {}
        if #ids == 0 then
            return out
        end
        local cols = ai.get(ids, {"x", "y", "type", "held", "inside"})
        for k = 1, #ids do
            if cols.x[k] ~= nil then
                out[#out + 1] = {id = ids[k], x = cols.x[k], y = cols.y[k], type = cols.type[k], held = cols.held[k],
                                 inside = cols.inside[k]}
            end
        end
        return out
    end)
end

-- lib.tactics POOL: the land soldiers in no group, held by the script in a defence group at home (role "pool"), an
-- id set; nil when the tactic is off
local function pool_set(memory)
    if not TAC.opts.pool then
        return nil
    end
    local g = G.role(army(memory), "pool")
    local set = {}
    for _, id in ipairs(g ~= nil and g.units or {}) do
        set[id] = true
    end
    return set
end

-- the free soldiers and warships (Personnel's pool: the engine holds them; with lib.tactics POOL the pool group's
-- too), {id -> record}, and a list in id order
local function free_pool(memory)
    local pool, list = {}, {}
    local ours = memory ~= nil and pool_set(memory) or nil
    for _, src in ipairs({own_military(), own_ships(), own_air()}) do
        for _, u in ipairs(src) do
            -- Parked planet fighters come from the soldier roster.
            if (u.held == "engine" or (ours ~= nil and ours[u.id]))
                    and (u.inside == nil or src == own_air() or cls(u.type).planet_spaceship)
                    and (cls(u.type).speed or 0) > 0 then
                pool[u.id] = u
                list[#list + 1] = u
            end
        end
    end
    table.sort(list, function(p, q) return p.id < q.id end)
    return pool, list
end

-- a class's domain in the classic's files (AddUnitType): air, sea, space, else land
local function domain_of(c)
    local d = c.domain or "land"
    if d == "air" or d == "sea" or d == "space" then
        return d
    end
    return "land"
end

-- a unit the files count as military (AddUnitType: no citizen or boat; an attack, a calamity power, a medic or a
-- conversion)
local function file_military(c)
    return c.category ~= "citizen" and c.category ~= "boat" and ((c.attack or 0) > 0 or c.converts or c.medic)
end

-- the own file's strength and count per domain (EECPIntelligence's own player file: every own unit)
local function own_domains()
    return R.memo("army_domains", function()
        local out = {land = 0, sea = 0, air = 0, space = 0, n_land = 0, n_sea = 0, n_air = 0, n_space = 0}
        for _, src in ipairs({own_military(), own_ships(), own_air()}) do
            for _, u in ipairs(src) do
                local c = cls(u.type)
                if file_military(c) then
                    local d = domain_of(c)
                    out[d] = out[d] + (c.influence or 0)
                    out["n_" .. d] = out["n_" .. d] + 1
                end
            end
        end
        return out
    end)
end

-- an enemy player's file (EECPIntelligencePlayerFile::Update every 30 s): the military and gatherers known (the
-- most ever remembered at once, DEVIATION), the unit types of its military, its remembered land buildings
local function file_of(memory, player)
    local a = army(memory)
    local now = ai.time()
    local f = a.files[player]
    if f ~= nil and now < f.next then
        return f
    end
    f = f or {military = 0, gatherers = 0}
    local military, gatherers, types, buildings = 0, 0, {}, {}
    local dom = {land = 0, sea = 0, air = 0, space = 0}
    local seen_type = {}
    for _, m in ipairs(ai.memory{player = player}) do
        local c = cls(m.type)
        if m.building then
            if c.domain ~= "sea" then
                buildings[#buildings + 1] = {x = m.x, y = m.y, id = m.id, influence = c.influence or 0}
            end
        elseif c.category == "citizen" then
            gatherers = gatherers + 1
        elseif (c.attack or 0) > 0 or c.converts or c.medic then
            military = military + 1
            if c.category ~= "boat" then
                local d = domain_of(c)
                dom[d] = dom[d] + (c.influence or 0)
            end
            if not seen_type[m.type] then
                seen_type[m.type] = true
                types[#types + 1] = m.type
            end
        end
    end
    -- the strength per domain (the most remembered at once, as the counts)
    f.dom = f.dom or {land = 0, sea = 0, air = 0, space = 0}
    for _, d in ipairs({"land", "sea", "air", "space"}) do
        f.dom[d] = math.max(f.dom[d], dom[d])
    end
    -- with the manifest's sees_all the classic's own file: every unit of the player, seen or not (ai.player_file)
    local pf = memory.t.sees_all and ai.player_file ~= nil and ai.player_file(player) or nil
    if pf ~= nil then
        military = pf.military.land + pf.military.sea + pf.military.air + pf.military.space
        gatherers = pf.gatherers
        types = ai.keys(pf.types)
        f.military, f.gatherers = military, gatherers
        f.dom = {land = pf.strength.land, sea = pf.strength.sea, air = pf.strength.air, space = pf.strength.space}
        f.exact = true
    end
    table.sort(types)
    if not f.exact then
        f.military = math.max(f.military, military)
        f.gatherers = math.max(f.gatherers, gatherers)
    end
    f.types = types
    f.buildings = buildings
    f.next = now + 30000
    f.player = player
    a.files[player] = f
    return f
end

-- the file's strength: military x the military weight + gatherers x the worker weight. DEVIATION: what is known
-- of an enemy is less than the classic's omniscient count; the port takes each count at least at the own (the
-- own military and citizens), so a group is sized as against a mirror of the player when little is known
local function strength_of(view, memory, f)
    local b = memory.t.behavior
    local mil, gat = f.military, f.gatherers
    -- (the mirror only for a player known to have a town or buildings: one never seen with anything, such as a
    -- seat with no units, has the strength the classic's file gives it, nothing)
    if f.exact then
        return (mil * b.military_count_weight_k + gat * b.worker_count_weight_k) // 1000
    end
    local known = #(f.buildings or {}) > 0
    for _, e in ipairs(view.enemies or {}) do
        if e.player == f.player and (e.town_x or -1) >= 0 then
            known = true
        end
    end
    if known then
        mil = math.max(mil, #own_military())
        gat = math.max(gat, view.citizens or 0)
    end
    return (mil * b.military_count_weight_k + gat * b.worker_count_weight_k) // 1000
end

-- the enemy players alive
local function enemies()
    local humans, computers = {}, {}
    for _, p in ipairs(ai.players()) do
        if p.enemy and not p.me then   -- (the classic skips only observers: a player with no units left counts)
            if p.human then
                humans[#humans + 1] = p.id
            else
                computers[#computers + 1] = p.id
            end
        end
    end
    return humans, computers
end

-- EECPIntelligence::GetRandomEnemy
local function random_enemy()
    local humans, computers = enemies()
    for _, id in ipairs(computers) do
        humans[#humans + 1] = id
    end
    if #humans == 0 then
        return nil
    end
    return humans[ai.random(1, #humans)]
end

-- ---------------------------------------------------------------------------------------------------------------
-- Towns (EETown, EEPlayer::AddUnitToTown): the own land buildings (no walls) clustered, a building joining a town
-- whose hull (DEVIATION: the bounding box) it lies in or within 16 tiles of (mReach 256), towns it joins merged;
-- a town's id is its lowest building id, its value its building count

local TOWN_REACH2 = 256

-- the clustering of a list of buildings (ids, and cols with x, y, type)
local function cluster_towns(ids, cols, watch)
    local out, site = {}, nil
    for k = 1, #ids do
        local x, y = cols.x[k], cols.y[k]
        local ty = cols.type[k]
        if x ~= nil and not ty:find("wall") and not ty:find("gate") then
            local joined = nil
            for _, tw in ipairs(out) do
                if not tw.dead then
                    local px = math.max(tw.l, math.min(tw.r, x))
                    local py = math.max(tw.t, math.min(tw.b, y))
                    if d2(px, py, x, y) <= TOWN_REACH2 then
                        if joined == nil then
                            joined = tw
                        else
                            joined.l, joined.r = math.min(joined.l, tw.l), math.max(joined.r, tw.r)
                            joined.t, joined.b = math.min(joined.t, tw.t), math.max(joined.b, tw.b)
                            joined.value = joined.value + tw.value
                            joined.id = math.min(joined.id, tw.id)
                            if tw == site then site = joined end
                            tw.dead = true
                        end
                    end
                end
            end
            if joined == nil then
                joined = {id = ids[k], l = x, r = x, t = y, b = y, value = 1}
                out[#out + 1] = joined
            else
                joined.l, joined.r = math.min(joined.l, x), math.max(joined.r, x)
                joined.t, joined.b = math.min(joined.t, y), math.max(joined.b, y)
                joined.value = joined.value + 1
                joined.id = math.min(joined.id, ids[k])
            end
            if watch == ids[k] then site = joined end
        end
    end
    local keep = {}
    for _, tw in ipairs(out) do
        if not tw.dead then
            tw.cx, tw.cy = (tw.l + tw.r) // 2, (tw.t + tw.b) // 2
            keep[#keep + 1] = tw
        end
    end
    table.sort(keep, function(p, q) return p.id < q.id end)
    return keep, site
end

local function towns()
    return R.memo("army_towns", function()
        local ids = ai.units{category = "building"}
        if #ids == 0 then
            return {}
        end
        return cluster_towns(ids, ai.get(ids, {"x", "y", "type"}))
    end)
end

-- the allies (ai.players: allied, alive, not the player itself), by id
local function allies()
    return R.memo("army_allies", function()
        local me = ai.me()
        local out = {}
        for _, p in ipairs(ai.players()) do
            if p.ally and p.alive and p.id ~= me then
                out[#out + 1] = p.id
            end
        end
        table.sort(out)
        return out
    end)
end

-- an ally's towns: its buildings (allied units are always seen) clustered as the own (the ally's EETowns)
local function ally_towns(player)
    return R.memo("army_ally_towns_" .. player, function()
        local ids = ai.seen{player = player, category = "building"}
        local cols = {x = {}, y = {}, type = {}}
        for k, id in ipairs(ids) do
            local u = ai.unit(id)
            if u ~= nil then
                cols.x[k], cols.y[k], cols.type[k] = u.x, u.y, u.type
            end
        end
        local out = cluster_towns(ids, cols)
        for _, tw in ipairs(out) do
            tw.ally = player
        end
        return out
    end)
end

local function town_by_id(id)
    for _, tw in ipairs(towns()) do
        if tw.id == id then
            return tw
        end
    end
    -- (an allied town an aid package defends: AidAllies)
    for _, p in ipairs(allies()) do
        for _, tw in ipairs(ally_towns(p)) do
            if tw.id == id then
                return tw
            end
        end
    end
    return nil
end

local function hull_contains(tw, x, y)
    return x >= tw.l and x <= tw.r and y >= tw.t and y <= tw.b
end

local function hull_closest(tw, x, y)
    return math.max(tw.l, math.min(tw.r, x)), math.max(tw.t, math.min(tw.b, y))
end

-- the armies (EECPIArmy: land units with attack joined within 12 tiles of an army's bounds): {cx, cy, strength}
local function armies_of(units)
    local list = {}
    for _, u in ipairs(units) do
        local s = cls(u.type).influence or 0
        local joined = nil
        for _, a in ipairs(list) do
            local x = math.max(a.l, math.min(a.r, u.x))
            local y = math.max(a.t, math.min(a.b, u.y))
            if d2(x, y, u.x, u.y) <= ARMY_JOIN2 then
                if joined == nil then
                    joined = a
                else
                    -- merge into the first
                    joined.l, joined.r = math.min(joined.l, a.l), math.max(joined.r, a.r)
                    joined.t, joined.b = math.min(joined.t, a.t), math.max(joined.b, a.b)
                    joined.strength = joined.strength + a.strength
                    a.dead = true
                end
            end
        end
        if joined == nil then
            list[#list + 1] = {l = u.x, r = u.x, t = u.y, b = u.y, strength = s}
        else
            joined.l, joined.r = math.min(joined.l, u.x), math.max(joined.r, u.x)
            joined.t, joined.b = math.min(joined.t, u.y), math.max(joined.b, u.y)
            joined.strength = joined.strength + s
        end
        local keep = {}
        for _, a in ipairs(list) do
            if not a.dead then
                keep[#keep + 1] = a
            end
        end
        list = keep
    end
    for _, a in ipairs(list) do
        a.cx, a.cy = (a.l + a.r) // 2, (a.t + a.b) // 2
    end
    return list
end

-- the enemy armies seen (by player), and the strongest player's id by its armies' strength
local function enemy_armies()
    return R.memo("army_enemies", function()
        local byPlayer = {}
        local ids = ai.seen{enemy = true, armed = true}
        if #ids > 0 then
            local cols = ai.get(ids, {"x", "y", "type", "player", "category"})
            for k = 1, #ids do
                local c = cols.category[k]
                if cols.x[k] ~= nil and (c == "soldier" or c == "siege" or c == "hero") then
                    local p = cols.player[k]
                    byPlayer[p] = byPlayer[p] or {}
                    local l = byPlayer[p]
                    l[#l + 1] = {x = cols.x[k], y = cols.y[k], type = cols.type[k]}
                end
            end
        end
        local out = {}
        for _, p in ipairs(ai.keys(byPlayer)) do
            out[#out + 1] = {player = p, armies = armies_of(byPlayer[p])}
        end
        return out
    end)
end

local function own_armies()
    return R.memo("army_own_armies", function()
        return armies_of(own_military())
    end)
end

-- ComputeTownThreat: the threat (thousandths, 0..1000), the strongest enemy and, with fill, the threat points
-- {x, y, enemy, own} on the hull (the Hard range 55 tiles, Medium 30, Easy 15)
local function town_threat(memory, tw, fill)
    -- Distance is squared from the closest point on this town. On land from Bronze,
    -- fade the inside weights to zero at the edge of the response radius.
    local fade = memory.cp and (memory.cp.era or 0) >= ERA.bronze and U.hire_for_jobs(memory)
    local range = T.by_difficulty(memory, 225, 900, 3025)
    local points = {}
    local function at(x, y)
        for _, p in ipairs(points) do
            if p.x == x and p.y == y then
                return p
            end
        end
        local p = {x = x, y = y, enemy = 0, own = 0}
        points[#points + 1] = p
        return p
    end
    local sum = 0
    local best, best_s = 0, -1
    for _, e in ipairs(enemy_armies()) do
        local total = 0
        for _, a in ipairs(e.armies) do
            total = total + a.strength
            if a.strength > 0 then
                if hull_contains(tw, a.cx, a.cy) then
                    sum = sum + a.strength * 2
                    if fill then
                        local p = at(hull_closest(tw, a.cx, a.cy))
                        p.enemy = p.enemy + a.strength * 3 // 2
                    end
                else
                    local px, py = hull_closest(tw, a.cx, a.cy)
                    local dist = d2(px, py, a.cx, a.cy)
                    if dist < range then
                        local weight = (fade and range - dist or dist) * a.strength
                        sum = sum + (fade and 2 * weight // range or a.strength + weight // range)
                        if fill then
                            local p = at(px, py)
                            p.enemy = p.enemy + (fade and 3 * weight // (2 * range) or weight // range)
                        end
                    end
                end
            end
        end
        if total > best_s or (total == best_s and e.player < best) then
            best, best_s = e.player, total
        end
    end
    for _, a in ipairs(own_armies()) do
        if a.strength > 0 then
            if hull_contains(tw, a.cx, a.cy) then
                sum = sum - a.strength
            else
                local px, py = hull_closest(tw, a.cx, a.cy)
                local dist = d2(px, py, a.cx, a.cy)
                if dist < OWN_ARMY_RANGE2 then
                    local weight = (fade and OWN_ARMY_RANGE2 - dist or dist) * a.strength // OWN_ARMY_RANGE2
                    sum = sum - weight
                    if fill then
                        local p = at(px, py)
                        p.own = p.own + weight
                    end
                end
            end
        end
    end
    local threat = 0
    if sum > 0 then
        local total = own_strength()
        if total > 0 then
            threat = math.min(1000, sum * 1000 // total)
        else
            threat = 1000
        end
    end
    return threat, best, points
end

-- GetWorstThreats: the 3 strongest threat points, the largest net threat first
local function worst_threats(memory, tw)
    local _, _, points = town_threat(memory, tw, true)
    table.sort(points, function(a, b)
        if a.enemy ~= b.enemy then
            return a.enemy > b.enemy
        end
        return a.x * 10000 + a.y < b.x * 10000 + b.y
    end)
    local out = {}
    for k = 1, math.min(3, #points) do
        out[k] = points[k]
    end
    table.sort(out, function(a, b)
        if a.enemy - a.own ~= b.enemy - b.own then
            return a.enemy - a.own > b.enemy - b.own
        end
        return a.x * 10000 + a.y < b.x * 10000 + b.y
    end)
    return out, points
end

-- ---------------------------------------------------------------------------------------------------------------
-- The unit selector (EECPUnitSelector::Select)

-- GatherCandidates' classes by AI kind (GetScreenedTypesByLine with the currently-buildable screen, then
-- KeepBestClasses: per kind the classes of its latest epoch), of one domain (SplitByDomain: "land" or "sea").
-- DEVIATION: the air and space: NOT STARTED; the classes come from the view's costs (what the player can train)
local function candidate_classes(view, kind, domain)
    domain = domain or "land"
    local byKind = {}
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k = cls(c.type)
            local t = U.class_tech(view, c.type)
            if k.domain == domain and (k.speed or 0) > 0 and (k.epoch or 0) <= view.epoch
                    and (k.attack_unit or k.defense_unit) and not k.is_transport
                    and t ~= nil and not t.obsolete and (k.ai_kind or 0) ~= 0 then
                -- FilterByStrategy: an attack group keeps the attack units, a defence group the defence units
                -- (the strategies of kind 4 and 5 keep both)
                if (kind == 0 and k.attack_unit) or (kind == 1 and k.defense_unit) or kind == 4 or kind == 5 then
                    byKind[k.ai_kind] = byKind[k.ai_kind] or {}
                    local l = byKind[k.ai_kind]
                    l[#l + 1] = c.type
                end
            end
        end
    end
    for _, ak in ipairs(ai.keys(byKind)) do
        local l = byKind[ak]
        local top = -1
        for _, name in ipairs(l) do
            top = math.max(top, cls(name).epoch or 0)
        end
        local keep = {}
        for _, name in ipairs(l) do
            if (cls(name).epoch or 0) == top then
                keep[#keep + 1] = name
            end
        end
        table.sort(keep)
        byKind[ak] = keep
    end
    return byKind
end

-- IsFavoriteLand
local function favorite_land_ok(name)
    local k = cls(name)
    local ak = k.ai_kind or 0
    return (k.speed or 0) > 0 and (k.attack or 0) > 0 and ak ~= KIND_HERO and not k.medic and not k.converts
        and ak ~= KIND_ANTI_TANK and ak ~= KIND_SPECIAL and ak ~= KIND_SIEGE and ak ~= KIND_ANTI_AIR
        and ak ~= KIND_ARTILLERY and not k.is_transport and not k.mine
end
M.favorite_land_ok = favorite_land_ok

-- the military share of the population limit: 1 - the citizen share, 95% in a wonder race (kCMFactor)
local function military_share_k(memory)
    local a = memory.army
    if a ~= nil and a.race then
        return 950
    end
    return 1000 - memory.t.behavior.citizen_percentage_k
end

-- GetUnitsAvailable: the military room, (the military share - military / limit) x the limit, up
local function units_available(view, memory)
    local cap = view.population_cap
    if cap <= 0 then
        return 0
    end
    local military = U.military(view, memory, true)
    local v = military_share_k(memory) * cap - military * 1000
    return v > 0 and (v + 999) // 1000 or v // 1000
end

-- GetUnitLimit
local function unit_limit(view, memory)
    return view.population_cap * military_share_k(memory) // 1000
end

-- GetDomainShare(sea): the water's share of the map's tiles (x 0.85..1.15), cut by the own sea strength against the
-- target's (or by the own sea units' count when the target has none at sea), then pulled toward the target's sea
-- share of its strength by the air unit weight (as the original: GetAirUnitWeight); thousandths. 0 without a sea
local function sea_share(memory, f)
    local t = memory.t
    if (t.largest_sea or 0) == 0 then
        return 0
    end
    local water, space, land = t.water_tiles or 0, t.space_tiles or 0, t.land_tiles or 0
    local total = water + space + land
    if total <= 0 then
        return 0
    end
    local tdom = f.dom or {land = 0, sea = 0, air = 0, space = 0}
    local tsum = tdom.land + tdom.sea + tdom.air + tdom.space
    local own = own_domains()
    local share = tsum ~= 0 and tdom.sea * 1000 // tsum or 0
    local ratio
    if tdom.sea > 0 then
        ratio = own.sea ~= 0 and own.sea * 1000 // tdom.sea or 1000 - share
    else
        ratio = own.n_sea * 1000
    end
    local result = 0
    local fraction = water * 1000 // total
    if fraction > 0 then
        result = ai.random(850, 1150) * fraction // 1000
        if result > 1000 then
            result = fraction
        end
        if result > 0 then
            if ratio >= 1000 then
                result = result * 1000 // ratio
            elseif ratio > 0 then
                result = (1000 - ratio) * result // 1000
            else
                result = T.random_k() * result // 1000
            end
        end
    end
    if share > 0 and result > 0 then
        result = memory.t.behavior.air_unit_weight_k * (share - result) // 1000 + result
        result = math.max(0, math.min(1000, result))
    end
    return result
end

-- ComputeDomainShares' air share (from the Atomic Age - WW1): a weight, the target's town across water 0.1-0.3, more
-- anti-air units with the target than with the player 0.05-0.2, none of these 0.2-0.35 (planets 0-0.1); the share a
-- random 0.9-1.35 of it, pulled toward the target's air share of its strength by the naval unit weight (as the
-- original: mNavalUnitWeight); thousandths. DEVIATION: the town values' rule (a target town 1.5 x the player's
-- worth: 0.2-0.4) is not ported (the target's town values are not known)
local function air_share(view, memory, f, target)
    if view.era < ERA.atomic_ww1 then
        return 0
    end
    local t = memory.t
    local weight = 0
    local tx, ty = R.town(view)
    local ex, ey
    for _, e in ipairs(view.enemies or {}) do
        if e.player == target and e.town_x ~= nil and e.town_x >= 0 then
            ex, ey = e.town_x, e.town_y
        end
    end
    if tx ~= nil and ex ~= nil and not ai.reach(tx, ty, ex, ey) and not t.space then
        weight = ai.random(100, 300)
    end
    local theirs, ours = 0, 0
    for _, ty2 in ipairs(f.types or {}) do
        if (cls(ty2).ai_kind or 0) == KIND_ANTI_AIR then
            theirs = theirs + 1
        end
    end
    for _, src in ipairs({own_military()}) do
        for _, u in ipairs(src) do
            if (cls(u.type).ai_kind or 0) == KIND_ANTI_AIR then
                ours = ours + 1
            end
        end
    end
    if ours < theirs then
        weight = weight + ai.random(50, 200)
    end
    if weight <= 0 then
        weight = t.planets and ai.random(0, 100) or ai.random(200, 350)
    end
    local result = ai.random(900, 1350) * weight // 1000
    if result > 1000 then
        result = 950
    elseif result < 1 then
        result = 0
    end
    local tdom = f.dom or {land = 0, sea = 0, air = 0, space = 0}
    local tsum = tdom.land + tdom.sea + tdom.air + tdom.space
    if tsum ~= 0 then
        local share = tdom.air * 1000 // tsum
        if share > 0 and result > 0 then
            result = (share - result) * (t.behavior.naval_unit_weight_k or 0) // 1000 + result
            result = math.max(0, math.min(1000, result))
        end
    end
    return result
end

-- the air counterpart of IsFavoriteLand (EECPUSFavoriteUnitsScreen::IsFavoriteAir). DEVIATION: the favourite air type
-- is a random trainable air class of the selection (ChooseFavoriteAirType's screen is not readable)

-- the sea counterpart of IsFavoriteLand (EECPUSFavoriteUnitsScreen::IsFavoriteSea)
local function favorite_sea_ok(name)
    local k = cls(name)
    local ak = k.ai_kind or 0
    return (k.speed or 0) > 0 and (k.attack or 0) > 0 and ak ~= KIND_HERO and not k.medic and not k.converts
        and ak ~= KIND_SPECIAL and not k.is_transport and not k.mine
end
M.favorite_sea_ok = favorite_sea_ok

-- the space counterpart (EECPUSFavoriteUnitsScreen::IsFavoriteSpace): as the sea's, and no anti-air, artillery,
-- siege, anti-submarine helicopter or Mech Zeus kind
function M.favorite_space_ok(name)
    local ak = cls(name).ai_kind or 0
    return favorite_sea_ok(name) and ak ~= KIND_ANTI_AIR and ak ~= KIND_ARTILLERY and ak ~= KIND_SIEGE
        and ak ~= KIND_ANTI_SUB_HELICOPTER and ak ~= KIND_MECH_ZEUS
end

-- FillRequest serves older groups first. The step's cached pool can still include troops just taken into
-- a group, and a held defender need not have come from the pool. Reserve actual members by id and open
-- requests by class. A positive balance is the number left for the free-unit preference.
local function counter_stock(memory, list, held, slots)
    local used, stock = {}, {}
    for _, g in ipairs(G.all(army(memory))) do
        if g.role ~= "pool" then
            for _, id in ipairs(g.units) do
                used[id] = true
            end
        end
        for _, sl in ipairs(g.slots or {}) do
            stock[sl.c] = (stock[sl.c] or 0) - 1
        end
    end
    for _, c in ipairs(held) do
        used[c.id] = true
    end
    for _, name in ipairs(slots) do
        stock[name] = (stock[name] or 0) - 1
    end
    for _, u in ipairs(list) do
        if not used[u.id] then
            used[u.id] = true
            stock[u.type] = (stock[u.type] or 0) + 1
        end
    end
    return stock
end

-- AllocateCounterUnits for one domain: the classes whose family counters the target's types (weights 3/2/1), up to
-- `maximum` classes, each in the choices its weight's times; ceil(n x the RPS factor) picks. -> the slots, n left
local function counter_slots(memory, byKind, weights, stock, n, maximum, siege_limit)
    local b = memory.t.behavior
    local pool = {}
    for _, ak in ipairs(ai.keys(byKind)) do
        for _, name in ipairs(byKind[ak]) do
            pool[#pool + 1] = name
        end
    end
    local limited = 0
    T.shuffle(pool)
    local choices, specials, count = {}, {}, 0
    for i = #pool, 1, -1 do
        local name = pool[i]
        local k = cls(name)
        if k.ai_kind == KIND_SPECIAL then
            specials[#specials + 1] = name
        elseif count < maximum and weights[k.ai_kind] ~= nil then
            if k.medic then
                choices[#choices + 1] = name
            else
                for _ = 1, weights[k.ai_kind] do
                    choices[#choices + 1] = name
                end
                count = count + 1
            end
            if siege_limit ~= nil and (k.ai_kind == KIND_SIEGE or k.ai_kind == KIND_ARTILLERY) then
                limited = limited + 1
                if limited >= siege_limit then
                    weights[k.ai_kind] = nil
                end
            end
        end
    end
    local slots = {}
    if #choices > 0 then
        local factor = memory.t.island and b.rps_selection_islands_k or b.rps_selection_non_islands_k
        local picks = (n * factor + 999) // 1000
        for _ = 1, picks do
            local name
            if #specials > 0 and T.random_k() < b.specialized_unit_chance_k then
                name = specials[ai.random(1, #specials)]
                -- Temple units have their own allocation. A special roll
                -- for every counter bypassed both the group and player limits.
                if name == "priest" or name == "emissary" or name == "prophet" then name = nil end
            end
            if not name then
                -- TakeUnitClass(the first choice): a free unit of it when there is one
                local first = choices[1]
                if (stock[first] or 0) > 0 then
                    name = first
                    stock[first] = stock[first] - 1
                else
                    name = choices[ai.random(1, #choices)]
                end
            end
            slots[#slots + 1] = name
            n = math.max(n - 1, 0)
        end
    end
    return slots, n
end

-- the favourite of a domain (AllocateFavoriteUnits): the player's favourite type when available, else a random
-- favourite candidate of the domain's classes; nil for none
local function favorite_of(view, fav, domain, byKind, ok_fn)
    if fav ~= nil then
        local t = U.class_tech(view, fav)
        if cls(fav).domain == domain and t ~= nil and t.available then
            return fav
        end
    end
    local list2 = {}
    for _, ak in ipairs(ai.keys(byKind)) do
        for _, name in ipairs(byKind[ak]) do
            local t = U.class_tech(view, name)
            if t ~= nil and t.available and ok_fn(name) then
                list2[#list2 + 1] = name
            end
        end
    end
    return #list2 > 0 and list2[ai.random(1, #list2)] or nil
end

-- A defence group can take one converter alongside its soldiers. The
-- Emissary replaces the Priest for some civilizations. Share the one
-- position across both classes, including plans made earlier this step.
function M.defense_priest(view, memory, byKind)
    for _, g in ipairs(G.all(army(memory))) do
        for _, sl in ipairs(g.slots or {}) do
            if sl.c == "priest" or sl.c == "emissary" then return end
        end
    end
    for _, name in ipairs({"priest", "emissary"}) do
        if U.is_requested(memory, name) then return end
        local id = R.of_type(name)[1]
        if id then
            local u = ai.unit(id)
            if u and u.held == "engine" and not u.inside and u.action == "idle" then return name end
            return
        end
    end
    -- An optional support position never starts a new temple.
    for _, name in ipairs(byKind[KIND_SPECIAL] or {}) do
        if name == "priest" or name == "emissary" then
            local t = U.class_tech(view, name)
            if t and t.producible and #U.producers(view, name, true) > 0
                    and view.support and view.support[name] then return name end
        end
    end
end

-- Keep the classic's chance and count draws for both classes so that
-- unrelated selections use the same stream until a temple pick changes.
-- Classic issues conversion orders through attack, but has no spell
-- orders for a Prophet. Leave those places to the regular troops.
local function special_slots(view, memory, kind, numLand, numUnits, list, cands, held, byKind)
    local b = memory.t.behavior
    local slots = {}
    local cap = view.population_cap
    local specs = {{name = "priest", chance = b.priest_chance_k, max = b.priest_max_per_group},
                   {name = "prophet", chance = b.prophet_chance_k, max = b.prophet_max_per_group}}
    for _, sp in ipairs(specs) do
        local k = cls(sp.name)
        local takes = kind == 4 or kind == 5 or (k.attack_unit and kind == 0) or (k.defense_unit and kind == 1)
        if numLand > 0 and (sp.name == "priest" or numUnits > 1) and takes and T.random_k() <= (sp.chance or 0) then
            ai.random(1, math.max(math.min(sp.max or 0, numLand - 1), 1))
            if sp.name == "priest" and kind == 1 and numLand >= 4 and (sp.max or 0) > 0
                    and (sp.chance or 0) > 0 and (b.priest_pop_percentage_k or 0) * cap > 0 then
                local name = M.defense_priest(view, memory, byKind)
                if name then
                    slots[#slots + 1] = name
                    numLand = numLand - 1
                end
            end
        end
    end
    -- the heroes (AI kind 0x1b): by hero_chance with more than one unit in the group, 1 .. hero_max_per_group, under
    -- hero_pop_percentage of the limit: a free one taken, else the held heroes, else a random hero class of the
    -- candidates. DEVIATION: the game's hero limit (GetHeroLimit) is not read
    local heroes = byKind[KIND_HERO]
    if numLand > 0 and numUnits > 1 and T.random_k() <= (b.hero_chance_k or 0) and heroes ~= nil and #heroes > 0 then
        local wanted = ai.random(1, math.max(math.min(b.hero_max_per_group or 0, numLand - 1), 1))
        local have = 0
        for _, u in ipairs(own_military()) do
            if (cls(u.type).ai_kind or 0) == KIND_HERO then
                have = have + 1
            end
        end
        for _, g in ipairs(G.all(army(memory))) do
            for _, sl in ipairs(g.slots or {}) do
                if (cls(sl.c).ai_kind or 0) == KIND_HERO then
                    have = have + 1
                end
            end
        end
        local limit = ((b.hero_pop_percentage_k or 0) * cap + 999) // 1000
        if have < limit then
            wanted = math.min(wanted, limit - have)
            local taken = nil
            for _, u in ipairs(list) do
                if (cls(u.type).ai_kind or 0) == KIND_HERO then
                    taken = u.type
                    break
                end
            end
            if taken ~= nil then
                slots[#slots + 1] = taken
                wanted = wanted - 1
            end
            for _, c in ipairs(cands) do
                if wanted <= 0 then
                    break
                end
                if (cls(c.type).ai_kind or 0) == KIND_HERO and not c.taken then
                    c.taken = true
                    held[#held + 1] = c
                    numLand = math.max(numLand - 1, 0)
                    wanted = wanted - 1
                end
            end
            if wanted > 0 then
                local name = heroes[ai.random(1, #heroes)]
                for _ = 1, wanted do
                    numLand = math.max(numLand - 1, 0)
                    slots[#slots + 1] = name
                end
            end
        end
    end
    return slots, numLand
end

-- Select: the classes of a new group's slots and the held units it takes, land and sea. kind 0 attack, 1 defence.
-- The candidates are the free soldiers and warships (and, for an attack, the defence groups' soldiers:
-- GatherDefendingUnits). ComputeDomainShares: the sea share (GetDomainShare); the air share (from WW1) and space:
-- NOT STARTED
local function select_units(view, memory, kind, target, naval, domain)
    local b = memory.t.behavior
    local mem = army(memory)
    local pool, list = free_pool(memory)
    local cands = {}
    for _, u in ipairs(list) do
        cands[#cands + 1] = {id = u.id, type = u.type}
    end
    if kind == 0 then
        for _, g in ipairs(G.all(mem)) do
            if g.mission == 1 and g.phase == "task" and g.state ~= "fighting" then
                for _, id in ipairs(g.units) do
                    local u = R.unit(id)
                    if u ~= nil and u.inside == nil and (u.attack or 0) > 0 then
                        cands[#cands + 1] = {id = id, type = u.type, from = g.id}
                    end
                end
            end
        end
    end
    local f = file_of(memory, target)
    local strength = strength_of(view, memory, f)
    if naval ~= nil then
        -- (CheckNaval's strategy: the count set, the sea's share 100, a counter requirement and the favourites)
        return M.select_naval(view, memory, kind, f, strength, list, naval, domain)
    end
    -- ComputeGroupSize
    local share
    if kind == 1 then
        share = T.random(b.defense_group_size_min, b.defense_group_size_max)
    else
        share = T.random(b.attack_group_size_min, b.attack_group_size_max)
    end
    local count = share * strength // 100
    if count > 0 then
        if kind == 0 then
            count = count * T.by_difficulty(memory, b.attack_group_modifier_easy, b.attack_group_modifier_medium,
                b.attack_group_modifier_hard) // 100
        end
    else
        count = 1
    end
    local room = units_available(view, memory)   -- (+ ChooseUnitsToKill: NOT STARTED, 0)
    local held_n, favorites, counters = 0, true, true
    if count > room then
        if room > 0 then
            held_n = count - room
            local short = #cands - held_n
            if short < 0 then
                count = count + short
            end
            held_n = math.min(held_n, #cands)
        else
            count = math.min(count, #cands)
            favorites, counters = false, false
            held_n = count
        end
    end
    if count <= 0 then
        return nil
    end
    -- ComputeDomainShares and Calculate: the air's count (from WW1), the sea's on what is left (the cap x a share
    -- must make a unit), the rest land
    local numSea, numAir = 0, 0
    local air_k = air_share(view, memory, f, target)
    local sea_k = math.min(sea_share(memory, f), 1000 - air_k)
    local cap = view.population_cap
    local land_k = 1000 - sea_k - air_k
    if land_k < 1 then
        land_k = 0
    end
    local sum = 0
    if air_k > 0 and cap * air_k // 1000 > 0 then
        sum = sum + air_k
    else
        air_k = 0
    end
    if sea_k > 0 and cap * sea_k // 1000 > 0 then
        sum = sum + sea_k
    else
        sea_k = 0
    end
    if land_k > 0 and cap * land_k // 1000 > 0 then
        sum = sum + land_k
    end
    if sum > 0 and sea_k > 0 then
        numSea = sea_k * count // sum
    end
    if sum > 0 and air_k > 0 then
        numAir = air_k * count // sum
    end
    local byKind = candidate_classes(view, kind, "land")
    local seaKind = candidate_classes(view, kind, "sea")
    local airKind = candidate_classes(view, kind, "air")
    -- RedistributeDomainCounts: a domain with no class gives its count to land
    if numSea > 0 and #ai.keys(seaKind) == 0 then
        numSea = 0
    end
    if numAir > 0 and #ai.keys(airKind) == 0 then
        numAir = 0
    end
    local numLand = count - numSea - numAir
    local held, slots = {}, {}
    -- Retain the source of a slot through the battery mix. A favorite
    -- drawn later in the same selection can have the same class.
    local counter_picks = view.gun_infantry and kind == 0 and {} or nil
    -- AllocateHeldUnits: the most common classes first (up to 9 classes), each domain within its count
    if held_n > 0 then
        local counts = {}
        for _, c in ipairs(cands) do
            local k = cls(c.type)
            if (k.ai_kind or 0) ~= KIND_HERO then
                counts[c.type] = (counts[c.type] or 0) + 1
            end
        end
        local wanted = held_n
        for _ = 0, 8 do
            if wanted <= 0 then
                break
            end
            local best, bn = nil, 0
            for _, t in ipairs(ai.keys(counts)) do
                if counts[t] > bn then
                    best, bn = t, counts[t]
                end
            end
            if best == nil then
                break
            end
            local dom = domain_of(cls(best))
            local sea = dom == "sea"
            local airc = dom == "air"
            local take = math.min(bn, wanted, sea and numSea or airc and numAir or numLand)
            for _, c in ipairs(cands) do
                if take <= 0 then
                    break
                end
                if c.type == best and not c.taken then
                    c.taken = true
                    held[#held + 1] = c
                    take = take - 1
                    wanted = wanted - 1
                    if sea then
                        numSea = numSea - 1
                    elseif airc then
                        numAir = numAir - 1
                    else
                        numLand = numLand - 1
                    end
                end
            end
            counts[best] = nil
        end
    end
    -- AllocateSpecialUnits: a defensive converter and the heroes
    do
        local got
        got, numLand = special_slots(view, memory, kind, numLand, count, list, cands, held, byKind)
        for _, name in ipairs(got) do
            slots[#slots + 1] = name
        end
    end
    -- AllocateSpecialUnits' aircraft carriers: with a sea count and more than one unit, by the carrier chance, 1 up
    -- to the most per group (less one sea unit), while the carriers (own and asked for) stay under their share of the
    -- military room; a class of the carriers' kind among the sea candidates (as the C++: none, no carriers)
    do
        local b = memory.t.behavior
        local ck = cls(CARRIER)
        local takes = kind == 4 or kind == 5 or (ck.attack_unit and kind == 0) or (ck.defense_unit and kind == 1)
        if numSea > 0 and count > 1 and ck.ai_kind ~= nil and takes and T.random_k() <= (b.carrier_chance_k or 0) then
            local wanted = ai.random(1, math.max(math.min(b.carrier_max_per_group or 0, numSea - 1), 1))
            local have = 0
            for _, u in ipairs(own_ships()) do
                if (cls(u.type).ai_kind or 0) == KIND_CARRIER then
                    have = have + 1
                end
            end
            for _, g in ipairs(G.all(army(memory))) do
                for _, sl in ipairs(g.slots or {}) do
                    if (cls(sl.c or sl).ai_kind or 0) == KIND_CARRIER then
                        have = have + 1
                    end
                end
            end
            local limit = ((b.carrier_pop_percentage_k or 0) * unit_limit(view, memory) + 999) // 1000
            if have < limit then
                wanted = math.min(wanted, limit - have)
                local names = {}
                for _, ak in ipairs(ai.keys(seaKind)) do
                    for _, name in ipairs(seaKind[ak]) do
                        if (cls(name).ai_kind or 0) == KIND_CARRIER then
                            names[#names + 1] = name
                        end
                    end
                end
                table.sort(names)
                if #names > 0 then
                    local pick = names[ai.random(1, #names)]
                    for _ = 1, wanted do
                        if numSea <= 0 then
                            break
                        end
                        slots[#slots + 1] = pick
                        numSea = numSea - 1
                    end
                end
            end
        end
    end
    -- AllocateCounterUnits: the families that counter the target's unit types, weighted 3/2/1 (WeighCounters: the
    -- families with a candidate class), the sea (3-5 classes) before the land (2-6, the siege share)
    if counters and (numLand > 0 or numSea > 0) then
        local all = {}
        for _, ak in ipairs(ai.keys(byKind)) do
            all[ak] = true
        end
        for _, ak in ipairs(ai.keys(seaKind)) do
            all[ak] = true
        end
        for _, ak in ipairs(ai.keys(airKind)) do
            all[ak] = true
        end
        local weights = {}
        for _, t in ipairs(f.types or {}) do
            local k = cls(t)
            local ws = {3, 2, 1}
            for i, ck in ipairs(k.counters or {}) do
                if ck ~= 0 and all[ck] then
                    weights[ck] = (weights[ck] or 0) + ws[i]
                end
            end
        end
        if #ai.keys(weights) > 0 then
            local stock = counter_stock(memory, list, held, slots)
            if numAir > 0 then
                local got
                got, numAir = counter_slots(memory, airKind, weights, stock, numAir, ai.random(3, 5), nil)
                for _, name in ipairs(got) do
                    slots[#slots + 1] = name
                end
            end
            if numSea > 0 then
                local got
                got, numSea = counter_slots(memory, seaKind, weights, stock, numSea, ai.random(3, 5), nil)
                for _, name in ipairs(got) do
                    slots[#slots + 1] = name
                end
            end
            if numLand > 0 then
                local got
                got, numLand = counter_slots(memory, byKind, weights, stock, numLand, ai.random(2, 6),
                    (b.siege_weapon_percentage_k * numLand + 999) // 1000)
                for _, name in ipairs(got) do
                    slots[#slots + 1] = name
                    if counter_picks then counter_picks[#slots] = name end
                end
            end
        end
    end
    -- AllocateFavoriteUnits: the air count a favourite air type (none: the count goes to land), the sea count the
    -- favourite sea type (none: to land), then the land count the favourite land type
    if favorites and numAir > 0 then
        local names = {}
        for _, ak in ipairs(ai.keys(airKind)) do
            for _, name in ipairs(airKind[ak]) do
                names[#names + 1] = name
            end
        end
        table.sort(names)
        if #names > 0 then
            local fav = names[ai.random(1, #names)]
            for _ = 1, numAir do
                slots[#slots + 1] = fav
            end
        else
            numLand = numLand + numAir
        end
        numAir = 0
    end
    if numAir > 0 then
        numLand = numLand + numAir
        numAir = 0
    end
    if favorites and numSea > 0 then
        local fav = favorite_of(view, memory.cp.favorite_sea, "sea", seaKind, favorite_sea_ok)
        if fav ~= nil then
            for _ = 1, numSea do
                slots[#slots + 1] = fav
            end
        else
            numLand = numLand + numSea
        end
        numSea = 0
    end
    -- Only the final land positions came from the favorite. The earlier
    -- counter picks can name exactly the same class.
    local line_start
    if favorites and numLand > 0 then
        local fav = favorite_of(view, memory.cp.favorite_land, "land", byKind, favorite_land_ok)
        if fav ~= nil then
            line_start = #slots + 1
            for _ = 1, numLand do
                slots[#slots + 1] = fav
            end
        end
    end
    return {count = count, held = held, slots = slots, strength = strength, sea_k = sea_k, air_k = air_k,
            counter_picks = counter_picks, line_start = line_start}
end

-- CheckNaval's selection: `count` units, all at sea (no sea class: they go to land, as AllocateFavoriteUnits moves
-- the count), the counter requirement first, then the favourites. CheckSpace's: the same in space (domain "space",
-- the favourite space type)
function M.select_naval(view, memory, kind, f, strength, list, count, domain)
    local b = memory.t.behavior
    domain = domain or "sea"
    local byKind = candidate_classes(view, kind, "land")
    local seaKind = candidate_classes(view, kind, domain)
    local numSea, numLand = count, 0
    if #ai.keys(seaKind) == 0 then
        numSea, numLand = 0, count
    end
    local slots = {}
    local all = {}
    for _, ak in ipairs(ai.keys(byKind)) do
        all[ak] = true
    end
    for _, ak in ipairs(ai.keys(seaKind)) do
        all[ak] = true
    end
    local weights = {}
    for _, t in ipairs(f.types or {}) do
        local k = cls(t)
        local ws = {3, 2, 1}
        for i, ck in ipairs(k.counters or {}) do
            if ck ~= 0 and all[ck] then
                weights[ck] = (weights[ck] or 0) + ws[i]
            end
        end
    end
    if #ai.keys(weights) > 0 then
        local stock = counter_stock(memory, list, {}, slots)
        local got
        if numSea > 0 then
            got, numSea = counter_slots(memory, seaKind, weights, stock, numSea, ai.random(3, 5), nil)
            for _, name in ipairs(got) do
                slots[#slots + 1] = name
            end
        end
        if numLand > 0 then
            got, numLand = counter_slots(memory, byKind, weights, stock, numLand, ai.random(2, 6),
                (b.siege_weapon_percentage_k * numLand + 999) // 1000)
            for _, name in ipairs(got) do
                slots[#slots + 1] = name
            end
        end
    end
    if numSea > 0 then
        local fav
        if domain == "space" then
            fav = favorite_of(view, memory.cp.favorite_space, "space", seaKind, M.favorite_space_ok)
        else
            fav = favorite_of(view, memory.cp.favorite_sea, "sea", seaKind, favorite_sea_ok)
        end
        if fav ~= nil then
            for _ = 1, numSea do
                slots[#slots + 1] = fav
            end
        else
            numLand = numLand + numSea
        end
    end
    if numLand > 0 then
        local fav = favorite_of(view, memory.cp.favorite_land, "land", byKind, favorite_land_ok)
        if fav ~= nil then
            for _ = 1, numLand do
                slots[#slots + 1] = fav
            end
        end
    end
    return {count = count, held = {}, slots = slots, strength = strength, sea_k = domain == "sea" and 1000 or 0}
end

-- ---------------------------------------------------------------------------------------------------------------
-- The sub-groups

local function set_place(g, task, x, y, radius, target)
    if g.landing and (task ~= "attack" or x ~= g.landing.x or y ~= g.landing.y) then g.landing = nil end
    g.patrol_left = nil
    g.approach = nil
    g.task = task
    g.x, g.y = x, y
    g.radius = radius or 0
    g.target = target or 0
    g.way_t = 0
    g.aims = {}
    if g.state ~= "forming" then
        g.state = "moving"
        g.state_t = ai.time()
    end
end

-- The town bounds enclose its buildings. Their corners can fall
-- outside the map. Keep both draws, including on a missing tile.
local function guard_town(g, tw)
    local x, y = ai.random(tw.l, tw.r), ai.random(tw.t, tw.b)
    if not ai.tile(x, y) then
        local tx, ty = tw.cx, tw.cy
        if not ai.tile(tx, ty) then
            -- The town id names one of its own or allied buildings.
            local anchor = ai.unit(tw.id)
            if anchor then tx, ty = anchor.x, anchor.y end
        end
        print(string.format("classic_lua army.station id=%d town=%d missing=%d,%d at=%d,%d",
            g.id, tw.id, x, y, tx, ty))
        x, y = tx, ty
    end
    set_place(g, "defend", x, y, GUARD_RADIUS, 0)
end

local function rally_point(view)
    return view.town_x, view.town_y
end

-- dbfamily human_spear, spear_thrower, human_sword and human_archer.
-- The spear AI kind alone also includes mounted troops.
local ESCORT_FAMILY = {[40] = 11, [10] = 10, [13] = 9, [29] = 8}
local function escort_class(view, preferred)
    local candidates, choice, best = candidate_classes(view, 0, "land")
    for _, kind in ipairs(ai.keys(candidates)) do
        for _, name in ipairs(candidates[kind]) do
            if favorite_land_ok(name) and U.class_tech(view, name).producible then
                if name == preferred then return name end
                local c = cls(name)
                local rank = ESCORT_FAMILY[c.family] or (kind == 6 and 5 or 0) + ((c.range or 0) <= 100 and 2 or 0)
                if not best or rank > best then choice, best = name, rank end
            end
        end
    end
    return choice
end

M.escort_class = escort_class

-- Specialists already chosen for this fight count towards the size
-- of the escort. Keep their slots even though they are not candidates
-- to replace with a gun or the default recruit.
local function specialist(c)
    return (c.ai_kind == KIND_SPECIAL or c.ai_kind == KIND_ANTI_TANK)
        and c.category == "soldier" and (c.attack or 0) > 0 and (c.speed or 0) > 0
end

-- Preserve the requested land strength in slots and keep every held
-- fighter. For a fortified target, give part of that order to ranged
-- siege. Too many requests for engines can leave them without an escort.
local function plan_battery(view, target, sel)
    local held, guns, bombards, dedicated = 0, 0, 0, 0
    local ranged, other, fighters = {}, {}, {}
    for _, u in ipairs(sel.held) do
        if TAC.SIEGE[u.type] then
            guns, held = guns + 1, held + 1
            if u.type == T.BOMBARD then bombards = bombards + 1 end
        elseif domain_of(cls(u.type)) == "land" and (favorite_land_ok(u.type) or specialist(cls(u.type))) then
            held = held + 1
        end
    end
    for i, name in ipairs(sel.slots) do
        local c = cls(name)
        if domain_of(c) == "land" then
            if TAC.SIEGE[name] then ranged[#ranged+1] = i
            elseif c.ai_kind == KIND_SIEGE then other[#other+1] = i
            elseif specialist(c) then dedicated = dedicated + 1
            elseif favorite_land_ok(name) then fighters[#fighters+1] = i end
        end
    end
    local strength = held + dedicated + #ranged + #other + #fighters
    if strength < 12 or (guns + #ranged + #other == 0 and not R.known_fortification(target)) then return end
    local weapon, epoch
    local partner, use_long = T.bombard_partner[view.era], false
    local use_quick = false
    for _, name in ipairs(ai.keys(TAC.SIEGE)) do
        local t = U.class_tech(view, name)
        if t and t.producible and not t.obsolete then
            if not epoch or t.epoch > epoch then weapon, epoch = name, t.epoch end
            if name == T.BOMBARD then use_long = true end
            if name == partner then use_quick = true end
        end
    end
    if not weapon then return end
    -- Roughly one in six. Use existing siege slots first, then
    -- replace fighters from the back of the request.
    local need = math.max(0, math.min(6, (strength+3)//6) - guns)
    local before, changes = #ranged, 0
    for _, i in ipairs(other) do ranged[#ranged+1] = i end
    local escort
    if #ranged > need then
        escort = escort_class(view)
        if not escort then return end
    end
    for i = #fighters, 1, -1 do
        if #ranged >= need then break end
        ranged[#ranged+1] = fighters[i]
    end
    -- Keep the guns already present. Top up whichever half is short.
    local mix, added = need > 0 and use_long and use_quick, 0
    for j, i in ipairs(ranged) do
        local name = j <= need and weapon or escort
        if mix and j <= need then
            if 2 * (bombards + added) < guns + j - 1 then
                name, added = T.BOMBARD, added + 1
            else
                name = partner
            end
        end
        if sel.slots[i] ~= name then
            sel.slots[i] = name
            changes = changes + 1
        end
    end
    if mix then
        print(string.format("classic_lua fort.pair long=%s quick=%s held=%d held_long=%d fast=%d far=%d",
            T.BOMBARD, partner, guns, bombards, need - added, added))
    end
    if changes > 0 then
        print(string.format("classic_lua fort.mix crew=%d had=%d held=%d rams=%d want=%d changes=%d gun=%s foot=%s",
            strength, before, guns, #other, need, changes, weapon, escort or "-"))
    end
end

local function part_of(c)
    local d = domain_of(c)
    if d == "space" then
        if c.is_transport then
            return "land"
        end
        return c.planet_spaceship and "space" or "spaceship"
    end
    if d == "sea" and (c.ai_kind or 0) == KIND_SUBMARINE then
        return "sub"
    end
    return d
end

-- A weakened opponent can warrant a single soldier according to the
-- strength estimate. Do not commission a force that would immediately
-- disband. Take an existing squad only if the guard can stay in town.
function M.spare_column(sel, reserve)
    if not sel or not reserve then return sel end
    local land = 0
    for _, u in ipairs(sel.held) do
        if part_of(cls(u.type)) == "land" then land = land + 1 end
    end
    for _, name in ipairs(sel.slots) do
        if part_of(cls(name)) == "land" then land = land + 1 end
    end
    if land == 0 or land >= reserve.minimum then return sel end

    -- A ship or plane has its own controller. Keep those orders even
    -- if the land contingent cannot go, and retain the counter flags.
    local held, slots, counters = {}, {}, {}
    for _, u in ipairs(sel.held) do
        if part_of(cls(u.type)) ~= "land" then held[#held+1] = u end
    end
    for i, name in ipairs(sel.slots) do
        if part_of(cls(name)) ~= "land" then
            slots[#slots+1] = name
            if sel.counter_picks then counters[#slots] = sel.counter_picks[i] end
        end
    end
    if reserve.available >= reserve.minimum then
        for i=1,reserve.minimum do held[#held+1] = reserve[i] end
    end
    if #slots + #held == 0 then return end
    return {count=#held+#slots, strength=sel.strength, held=held, slots=slots, counter_picks=counters,
            sea_k=sel.sea_k or 0, air_k=sel.air_k or 0}
end

local function create_group(view, memory, kind, mission, target, why, naval, domain, preset, reserve)
    local mem = army(memory)
    -- EECPACPrehistoricPeace (CreateGroup / CreateGroupFromStrategy): with the personality's Prehistoric or Stone
    -- Age peace no group against an enemy is made, a counter-attack's or a naval one's too; only CreateDefendGroup's
    -- (kAGModeDefense) is. The port had kept the rule to its attacks: its counters raised twice the C++'s land army
    -- in the first two epochs (AI_RESEARCH 8.82)
    local p = memory.t.personality
    if why ~= "defend" and target ~= nil and target ~= 0 and target ~= view.player
            and ((view.era <= ERA.prehistoric and not p.prehistoric_attacks) or (view.era == ERA.stone and not p.stone_attacks)) then
        return nil
    end
    local sel = preset or select_units(view, memory, kind, target, naval, domain)
    if reserve then sel = M.spare_column(sel, reserve) end
    if sel == nil or (#sel.held == 0 and #sel.slots == 0) then
        print(string.format("classic_lua army.%s kind=%d target=%d none", why, kind, target or 0))
        return nil
    end
    if view.era >= ERA.bronze and mission == 2 and target and target > 0 and not naval
        and not domain and not preset and (U.hire_for_jobs(memory) or U.island_opening(memory)) then
        plan_battery(view, target, sel)
    end
    if mission ~= 2 then sel.counter_picks = nil end
    local needs = M.dispatch.needs(view)
    needs.formations = needs.formations or {}
    needs.formations[#needs.formations+1] = sel
    local rx, ry = rally_point(view)
    if rx == nil or rx < 0 then
        return nil
    end
    -- MakeSubGroups: one sub-group per kind (GetSubGroupKind): land (with the helicopters, which fly over: a kind
    -- of land sub-group), sea (the warships), sub (the submarines: EECPASGSubmarine, a sea sub-group whose units
    -- only take targets their weapons hurt), air (the planes: EECPASGAir, a manual group run by air_update), space
    -- (the planet spaceships: EECPASGSpaceFighter, the air sub-group's life, every unit flying to its target as a
    -- fighter does) and spaceship (the other space units: EECPASGSpaceship, a sea sub-group of the space region)
    local parts = {land = {slots = {}, ids = {}}, sea = {slots = {}, ids = {}}, air = {slots = {}, ids = {}},
                   space = {slots = {}, ids = {}}, sub = {slots = {}, ids = {}}, spaceship = {slots = {}, ids = {}}}
    for i, name in ipairs(sel.slots) do
        local part = parts[part_of(cls(name))]
        local counter = sel.counter_picks and sel.counter_picks[i] == name or nil
        -- The battery mix can replace a line position with a weapon.
        local line = mission == 2 and sel.line_start and i >= sel.line_start
            and name == memory.cp.favorite_land and not TAC.SIEGE[name] or nil
        part.slots[#part.slots + 1] = {c = name, asked = false, counter = counter, line = line}
    end
    for _, c in ipairs(sel.held) do
        local part = parts[part_of(cls(c.type))]
        part.ids[#part.ids + 1] = c.id
    end
    local first = nil
    for _, d in ipairs({"land", "sea", "sub", "spaceship", "air", "space"}) do
        local part = parts[d]
        if #part.slots > 0 or #part.ids > 0 then
            local g = G.create(mem, {task = "defend", role = "army", x = rx, y = ry, radius = GUARD_RADIUS, target = 0,
                                     manual = d == "air" or d == "space"})
            g.kind, g.mission, g.enemy = kind, mission, target or 0
            g.sea = d == "sea" or d == "sub" or d == "spaceship"
            if d == "sub" then
                g.sub, g.can_hurt = true, true
            elseif d == "spaceship" then
                g.spaceship = true
            end
            if d == "air" or d == "space" then
                g.air = true
                g.space = d == "space"
                g.state = "air"     -- (no forming walk: the planes take off from their bases)
            end
            g.phase, g.phase_t = "wait", view.time
            g.deadline = view.time + REQUEST_MS
            g.slots = part.slots
            -- Report only unfilled fleet slots. Reused ships and a
            -- fallback land group need no new berths.
            if #g.slots > 0 and ((why == "naval" and (d == "sea" or d == "sub"))
                    or (why == "space" and (d == "spaceship" or d == "space"))) then
                needs.fleet_slots = needs.fleet_slots or {}
                for _, slot in ipairs(g.slots) do
                    needs.fleet_slots[slot.c] = (needs.fleet_slots[slot.c] or 0) + 1
                end
            end
            if #part.ids > 0 then
                G.add(mem, g, part.ids)
            end
            local nair, ncarrier = 0, 0
            for _, sl in ipairs(g.slots) do
                local k = cls(sl.c or sl)
                if domain_of(k) == "air" then
                    nair = nair + 1
                end
                if (k.ai_kind or 0) == KIND_CARRIER then
                    ncarrier = ncarrier + 1
                end
            end
            -- 'size' belongs to this subgroup. The original goal may span several groups or go unfilled.
            print(string.format("classic_lua army.%s id=%d kind=%d mission=%d target=%d size=%d held=%d slots=%d str=%d sea=%d air=%d airslots=%d goal=%d carriers=%d%s",
                why, g.id, kind, mission, target or 0, #g.units + #g.slots, #g.units, #g.slots, sel.strength, sel.sea_k,
                sel.air_k or 0, nair, sel.count, ncarrier, g.sub and " sub" or (g.spaceship and " spaceship" or (g.sea and " navy"
                or (g.space and " space" or (g.air and " air" or ""))))))
            first = first or g
        end
    end
    return first
end

-- Group updates run after recruitment and can skip a busy step. Read
-- current owners before counting a release or issuing a march. An
-- upgrade forwards the old ID, and a conversion can still be visible.
local function muster(g, available)
    if #g.units == 0 then return 0 end
    local cols = ai.get(g.units, {"id", "player", "inside"})
    local me, keep, seen, ready = ai.me(), {}, {}, 0
    for k, old in ipairs(g.units) do
        local id = cols.id[k]
        if not id or cols.player[k] ~= me then
            g.lost = (g.lost or 0) + 1
        elseif not seen[id] then
            seen[id] = true
            keep[#keep + 1] = id
            if cols.inside[k] == nil then
                ready = ready + 1
                if available then available[ready] = id end
            end
        end
        if id ~= old or cols.player[k] ~= me then g.aims[old] = nil end
    end
    g.units = keep
    return ready
end

-- A paid engine can finish just after the three-minute muster.
-- Allow one more minute, or finish a late payment for a second
-- army within a minute of the order. An unpaid request
-- in the town's wish list is no reason to delay a formed army.
function M.finish_battery(view, memory, g, list, used)
    if view.era < ERA.bronze or view.era > ERA.industrial then return end
    local missing = {}
    for _, sl in ipairs(g.slots) do
        -- A home alarm pauses payment. The formation still needs the
        -- pair it asked for before responding to the alarm.
        if (sl.asked or g.breach and sl.asked_t) and TAC.SIEGE[sl.c] then
            missing[#missing+1] = sl.c
        end
    end
    if #missing == 0 or not U.hire_for_jobs(memory) then return end
    local team = ai.get(g.units, {"type", "inside"})
    local guns, ready, held = 0, 0, {}
    for i, id in ipairs(g.units) do
        held[id] = true
        if not team.inside[i] then
            ready = ready + 1
            if TAC.SIEGE[team.type[i]] then guns = guns + 1 end
        end
    end
    -- Keep the full request. Only the first pair can delay departure.
    -- The unit tree can change before purchasing renews the slots
    -- later in this turn. Check the same trainable replacement here
    -- without changing the order book or spending anything.
    if g.breach and guns < 2 then
        for i, name in ipairs(missing) do
            local current = U.successor(name)
            if current and TAC.SIEGE[current] then missing[i] = current end
        end
    end
    if guns < 2 and (g.march_size or view.time - g.phase_t < 240000 or view.time < (g.gun_collect_until or 0)) then
        local function wait(name, reason)
            if not g.waited_for_gun then
                print(string.format("classic_lua army.wait_gun id=%d ready=%d guns=%d need=%s reason=%s",
                    g.id, ready, guns, name, reason))
                g.waited_for_gun = true
            end
            return true
        end
        local checked = {}
        for _, name in ipairs(missing) do
            if not checked[name] then
                -- Let the usual slot filler claim the matching class.
                if U.in_production(view, name) then return wait(name, "paid") end
                for _, u in ipairs(list) do
                    if not used[u.id] and not held[u.id] and u.type == name then
                        return wait(name, "free")
                    end
                end
                checked[name] = true
            end
        end
    end
    -- Upgrades can leave a free gun with no exact match in the
    -- older slots. Give it to one group before cancelling those slots.
    local take = {}
    for _, name in ipairs(missing) do
        local need = cls(name).epoch
        for _, u in ipairs(list) do
            if not used[u.id] and not held[u.id] and TAC.SIEGE[u.type] then
                local era = cls(u.type).epoch
                if u.type == name or (need and era and era >= need) then
                    used[u.id] = true
                    take[#take+1] = u.id
                    print(string.format("classic_lua battery.join id=%d need=%s use=%s unit=%d",
                        g.id, name, u.type, u.id))
                    break
                end
            end
        end
    end
    if #take > 0 then G.add(army(memory), g, take) end
    -- A fortified town warrants a pair even if the queued engines are
    -- still unpaid. Only hold for a gun that can actually be built.
    -- The formation's progress check abandons a stalled request.
    if g.breach and guns < 2 and #take == 0 then
        local checked = {}
        for _, name in ipairs(missing) do
            if not checked[name] then
                local tech = U.class_tech(view, name)
                if tech and tech.producible and not tech.obsolete
                        and #U.producers(view, name, true) > 0 then
                    if not g.waited_for_pair then
                        print(string.format("classic_lua army.pair id=%d n=%d need=%s guns=%d",
                            g.id, ready, name, guns + #take))
                        g.waited_for_pair = true
                    end
                    return true
                end
                checked[name] = true
            end
        end
    end
end

-- Refresh the abandonment deadline only for a larger deployable
-- formation. A timer can cancel a failed request, never start a march.
function M.assembling(view, g)
    local n = muster(g)
    if n > (g.peak_ready or 0) then
        g.peak_ready, g.deadline = n, view.time + REQUEST_MS
    end
    if view.time >= g.deadline then
        g.stalled = true
        return true, false
    end
    return false, n >= g.march_size
end

-- Personnel's FillRequest: each open slot takes a free unit of its class, else one is ordered (once); the
-- deadline drops the open slots (Cancel)
local function fill_requests(view, memory)
    local mem = army(memory)
    local pool, list = free_pool(memory)
    local used = {}
    for _, g in ipairs(G.all(mem)) do
        if g.slots ~= nil and #g.slots > 0 then
            -- A formed land attack need not wait ten minutes for every requested class.
            local expired, release
            if g.march_size and g.mission == 2 then
                expired, release = M.assembling(view, g)
                release = release and g.state ~= "fighting" and view.town_x >= 0
                    and #ai.seen{enemy = true, armed = true, near = {view.town_x, view.town_y, GUARD_RADIUS}} == 0
            else
                expired = view.time >= (g.deadline or 0)
                release = not expired and view.era >= ERA.copper and g.role == "army" and g.mission == 2
                    and not g.air and not g.sea and g.phase == "wait" and #g.units >= 12
                    and view.time - g.phase_t >= 180000 and g.state ~= "fighting" and view.town_x >= 0
                    and #ai.seen{enemy = true, armed = true, near = {view.town_x, view.town_y, GUARD_RADIUS}} == 0
                    and muster(g) >= 12
            end
            if release and M.finish_battery(view, memory, g, list, used) then release = false end
            if release then
                print(string.format("classic_lua army.release id=%d filled=%d cancelled=%d", g.id, #g.units, #g.slots))
            end
            if expired or release then
                g.slots = {}
            else
                local ids, keep = {}, {}
                for _, s in ipairs(g.slots) do
                    local got = nil
                    local converter = s.c == "priest" or s.c == "emissary"
                    if converter then
                        -- Priests have their own category. Keep them out
                        -- of the normal pool used to recruit attack groups.
                        local id = ai.units{type = s.c, held = "engine", idle = true, limit = 1}[1]
                        if id and not used[id] then got = id end
                    else
                        for _, u in ipairs(list) do
                            if not used[u.id] and u.type == s.c then
                                got = u.id
                                break
                            end
                        end
                    end
                    if got ~= nil then
                        used[got] = true
                        ids[#ids + 1] = got
                    elseif s.c == "prophet" or converter and (U.count("priest") + U.count("emissary") > 0
                            or s.asked and not U.in_production(view, s.c)) then
                        -- Leave a busy converter alone. A refused order can
                        -- release the soldiers without a ten-minute wait.
                    else
                        keep[#keep + 1] = s
                    end
                end
                g.slots = keep
                if #ids > 0 then
                    G.add(mem, g, ids)
                end
            end
        end
    end
end

-- Count live owners once, even when an upgrade forwards two IDs to
-- one unit. A single batch read keeps large armies within the budget.
-- The minute report also covers raids and other groups, which do not
-- spend the army commander's defensive allowance.
local function groups_pop(memory, report)
    local ids, pop, slots = {}, 0, 0
    local groups = G.all(army(memory))
    for _, g in ipairs(groups) do
        if g.role == "army" then
            for _, id in ipairs(g.units) do ids[#ids + 1] = id end
            for _, sl in ipairs(g.slots or {}) do pop = pop + (cls(sl.c).pop or 1) end
        end
    end
    local soldiers, count = #ids, 0
    if report then
        for _, g in ipairs(groups) do
            slots = slots + #(g.slots or {})
            if g.role ~= "army" then
                for _, id in ipairs(g.units) do ids[#ids + 1] = id end
            end
        end
    end
    if #ids > 0 then
        local cols = ai.get(ids, {"id", "player", "type"})
        local seen = {}
        for k = 1, #ids do
            local id = cols.id[k]
            if id and cols.player[k] == memory.me and not seen[id] then
                seen[id] = true
                count = count + 1
                if k <= soldiers then pop = pop + (cls(cols.type[k]).pop or 1) end
            end
        end
    end
    return pop, #groups, count, slots
end

-- GetUnitAllowance: (defensive_unit_cap - the groups' population / the unit limit) x the limit
local function unit_allowance(view, memory, used)
    local total = unit_limit(view, memory)
    if total <= 0 then
        return 0
    end
    used = used or groups_pop(memory)
    local cap = memory.t.behavior.defensive_unit_cap_k
    local frac = used * 1000 // total
    if frac >= cap then
        return 0
    end
    return (cap - frac) * total // 1000
end

-- the town nearest a tile (FindThreatenedTown's fall-back, GetNearestTown)
local function nearest_town(x, y)
    local best, bd = nil, nil
    for _, tw in ipairs(towns()) do
        local d = d2(tw.cx, tw.cy, x, y)
        if bd == nil or d < bd then
            best, bd = tw, d
        end
    end
    return best
end

-- Losing the last finished building can leave an outpost with just
-- a foundation. Keep an active builder covered, but do not draw the
-- home guard away once the crew is gone or withdrawing.
local function defense_site(view, memory, tw)
    if not tw or tw.ally or tw.value ~= 1 or view.era < ERA.copper or memory.t.deathmatch
        or view.town_x < 0 or d2(tw.cx, tw.cy, view.town_x, view.town_y) <= (2 * GUARD_RADIUS)^2 then
        return tw
    end
    local u = R.unit(tw.id)
    if not u or u.built then return tw end
    for _, id in ipairs(ai.units{category = "citizen", near = {tw.cx, tw.cy, GUARD_RADIUS}}) do
        local worker = ai.unit(id)
        if not worker or worker.action ~= "move" or not worker.tx or not worker.ty
            or worker.tx < 0 or worker.ty < 0 or d2(worker.tx, worker.ty, tw.cx, tw.cy) <= GUARD_RADIUS^2 then
            return tw
        end
    end
    print(string.format("classic_lua aid.empty town=%d x=%d y=%d", tw.id, tw.cx, tw.cy))
    return nil
end

-- FindThreatenedTown: the most threatened own town (a package's threat for a town that has one)
local function threatened_town(memory)
    local a = army(memory)
    local best, best_t = nil, 0
    local list = towns()
    for k = #list, 1, -1 do
        local tw = list[k]
        local pk = a.packages[tw.id]
        local t
        if pk ~= nil then
            t = pk.threat
        else
            t = town_threat(memory, tw, false)
        end
        if best == nil or best_t < t then
            best, best_t = tw, t
        end
    end
    return best, best_t
end

-- the target regions of a player (EECPIntelligencePlayerFile::GetTargets): one remembered land building per
-- 9-tile region, by the player's influence within 2 regions around, the strongest first
local function target_regions(memory, player, on_foot)
    local f = file_of(memory, player)
    local regions, infl = {}, {}
    for _, bld in ipairs(f.buildings or {}) do
        local key = (bld.x // REGION) * 1000 + bld.y // REGION
        if regions[key] == nil or bld.id < regions[key].id then
            -- A navy yard has a land class but sits in open water.
            -- Aircraft can still target it and it still contributes
            -- to local influence around a real land objective.
            local t = on_foot and ai.tile(bld.x, bld.y)
            if not t or (t.terrain ~= 1 and t.terrain ~= 10) then regions[key] = bld end
        end
        infl[key] = (infl[key] or 0) + bld.influence
    end
    local out = {}
    for _, key in ipairs(ai.keys(regions)) do
        local bld = regions[key]
        local rx, ry = bld.x // REGION, bld.y // REGION
        local s = 0
        for dx = -2, 2 do
            for dy = -2, 2 do
                s = s + (infl[(rx + dx) * 1000 + ry + dy] or 0)
            end
        end
        out[#out + 1] = {x = bld.x, y = bld.y, score = s, id = bld.id}
    end
    table.sort(out, function(p, q)
        if p.score ~= q.score then
            return p.score > q.score
        end
        return p.id < q.id
    end)
    return out
end

-- a random point on the group's land (EEAIContinent::GetRandomPoint): eight tries
local function continent_point(view, x, y)
    local here = ai.tile(x, y)
    local cont = here ~= nil and here.continent or nil
    if not cont or cont == 0 then return end
    local m = ai.map()
    for _ = 1, 8 do
        local px, py = ai.random(0, m.width - 1), ai.random(0, m.height - 1)
        local t = ai.tile(px, py)
        if t and t.continent == cont then
            return px, py
        end
    end
    return nil
end

local function add_to_package(memory, town_id, g)
    local pk = army(memory).packages[town_id]
    if pk ~= nil then
        for _, id in ipairs(pk.groups) do
            if id == g.id then
                return
            end
        end
        pk.groups[#pk.groups + 1] = g.id
    end
end

-- Redirect only ordinary patrols headed far from home. Give priority to
-- an exposed work site, then to the largest local cluster of citizens.
local function worker_post(view, memory, g)
    if g.mission ~= 1 or view.era < ERA.copper or memory.t.deathmatch then return end
    local x, y = R.town(view)
    local radius = 2 * GUARD_RADIUS
    if not x or R.d2(x, y, g.x, g.y) <= radius * radius then return end
    local best, score
    for _, d in ipairs(R.drops(true)) do
        if d.built and R.d2(x, y, d.x, d.y) <= radius * radius and ai.reach(x, y, d.x, d.y) then
            local n = #ai.units{category = "citizen", near = {d.x, d.y, 8}, limit = 24}
            if n >= 3 then
                local enemies = ai.seen{enemy = true, armed = true, near = {d.x, d.y, GUARD_RADIUS}, limit = 1}
                local weight = n + (#enemies > 0 and 24 or 0)
                if not score or weight > score then
                    best, score = d, weight
                end
            end
        end
    end
    if best then
        set_place(g, "defend", best.x, best.y, GUARD_RADIUS, 0)
        return "workers"
    end
end

-- AssignSubGroupTask (the defence ladder): the chosen defend tasks (scenario only: none); a forest within 35 tiles
-- (80%, infantry); a hill within 35 tiles (35%: ai.hill_point), a choke point of the land (guard_chokepoint_percentage:
-- ai.choke_point; the group has no continent of its own, so any of them); a threatened town (guard_town_percentage:
-- mission 3, into its package); a random point on the group's land. NOT STARTED: the adjacent continents' step
local function defence_task(view, memory, g)
    local b = memory.t.behavior
    local x, y = g.cx or g.x, g.cy or g.y
    if x == nil or x < 0 then
        x, y = rally_point(view)
    end
    -- the forest (UpdateCommonMoveFlags: every unit of the group crosses forest, the records' crosses_forest)
    local infantry = true
    if #g.units > 0 then
        local cols = ai.get(g.units, {"crosses_forest"})
        for k = 1, #g.units do
            if not cols.crosses_forest[k] then
                infantry = false
            end
        end
    end
    if infantry and T.random_k() < 800 then
        -- the forests (the continent manager's) whose hull comes within 35 tiles, one at random, a random point of it
        -- (ai.forest_point); without the query a tree within 35 tiles
        if ai.forest_point ~= nil then
            local fx, fy = ai.forest_point(x, y, FOREST_RANGE, ai.random(0, 1 << 30), ai.random(1, 0x7fffffff))
            if fx ~= nil then
                g.mission = 1
                set_place(g, "defend", fx, fy, GUARD_RADIUS, 0)
                return "forest"
            end
        else
            local trees = ai.resources{kind = "wood", near = {x, y, FOREST_RANGE}, limit = 40}
            if #trees > 0 then
                local r = R.unit(trees[ai.random(1, #trees)])
                if r ~= nil then
                    g.mission = 1
                    set_place(g, "defend", r.x, r.y, GUARD_RADIUS, 0)
                    return "forest"
                end
            end
        end
    end
    -- a hill whose hull comes within 35 tiles (35%), else a choke point of the land (guard_chokepoint_percentage)
    if ai.hill_point ~= nil and T.random_k() < 350 then
        local hx, hy = ai.hill_point(x, y, FOREST_RANGE, ai.random(0, 1 << 30), ai.random(1, 0x7fffffff))
        if hx ~= nil then
            g.mission = 1
            set_place(g, "defend", hx, hy, GUARD_RADIUS, 0)
            return "hill"
        end
    end
    if ai.choke_point ~= nil and T.random_k() < (b.guard_chokepoint_percentage_k or 0) then
        local cx, cy = ai.choke_point(x, y, 0, ai.random(0, 1 << 30), ai.random(1, 0x7fffffff))
        if cx ~= nil then
            g.mission = 1
            set_place(g, "defend", cx, cy, GUARD_RADIUS, 0)
            return "choke"
        end
    end
    if T.random_k() < b.guard_town_percentage_k then
        local tw = defense_site(view, memory, threatened_town(memory))
        if tw ~= nil then
            add_to_package(memory, tw.id, g)
            g.mission = 3
            guard_town(g, tw)
            return "town"
        end
    end
    local px, py = continent_point(view, x, y)
    if px ~= nil then
        g.mission = 1
        set_place(g, "defend", px, py, GUARD_RADIUS, 0)
        return "land"
    end
    return nil
end

-- a random point of a water body (EEAIContinent::GetRandomPoint, ai.area_point with the script's draw)
local function sea_point(body)
    return ai.area_point(body, ai.random(1, 0x7fffffff))
end

local function patrol_distance(g, x, y)
    return math.max(math.abs(x - g.x), math.abs(y - g.y))
end

-- When there is no attack to make, guard a cluster of fishing boats
-- on this water. Limit the search and leave large groups on patrol.
local function fishery_watch(view, memory, g, body, x, y)
    if (view.boats or 0) < 8 or view.era < ERA.bronze or view.era > ERA.industrial
            or #g.units > 3 or g.spaceship or g.sub or not x or not y
            or not U.hire_for_jobs(memory) or G.over_share(850) then return end
    local boats = ai.units{category="boat", limit=24}
    local dots, candidates = ai.get(boats, {"x","y"}), {}
    for i = 1, #boats do
        local bx, by = dots.x[i], dots.y[i]
        local sea = bx and by and ai.area(bx, by)
        if sea and sea.category == 2 and sea.id == body then
            candidates[#candidates+1] = {x=bx, y=by}
        end
    end
    local best, count, distance
    for _, boat in ipairs(candidates) do
        local near = 0
        for _, other in ipairs(candidates) do
            if d2(boat.x, boat.y, other.x, other.y) <= 10^2 then near = near + 1 end
        end
        if near >= 4 then
            local travel = d2(x, y, boat.x, boat.y)
            if not best or near > count or near == count and travel < distance then
                best, count, distance = boat, near, travel
            end
        end
    end
    return best
end

-- AssignSeaTask: FindSeaTarget finds nothing (the original's); a quarter of the time a known unit of the target
-- player on the sub-group's water (its main continent); else a random point of that water (the defend tasks of
-- ChooseTask: scenario only, none); else the water by the town. DEVIATION (fog): the known units are those
-- remembered (ai.memory)
local function assign_sea_task(view, memory, g)
    local x, y = g.cx or g.x, g.cy or g.y
    -- A fleet straddling a headland or a planet can have its centre on
    -- land. Use a member's region before falling back to the largest sea.
    local here = (x ~= nil and x >= 0) and ai.area(x, y) or nil
    local want = g.spaceship and 4 or 2
    local body = (here ~= nil and here.category == want) and here.id or 0
    if body == 0 then
        for _, id in ipairs(g.units) do
            local u = R.unit(id)
            local area = u and not u.inside and ai.area(u.x, u.y)
            if area and area.category == want then
                x, y, body = u.x, u.y, area.id
                break
            end
        end
    end
    if body == 0 and not g.spaceship then
        body = memory.t.largest_sea or 0
    end
    local why = nil
    -- New (AI_RESEARCH 8.96): the enemy's fishing grounds on this water first (sea.lua fishing_place)
    if body ~= 0 and not g.spaceship then
        local fx, fy = require("classic_lua.sea").fishing_place(memory, g.enemy, body)
        if fx ~= nil then
            set_place(g, "attack", fx, fy, 0, g.enemy)
            why = "fishing"
        end
    end
    if why == nil and body ~= 0 and T.random_k() < 250 then
        local list = {}
        for _, m in ipairs(ai.memory{player = g.enemy}) do
            if not m.building then
                local t = ai.area(m.x, m.y)
                if t ~= nil and t.id == body then
                    list[#list + 1] = m
                end
            end
        end
        if #list > 0 then
            local m = list[ai.random(1, #list)]
            set_place(g, "attack", m.x, m.y, 0, g.enemy)
            why = "unit"
        end
    end
    if why == nil and body ~= 0 then
        local px, py = sea_point(body)
        if px ~= nil then
            local boat = fishery_watch(view, memory, g, body, x, y)
            if boat and d2(px, py, boat.x, boat.y) > GUARD_RADIUS^2 then
                print(string.format("classic_lua navy.watch group=%d ships=%d from=%d,%d plan=%d,%d fish=%d,%d",
                    g.id, #g.units, x, y, px, py, boat.x, boat.y))
                px, py = boat.x, boat.y
            end
            set_place(g, "defend", px, py, GUARD_RADIUS, 0)
            g.patrol_left = patrol_distance(g, x, y)
            why = "sea"
        end
    end
    if why == nil and g.spaceship then
        -- A water site near the town cannot be a space rally point.
        set_place(g, "defend", x, y, GUARD_RADIUS, 0)
        why = "return"
    elseif why == nil then
        local rx, ry = rally_point(view)
        local sites = rx ~= nil and ai.water_sites(rx, ry, {max = 1}) or {}
        if #sites > 0 then
            rx, ry = sites[1][1], sites[1][2]
        end
        set_place(g, "defend", rx, ry, GUARD_RADIUS, 0)
        why = "return"
    end
    -- A safe destination can still take a submarine past a hostile
    -- tower. Route its movement legs while a known battery can hit it.
    if g.sub then
        local u = g.units[1] and R.unit(g.units[1])
        g.route = u and #require("classic_lua.coast").batteries(u.type) > 0
        g.route_avoid = 12
    end
    g.task_t = view.time
    g.task_check = view.time + ai.random(10, 120) * 1000
    print(string.format("classic_lua army.task id=%d mission=%d %s at=%d,%d units=%d navy", g.id, g.mission, why, g.x,
        g.y, #g.units))
end

-- A landing's beach and a flare may be inland. Only commit a fleet to
-- a point in the same water or space region as its lead ship.
local function fleet_can_reach(g, x, y)
    local target = ai.area(x, y)
    if not target or target.category ~= (g.spaceship and 4 or 2) then return false end
    local ship = R.unit(g.units[1])
    local here = ship and ai.area(ship.x, ship.y)
    return here and here.id == target.id
end

-- Peace with a player: its place in ai.players is no longer an enemy's (a dead enemy still is one)
function M.made_peace(view, player)
    for _, e in ipairs(view.enemies or {}) do
        if e.player == player then return false end
    end
    for _, p in ipairs(ai.players()) do
        if p.id == player then return not p.enemy and not p.me end
    end
    return false
end

-- A group whose enemy has made peace takes another living enemy it knows a place of. With none it waits at the
-- rally point (true), still an attack group with its old enemy: it goes again when the truce ends
function M.peace_task(view, memory, g)
    if not M.made_peace(view, g.enemy) then return false end
    g.goto_x, g.goto_y = nil, nil
    if not g.wonder_defend then g.wonder_id = nil end
    local others = {}
    for _, p in ipairs(ai.players()) do
        if p.enemy and p.alive and not p.me and (g.sea or #target_regions(memory, p.id) > 0) then
            others[#others + 1] = p.id
        end
    end
    if #others > 0 then
        g.enemy = others[ai.random(1, #others)]
        return false
    end
    -- Defenders keep their task. A fleet looks for its enemy on every mission.
    if (g.wonder_id and g.wonder_defend) or (not g.sea and (g.mission == 1 or g.mission == 3)) then return false end
    local x, y = rally_point(view)
    if g.spaceship then
        x, y = g.cx or g.x, g.cy or g.y
    elseif g.sea then
        local sites = ai.water_sites(x, y, {max = 1})
        if #sites > 0 then x, y = sites[1][1], sites[1][2] end
    end
    g.mission = 0
    set_place(g, "defend", x, y, GUARD_RADIUS, 0)
    g.task_t = view.time
    g.task_check = view.time + ai.random(10, 120) * 1000
    print(string.format("classic_lua army.task id=%d mission=0 peace at=%d,%d units=%d", g.id, x, y, #g.units))
    return true
end

-- A new mission during a home alarm starts in defence. Existing aid
-- missions and troops covering a landing retain their own assignments.
function M.home_task(view, memory, g)
    if not M.dispatch.home_under_attack(memory) or g.mission == 3 or g.wonder_defend or g.crossing
            or g.cover_landing or view.town_x < 0 then return false end
    local x, y = rally_point(view)
    if M.dispatch.covering(memory, g, GUARD_RADIUS) then x, y = g.x, g.y end
    if g.sea then
        local sites = not g.spaceship and ai.water_sites(x, y, {max=1}) or {}
        if #sites > 0 and fleet_can_reach(g, sites[1][1], sites[1][2]) then
            x, y = sites[1][1], sites[1][2]
        else
            x, y = g.cx or g.x, g.cy or g.y
        end
    end
    if g.mission == 2 then g.mission = 0 end
    g.goto_x, g.goto_y, g.wonder_id = nil, nil, nil
    -- A fresh review can confirm a post without restarting the march.
    if not g.air and g.task == "defend" and g.state == "arrived" and g.x == x and g.y == y
            and g.radius == GUARD_RADIUS and g.target == 0 then
        g.task_check = view.time + 15000
        return true
    end
    set_place(g, "defend", x, y, GUARD_RADIUS, 0)
    g.task_t, g.task_check = view.time, view.time + 15000
    if g.air then g.sent = {} end
    print(string.format("classic_lua dispatch.guard id=%d n=%d at=%d,%d", g.id, #g.units, x, y))
    return true
end

-- AssignLandTask: an attack (mission 0 or 2) goes for the target's territory (the weakest region first); else the
-- defence ladder; else back to the rally point. A sea sub-group: AssignSeaTask
local function assign_task(view, memory, g, fought)
    if M.home_task(view, memory, g) then return end
    if M.peace_task(view, memory, g) then return end
    if g.sea and g.goto_x ~= nil and not fleet_can_reach(g, g.goto_x, g.goto_y) then
        g.goto_x, g.goto_y = nil, nil
    end
    if g.goto_x ~= nil then
        -- (an attack-location task: CombatManager::Attack's, the flare's or the landing's cover)
        g.mission = 2
        set_place(g, "attack", g.goto_x, g.goto_y, 0, g.enemy)
        g.goto_x, g.goto_y = nil, nil
        g.task_t = view.time
        print(string.format("classic_lua army.task id=%d mission=2 location at=%d,%d units=%d", g.id, g.x, g.y,
            #g.units))
        return
    end
    if g.wonder_id ~= nil and M.wonder_task(view, g) then
        g.task_t = view.time
        print(string.format("classic_lua army.task id=%d mission=%d wonder at=%d,%d units=%d", g.id, g.mission, g.x,
            g.y, #g.units))
        return
    end
    if g.sea then
        return assign_sea_task(view, memory, g)
    end
    local why = nil
    local home = g.mission == 3 and g.task_town ~= nil and defense_site(view, memory, town_by_id(g.task_town)) or nil
    if home ~= nil then
        -- (CounterAttack's task: the town, in combat mode)
        guard_town(g, home)
        why = "aid"
    elseif g.mission == 2 or g.mission == 0 then
        local ground_landing = FERRY.water_map(memory) and not g.air and not g.space
        local regions = target_regions(memory, g.enemy, ground_landing)
        local pick
        for i = #regions, 1, -1 do
            local p = regions[i]
            if not (p.x == g.last_x and p.y == g.last_y) and M.dispatch.objective_ready(memory, p.x, p.y) then
                pick = p
                break
            end
        end
        if pick ~= nil then
            if fought and M.reversal(g, pick) and M.on_course(memory, g) then return end
            g.mission = 2
            g.previous_x, g.previous_y = g.last_x, g.last_y
            g.last_x, g.last_y = pick.x, pick.y
            set_place(g, "attack", pick.x, pick.y, 0, g.enemy)
            why = "territory"
        else
            g.mission = 0
        end
    end
    if why == nil then
        why = defence_task(view, memory, g)
        if why then why = worker_post(view, memory, g) or why end
    end
    if why == nil then
        local rx, ry = rally_point(view)
        set_place(g, "defend", rx, ry, GUARD_RADIUS, 0)
        why = "return"
    end
    g.task_t = view.time
    -- (IsLocationTaskValid: the check time stays as it was - mNextTaskCheckTime - so a new place is looked at on
    -- arrival, then again 10..120 s later, kept half the time)
    print(string.format("classic_lua army.task id=%d mission=%d %s at=%d,%d units=%d", g.id, g.mission, why, g.x, g.y,
        #g.units))
end

-- The crossings (EECPASGSeaTransport: an attack sub-group whose target lies across water is carried there). DEVIATION:
-- the crossing is lib.navy's landing (board, sail, unload at the weakest beach of the target's land) with the free
-- transports; while too few hold the group, one more transport is ordered at a time (the epoch's sea transport,
-- ferry.lua's class), and a crossing not under way in 5 minutes, or aborted, gives the group a defence task, with no
-- crossing tried again for 10 minutes. The group's own orders wait while it crosses (lib.groups `manual`)
local CROSS_WAIT_MS, CROSS_AGAIN_MS = 300000, 600000

local function ships_in_use(memory)
    local used = {}
    local raid = memory.sea and memory.sea.raid
    if raid and raid.L and raid.phase ~= "raid" then
        for _, id in ipairs(raid.L.ships) do used[id] = true end
    end
    for _, g in ipairs(G.all(army(memory))) do
        if g.crossing ~= nil and g.crossing.L ~= nil then
            for _, id in ipairs(g.crossing.L.ships) do
                used[id] = true
            end
        end
    end
    local f = memory.ferry
    if f ~= nil and f.trip ~= nil then
        for _, id in ipairs(f.trip.L.ships) do
            used[id] = true
        end
    end
    return used
end

local function group_centre(g)
    local sx, sy, n = 0, 0, 0
    for _, id in ipairs(g.units) do
        local u = R.unit(id)
        if u ~= nil and u.inside == nil then
            sx, sy, n = sx + u.x, sy + u.y, n + 1
        end
    end
    if n == 0 then
        return nil
    end
    return sx // n, sy // n
end

local function needs_crossing(view, memory, g)
    if g.sea or g.task ~= "attack" or not FERRY.water_map(memory) or view.time < (g.no_cross or 0) then
        return false
    end
    local cx, cy = group_centre(g)
    if not cx or NAVY.same_island(cx, cy, g.x, g.y) then return false end
    -- The target building's path region may change during combat.
    -- If this force has already landed for that attack and can still
    -- walk back to its beach, let it fight rather than board again.
    local beach = g.landing
    if beach and beach.x == g.x and beach.y == g.y then
        if NAVY.same_island(cx, cy, beach.sx, beach.sy) then return false end
        -- A line along a bay can have its centre in the water.
        -- Check where the actual members disembarked.
        for _, id in ipairs(g.units) do
            local u = R.unit(id)
            if u and not u.inside and (NAVY.same_island(u.x, u.y, beach.sx, beach.sy)
                    or NAVY.same_island(u.x, u.y, g.x, g.y)) then
                if not beach.checked then
                    print(string.format("classic_lua embark.ashore id=%d centre=%d,%d member=%d at=%d,%d beach=%d,%d",
                        g.id,cx,cy,id,u.x,u.y,beach.sx,beach.sy))
                    beach.checked = true
                end
                return false
            end
        end
    end
    return #FERRY.passengers(g.units) > 0
end

local function end_crossing(view, memory, g, why)
    g.crossing = nil
    g.manual = false
    if why ~= nil then
        g.no_cross = view.time + CROSS_AGAIN_MS
        print(string.format("classic_lua army.cross id=%d end=%s", g.id, why))
        g.mission = 0
        assign_task(view, memory, g)
    end
end

M.coast = require("classic_lua.coast")
M.shore_guns = require("classic_lua.shore_guns")

function M.cover_landing(view, memory, L)
    -- CoverLanding: air, sea and space groups cover the beach.
    if L.site_x ~= nil then
        M.attack_at(view, memory, L.site_x, L.site_y, {air = true, sea = true, space = true, why = "cover",
            water_x = L.water_x, water_y = L.water_y})
    end
end

function M.free_transports(memory)
    local used, ships = ships_in_use(memory), {}
    for _, t in ipairs(NAVY.transports("sea")) do
        if not used[t.id] and t.cargo == 0 then ships[#ships+1] = t end
    end
    return ships
end

function M.cross_back(c, g, why)
    c.home = true
    if c.L and not c.sea_done then NAVY.return_home(c.L) end
    print(string.format("classic_lua army.cross id=%d back why=%s", g.id, why))
end

local routes = require("classic_lua.lift")
local airlift = require("classic_lua.airlift")

function M.board_air(c, g, plan, screen)
    M.coast.rally(plan.zone)
    c.flight = assert(airlift.plan(plan.air, plan.zone, plan.home))
    c.ship_type, c.air_type = plan.ship_type, plan.air_type
    c.screen = screen
    if c.L then c.L.mixed = true end
    print(string.format("classic_lua embark.air id=%d n=%d craft=%d sea=%d x=%d y=%d",
        g.id,#plan.air.units,#plan.air.ships,plan.sea and #plan.sea.units or 0,plan.zone.x,plan.zone.y))
end

-- Keep a mixed formation together at the loading point. A recall
-- after departure must not erase troops already on the far shore.
function M.landing_step(view, memory, g, c)
    local L, flight = c.L, c.flight
    local danger = c.expedition and M.dispatch.home_under_attack(memory)
    if L and not c.sea_done and not c.home then
        local coast = M.coast.check(L, view.time, g.id)
        if danger and L.state == "board" then
            M.cross_back(c, g, "home")
        elseif coast == "blocked" or flight and coast == "divert" and L.state == "board" then
            M.cross_back(c, g, "guarded")
        elseif coast == "divert" then
            M.cover_landing(view, memory, L)
        end
        if c.expedition and not flight and L.state == "board" and view.time >= (L.channel_check or 0) then
            L.channel_check = view.time + 3000
            local blocker = routes.channel(L, c.ship_type, view.time)
            if blocker then M.cross_back(c, g, blocker) end
        end
    end
    if flight and not c.air_done then
        local order, back = routes.orders(flight, L, c.ship_type, c.air_type, c.home or danger or c.sea_error)
        if order == "recall" and not c.recalled then
            c.recalled = true
            print(string.format("classic_lua embark.recall id=%d phase=%s why=%s",
                g.id, flight.state, flight.warning or "abort"))
        end
        if back and not c.home then M.cross_back(c, g, "airlift") end
        local code, out = airlift.step(flight, order)
        if code then
            c.air_done = true
            if code == "landed" then
                c.air_out = out
            else
                c.air_error = out
                if L and L.state == "board" and not c.home then M.cross_back(c, g, out) end
            end
        end
    end
    if L and not c.sea_done then
        FERRY.escort(L, view.time)
        if not FERRY.muster(L, view.time) then
            local code, out = NAVY.landing_step(L)
            if not flight then return code, out end
            if code == "aborted" and not c.home and #L.ships > 0 and (L.state == "board" or L.aboard > 0) then
                M.cross_back(c, g, out)
                return
            end
            if code then
                c.sea_done = true
                if code == "landed" then c.sea_out = out else c.sea_error = out end
            end
        end
    end
    if not c.air_done or (L and not c.sea_done) then return end
    -- A shore diversion may have sent only the ships back. Keep
    -- the survivors of the flight at the objective in that case.
    local out = {}
    local keep_air = c.home and c.air_out and #c.air_out > 0
    for _, ids in ipairs({not keep_air and c.sea_out or {}, c.air_out or {}}) do
        for _, id in ipairs(ids) do
            local u = ai.unit(id)
            if u and u.player == ai.me() and not u.inside then out[#out+1] = id end
        end
    end
    if #out == 0 then return "aborted", c.air_error or c.sea_error or "lost" end
    if keep_air then c.home, c.L = nil, nil end
    return "landed", out
end

local function cross_step(view, memory, g)
    local c = g.crossing
    if not (c and c.home) and M.made_peace(view, g.enemy) then
        local L = c and c.L
        if L == nil and not (c and c.flight) then
            end_crossing(view, memory, g, nil)
            assign_task(view, memory, g)
            return
        elseif not L or L.state ~= "unload" then
            -- Back to the shore they left. A landing that has begun is finished.
            M.cross_back(c, g, "peace")
        end
    end
    if c == nil then
        c = {t = view.time}
        g.crossing = c
        g.manual = true
        print(string.format("classic_lua army.cross id=%d start units=%d to=%d,%d", g.id, #g.units, g.x, g.y))
    end
    if not c.L and not c.flight then
        if view.time >= M.shore_guns.deadline(c, CROSS_WAIT_MS) and view.embark ~= g.id then
            end_crossing(view, memory, g, c.delay or (view.embark ~= nil and "waiting" or "no_ships"))
            return
        end
        if (c.fire or view.embark ~= nil) and M.dispatch.home_under_attack(memory) then
            end_crossing(view, memory, g, "home")
            return
        end
        if c.fire then
            local L = c.fire
            if view.time < L.check_after then return end
            if M.coast.check(L, view.time, g.id) == "blocked" then
                if not M.shore_guns.bombard(view, memory, g, L) then
                    end_crossing(view, memory, g, "guarded")
                end
                return
            end
            -- Recheck the passengers, the ships and the coast from
            -- scratch. Other groups could use the transports meanwhile.
            c.fire, c.delay = nil, nil
            print(string.format("classic_lua coast.resume id=%d", g.id))
        end
        if view.embark ~= nil and view.embark ~= g.id then return end
        local ships = M.free_transports(memory)
        local foot, screen = FERRY.passengers(g.units)
        if #foot == 0 then
            end_crossing(view, memory, g)
            return
        end
        local plan = view.embark == g.id and view.voyage
        if plan then c.expedition, c.ship_type = true, plan.ship_type end
        if plan and plan.air and not plan.sea then
            M.board_air(c, g, plan, screen)
            return
        end
        local lift = plan and plan.sea or NAVY.manifest(foot, ships, "sea")
        if lift.excluded > 0 then
            end_crossing(view, memory, g, "ineligible")
            return
        end
        -- A growing field army can outgrow every new ship before it
        -- launches. Allow a substantial first wave. Wait for the whole
        -- force on small raids, aid missions and coordinated expeditions.
        local wave = not plan and view.embark == nil and #lift.units < #foot and #lift.units >= 16
            and memory.t and memory.t.island and not memory.t.deathmatch
            and g.mission ~= 3 and not g.wonder_id and not g.wonder_defend
            and not M.dispatch.home_under_attack(memory)
        if (plan or wave or #lift.units == #foot) and #lift.ships > 0 then
            local L, why = NAVY.plan({x = g.x, y = g.y, player = g.enemy or 0}, lift.units, lift.ships,
                {crossing=true, site_x=c.approach and c.approach.site_x, site_y=c.approach and c.approach.site_y})
            if L == nil then
                end_crossing(view, memory, g, "plan_" .. tostring(why))
                return
            end
            local coast = M.coast.check(L, view.time, g.id)
            if coast == "blocked" or plan and plan.air and coast == "divert" then
                if not plan and not M.dispatch.home_under_attack(memory)
                        and M.shore_guns.bombard(view, memory, g, L) then
                    c.fire, c.delay = L, "guarded"
                    return
                end
                end_crossing(view, memory, g, "guarded")
                return
            end
            M.cover_landing(view, memory, L)
            L.expedition = c.expedition
            c.L = L
            if plan and plan.air then
                M.board_air(c, g, plan, screen)
            elseif #lift.units < #foot then
                -- Do not release the reserve until the ships have a
                -- valid boarding point and a safe beach.
                if wave then
                    print(string.format("classic_lua convoy.wave id=%d available=%d sail=%d left=%d",
                        g.id, #foot, #lift.units, #foot-#lift.units))
                end
                local keep = {}
                for _, id in ipairs(lift.units) do keep[#keep+1] = id end
                for _, id in ipairs(screen) do keep[#keep+1] = id end
                G.landed(g, keep)
            end
            if #screen > 0 then L.screen = screen end
            print(string.format("classic_lua army.cross id=%d board ships=%d units=%d screen=%d islands=%d,%d beach=%d,%d",
                g.id, #lift.ships, #lift.units, #screen, L.origin or 0, L.destination or 0, L.site_x or -1, L.site_y or -1))
            return
        end
        local class = FERRY.transport_class(view)
        if class == nil then
            end_crossing(view, memory, g, "no_dock")
            return
        end
        if memory.t and memory.t.island and c.ships ~= #lift.ships then
            c.ships = #lift.ships
            print(string.format("classic_lua convoy.short id=%d units=%d fit=%d ships=%d missing=%d hull=%s",
                g.id, #foot, #lift.units, c.ships, lift.missing, class))
        end
        local needs = M.dispatch.needs(view)
        needs.crossing = math.max(needs.crossing or 0, lift.missing)
        return
    end
    local res, out = M.landing_step(view, memory, g, c)
    if res == "landed" then
        local landed = #out
        for _,id in ipairs(c.screen or c.L and c.L.screen or {}) do
            local u = ai.unit(id)
            if u and u.player == ai.me() and not u.inside then out[#out+1] = id end
        end
        G.landed(g, out)
        if c.home then
            print(string.format("classic_lua army.cross id=%d returned n=%d", g.id, landed))
            end_crossing(view, memory, g, "home")
            return
        end
        local sx, sy
        if c.L then sx, sy = c.L.site_x, c.L.site_y
        else sx, sy = c.flight.zone.x, c.flight.zone.y end
        if landed > 0 and (c.expedition or NAVY.same_island(sx, sy, g.x, g.y)) then
            g.landing = {x=g.x, y=g.y, sx=sx, sy=sy}
            if c.expedition then
                g.landing.expedition = true
                local approach = c.L or c.approach
                g.landing.sea = approach and approach.sea
            end
        end
        -- A march can split, take reinforcements or change equipment
        -- during boarding. Record actual arrivals without the escort.
        for first = 1, landed, 20 do
            local ids = {}
            for i = first, math.min(landed, first+19) do
                local u = ai.unit(out[i])
                ids[#ids+1] = u and u.id or out[i]
            end
            print(string.format("classic_lua embark.roster id=%d at=%d ids=%s",
                g.id, first, table.concat(ids, ",")))
        end
        print(string.format("classic_lua army.cross id=%d landed n=%d screen=%d", g.id, landed, #out-landed))
        end_crossing(view, memory, g, nil)
        set_place(g, "attack", g.x, g.y, g.radius, g.target)
    elseif res == "aborted" then
        -- A timeout can leave troops aboard. Give them one return
        -- trip before releasing the transports and the group.
        if c.L and not c.home and not c.sea_done and #c.L.ships > 0 and (c.L.aboard or 0) > 0 then
            M.cross_back(c, g, out)
            return
        end
        end_crossing(view, memory, g, "aborted_" .. tostring(out))
    end
end

-- the sub-groups' life: wait for the slots (at the rally point), gather (30 s at most), the task; a task done is
-- given again
-- ---------------------------------------------------------------------------------------------------------------
-- The air sub-groups (EECPASGAir with its units EECPASGUAirBomber and EECPASGUAirFighter): the planes of a group.
-- A manual lib.groups group: no rally point (they take off from their airports and carriers when the slots are
-- filled: the Launch state), a task as a land sub-group's but within the planes' fuel reach (CanReach), the
-- targets round the task's place (the air target filter: no walls, runways or animals), each plane's own target
-- (ChooseTarget: one it can hurt, the armed first, its prejudices first: AssignPrejudices), fighters flying to
-- the target's tile (the engine's dogfight), the others attacking it; a plane with nothing to do flies to the task's
-- place again (from its base too: the engine brings it home when its fuel runs out). DEVIATIONS: the target score
-- is the port's (armed, prejudice, distance; not ScoreTarget's), the route is the engine's (no air route request)

local KIND_FIGHTER, KIND_FIGHTER2, KIND_BOMBER = 0xc, 0x17, 0xe
local AIR_SCAN = 15              -- the targets' reach round the task's place (tiles)
local AIR_RESEND_MS = 10000      -- a plane given nothing is sent to the task's place again after this
local AIR_KEEP2 = 100            -- EECPASGUAirBomber::Retarget: the current target kept while within 10 tiles

-- a plane's fuel reach in tiles from its base (CountUnitsInRange: flight seconds x speed x 0.9); nil: no limit
local function air_range(c)
    local ft = c.flight_time or 0
    if ft <= 0 or (c.speed or 0) <= 0 then
        return nil
    end
    return (ft // 1000) * c.speed * 9 // 1000
end

-- Only offer a pair that can leave a friendly airport now. Existing
-- sorties and carrier defense keep their aircraft.
function M.ready_fighters(x, y)
    local ready, based, flying = {}, 0, 0
    for _, plane in ipairs(own_air()) do
        local c = cls(plane.type)
        if (c.ai_kind == KIND_FIGHTER or c.ai_kind == KIND_FIGHTER2)
                and ai.can_hurt(plane.type, "a_fighter12_f_15") then
            local base = plane.inside and R.unit(plane.inside)
            if base and base.type == C.airport and base.player == ai.me() then
                based = based + 1
                local r = air_range(c)
                if not r or d2(base.x, base.y, x, y) <= r*r then
                    ready[#ready+1] = plane.id
                    if #ready == 2 then break end
                end
            elseif not plane.inside then
                flying = flying + 1
            end
        end
    end
    return ready, based, flying
end
-- CanReach: an empty group, or a plane without a fuel limit, or one whose base lies within its reach of the place
local function air_reach(g, x, y)
    if #g.units == 0 then
        return true
    end
    local cols = ai.get(g.units, {"type", "x", "y", "inside", "base"})
    for k = 1, #g.units do
        local ty = cols.type[k]
        if ty ~= nil then
            local r = air_range(cls(ty))
            if r == nil then
                return true
            end
            local b = R.unit(cols.inside[k] or cols.base[k] or 0)
            if b ~= nil and d2(b.x, b.y, x, y) <= r * r then
                return true
            end
        end
    end
    return false
end

-- AssignPrejudices (on every new task): a bomber may prefer citizens (10%) or anti-air units (a chance of 15-40%
-- for the group), a fighter bombers (35-70%); each only when its weapon hurts that kind. Bits: 1 citizens, 2
-- anti-air, 4 bombers
local function air_prejudices(g)
    g.prej = {}
    local aa_k, bomber_k = ai.random(150, 400), ai.random(350, 700)
    for _, id in ipairs(g.units) do
        local u = R.unit(id)
        if u ~= nil then
            local k = cls(u.type)
            local bits = 0
            if not k.is_transport then
                local ak = k.ai_kind or 0
                if ak == KIND_FIGHTER or ak == KIND_FIGHTER2 then
                    if ai.can_hurt(u.type, "a_bomber_11_b_17") and T.random_k() <= bomber_k then
                        bits = bits | 4
                    end
                else
                    if ai.can_hurt(u.type, C.citizen) and T.random_k() <= 100 then
                        bits = bits | 1
                    end
                    if T.random_k() <= aa_k then
                        bits = bits | 2
                    end
                end
            end
            g.prej[tostring(id)] = bits
        end
    end
end

-- the air task: an attack (mission 0 or 2) the target's weakest territory within reach; else the defence ladder of
-- the planes (GetGuardChokepointPercentage: guard_chokepoint_air_percentage; the town: guard_town_percentage, at the
-- town as a defence task - DEVIATION: not in the town's aid package; the continent: always); else the rally point
local function assign_air_task(view, memory, g)
    if M.home_task(view, memory, g) then
        air_prejudices(g)
        return
    end
    if M.peace_task(view, memory, g) then
        g.sent = {}
        return
    end
    local b = memory.t.behavior
    local why = nil
    if g.goto_x ~= nil then
        if air_reach(g, g.goto_x, g.goto_y) then
            g.mission = 2
            set_place(g, "attack", g.goto_x, g.goto_y, 0, g.enemy)
            why = "location"
        end
        g.goto_x, g.goto_y = nil, nil
    end
    if why == nil and g.wonder_id ~= nil and M.wonder_task(view, g) and air_reach(g, g.x, g.y) then
        why = "wonder"
    end
    if why == nil and (g.mission == 2 or g.mission == 0) then
        local regions = target_regions(memory, g.enemy)
        for i = #regions, 1, -1 do
            local pick = regions[i]
            if air_reach(g, pick.x, pick.y) and not (g.last_x == pick.x and g.last_y == pick.y) then
                g.mission = 2
                g.last_x, g.last_y = pick.x, pick.y
                set_place(g, "attack", pick.x, pick.y, 0, g.enemy)
                why = "territory"
                break
            end
        end
        if why == nil then
            g.mission = 0
        end
    end
    local x, y = g.cx or g.x, g.cy or g.y
    if x == nil then
        x, y = -1, -1
    end
    if x == nil or x < 0 then
        x, y = rally_point(view)
    end
    if why == nil and ai.choke_point ~= nil and T.random_k() < (b.guard_chokepoint_air_percentage_k or 0) then
        local cx, cy = ai.choke_point(x, y, 0, ai.random(0, 1 << 30), ai.random(1, 0x7fffffff))
        if cx ~= nil and air_reach(g, cx, cy) then
            g.mission = 1
            set_place(g, "defend", cx, cy, GUARD_RADIUS, 0)
            why = "choke"
        end
    end
    if why == nil and T.random_k() < b.guard_town_percentage_k then
        local tw = threatened_town(memory)
        if tw ~= nil then
            g.mission = 1
            guard_town(g, tw)
            why = "town"
        end
    end
    if why == nil then
        local px, py = continent_point(view, x, y)
        if px ~= nil and air_reach(g, px, py) then
            g.mission = 1
            set_place(g, "defend", px, py, GUARD_RADIUS, 0)
            why = "land"
        end
    end
    if why == nil then
        local rx, ry = rally_point(view)
        set_place(g, "defend", rx, ry, GUARD_RADIUS, 0)
        why = "return"
    end
    g.task_t = view.time
    g.task_check = view.time + ai.random(15, 180) * 1000
    g.sent = {}
    air_prejudices(g)
    print(string.format("classic_lua army.task id=%d mission=%d %s at=%d,%d units=%d air", g.id, g.mission, why, g.x,
        g.y, #g.units))
end

-- IsLocationTaskValid (every 15-180 s): an attack while the target's known units or buildings stand within 2
-- regions of the place; a defence lapses 35% of the time
local function air_task_valid(view, memory, g)
    if view.time < (g.task_check or 0) then
        return true
    end
    -- If the entire wing had to stand down, try another objective
    -- at the ordinary review even if the original target is still alive.
    if g.air_blocked and g.air_blocked >= #g.units then return false end
    local ok
    if g.task == "attack" then
        ok = #ai.memory{player = g.enemy, near = {g.x, g.y, REGION * 2}, limit = 1} > 0
            or #ai.seen{enemy = true, player = g.enemy, near = {g.x, g.y, REGION * 2}} > 0
    else
        ok = T.random_k() <= 650
    end
    if ok then
        g.task_check = view.time + ai.random(15, 180) * 1000
    end
    return ok
end

-- the air target filter round the place: enemies seen, no walls (towers are), runways, resources or animals
local function air_targets(g)
    local f = {enemy = true, near = {g.x, g.y, AIR_SCAN}}
    if g.task == "attack" and g.enemy ~= 0 then
        f.player = g.enemy
    end
    local out = {}
    for _, id in ipairs(ai.seen(f)) do
        local u = ai.unit(id)
        if u ~= nil then
            local cat = u.category
            local t = u.type or ""
            if cat ~= "resource" and cat ~= "animal" and cat ~= "ambient" and cat ~= "projectile"
                    and string.sub(t, 1, 7) ~= "b_wall_" and string.find(t, "runway", 1, true) == nil then
                out[#out + 1] = u
            end
        end
    end
    table.sort(out, function(a, b2) return a.id < b2.id end)
    return out
end

-- ChooseTarget for one plane: a target its weapon hurts; its prejudices first, then the armed, then the nearest
local function air_choose(u, k, bits, targets, hurts)
    local best, bs = nil, nil
    for _, t in ipairs(targets) do
        local key = u.type .. ">" .. t.type
        local h = hurts[key]
        if h == nil then
            h = ai.can_hurt(u.type, t.type)
            hurts[key] = h
        end
        if h then
            local tk = cls(t.type)
            local pref = ((bits & 1) ~= 0 and t.category == "citizen")
                or ((bits & 2) ~= 0 and (tk.ai_kind or 0) == KIND_ANTI_AIR)
                or ((bits & 4) ~= 0 and (tk.ai_kind or 0) == KIND_BOMBER)
            local s = (pref and 0 or 2000000) + (t.armed and 0 or 1000000) + d2(u.x, u.y, t.x, t.y)
            if bs == nil or s < bs then
                best, bs = t, s
            end
        end
    end
    return best
end

-- A fighter chases past its waypoint. Leave room for the turn in
-- addition to the hull and upgrade allowance used by ships. Check
-- the destination, a moving contact and the plane on its way out.
local function break_off(view, g, u, pick, key)
    local guns = R.memo("fighter.aa." .. u.type, function()
        if not ai.can_hurt(u.type, "a_fighter12_f_15") then return {} end
        return M.coast.batteries(u.type, 9)
    end)
    if #guns == 0 then
        if g.recovering then g.recovering[key] = nil end
        return false
    end
    -- A turn back toward base can take the jet out of range by the
    -- next step. Finish withdrawing before attempting another pass.
    local review = g.task_check or 0
    local recalled = g.recovering and g.recovering[key] == review
    if not recalled and not (G.defended(guns, g.x, g.y)
            or pick and G.defended(guns, pick.x, pick.y)
            or not u.inside and G.defended(guns, u.x, u.y)) then return false end
    g.recovering = g.recovering or {}
    g.recovering[key] = review
    if not u.inside and (not recalled or view.time >= (g.sent[key] or 0)) then
        local base = u.base and R.unit(u.base)
        local x, y = view.town_x, view.town_y
        if base and base.player == ai.me() then x, y = base.x, base.y end
        if x and x >= 0 and not G.defended(guns, x, y) then
            g.sent[key] = view.time + AIR_RESEND_MS
            ai.move({u.id}, x, y, {forced=true})
        end
    end
    return true
end

-- the planes' orders (EECPASGUAirBomber / EECPASGUAirFighter::Update, AttackWith, SendUnitTo)
local function air_step(view, memory, g)
    local targets = air_targets(g)
    local hurts = {}
    local fighting = 0
    local screened = 0
    local attacks, moves, sends = {}, {}, {}
    g.sent = g.sent or {}
    g.prej = g.prej or {}
    for _, id in ipairs(g.units) do
        local u = ai.unit(id)
        if u ~= nil then
            local k = cls(u.type)
            local ak = k.ai_kind or 0
            local fighter = g.space or ak == KIND_FIGHTER or ak == KIND_FIGHTER2
            local key = tostring(id)
            local aim = g.aims[id]
            local cur = aim ~= nil and ai.unit(aim) or nil
            local pick = nil
            -- a bomber keeps a live target within 10 tiles
            if cur ~= nil and not fighter and u.inside == nil and d2(u.x, u.y, cur.x, cur.y) <= AIR_KEEP2 then
                pick = cur
            elseif #targets > 0 then
                pick = air_choose(u, k, g.prej[key] or 0, targets, hurts)
            end
            if fighter and not g.space and g.task == "attack" and (k.flight_time or 0) > 0
                    and break_off(view, g, u, pick, key) then
                screened = screened + 1
                g.aims[id] = nil
            elseif pick ~= nil then
                fighting = fighting + 1
                if aim ~= pick.id or u.action == "idle" or u.action == "inside" then
                    g.aims[id] = pick.id
                    if fighter then
                        local mk = pick.x * 10000 + pick.y
                        moves[mk] = moves[mk] or {}
                        table.insert(moves[mk], id)
                    else
                        attacks[pick.id] = attacks[pick.id] or {}
                        table.insert(attacks[pick.id], id)
                    end
                end
            else
                g.aims[id] = nil
                if (u.action == "idle" or u.action == "inside") and view.time >= (g.sent[key] or 0) then
                    g.sent[key] = view.time + AIR_RESEND_MS
                    sends[#sends + 1] = id
                end
            end
        end
    end
    for _, tid in ipairs(ai.keys(attacks)) do
        ai.attack(attacks[tid], tid)
    end
    for _, mk in ipairs(ai.keys(moves)) do
        ai.move(moves[mk], mk // 10000, mk % 10000, {forced = true})
    end
    if #sends > 0 and g.x >= 0 then
        ai.move(sends, g.x, g.y, {forced = g.mission ~= 1})
    end
    if screened > 0 and not g.air_blocked then
        print(string.format("classic_lua air.screen group=%d fighters=%d goal=%d,%d", g.id, screened, g.x, g.y))
    end
    g.air_blocked = screened > 0 and screened or nil
    g.state = fighting > 0 and "fighting" or "air"
end

-- the air sub-group's life: wait for the slots (the deadline cancels the rest), launch with a task, then the orders,
-- a new task when the old one lapses
local function air_update(view, memory, g)
    if g.phase == "wait" then
        if #g.slots == 0 and #g.units > 0 then
            g.phase, g.phase_t = "task", view.time
            assign_air_task(view, memory, g)
        end
        return
    end
    if g.phase ~= "task" or #g.units == 0 then
        return
    end
    if g.task == "attack" and M.made_peace(view, g.enemy) then
        assign_air_task(view, memory, g)
        local out = {}
        for _, id in ipairs(g.units) do
            local u = ai.unit(id)
            if u ~= nil and u.inside == nil then out[#out + 1] = id end
        end
        if #out > 0 then ai.move(out, g.x, g.y, {forced = true}) end
    elseif g.state ~= "fighting" and not air_task_valid(view, memory, g) then
        assign_air_task(view, memory, g)
    end
    air_step(view, memory, g)
end

-- A ship waiting at a dock can block the only exit for the next hull.
-- Pick a nearby assembly point once, along an open ray in the same area.
local function clear_dock(g)
    local u = R.unit(g.units[1])
    if not u or u.inside or u.action ~= "idle" then return end
    g.dock_checked = true
    for _, id in ipairs(ai.units{category = "building", near = {u.x, u.y, 6}}) do
        local dock = R.unit(id)
        if dock and (dock.type == T.C.dock or dock.type == T.C.navy_yard or dock.type == T.C.space_dock) then
            local area = ai.area(u.x, u.y)
            if not area or area.category ~= (g.spaceship and 4 or 2) then return end
            local best, bx, by = 0
            for _, dir in ipairs({{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {1, 1}, {1, -1}, {-1, 1}, {-1, -1}}) do
                local dx, dy = dir[1], dir[2]
                local steps = (dx == 0 or dy == 0) and 8 or 6
                local x, y = u.x + dx * steps, u.y + dy * steps
                local dist = d2(x, y, dock.x, dock.y)
                if dist > best and dist >= 64 then
                    local open = true
                    for i = steps, 1, -1 do
                        local t = ai.area(u.x + dx * i, u.y + dy * i)
                        if not t or t.id ~= area.id then
                            open = false
                            break
                        end
                    end
                    if open then best, bx, by = dist, x, y end
                end
            end
            if bx then set_place(g, "defend", bx, by, g.radius, 0) end
            return
        end
    end
end

-- A siege weapon in a transport or since converted cannot help
-- this group against a tower. Use the live owners on both checks.
function M.has_breach_unit(g)
    local cols = ai.get(g.units, {"type", "inside", "player"})
    local me = ai.me()
    for i, name in pairs(cols.type) do
        if not cols.inside[i] and cols.player[i] == me then
            local kind = cls(name).ai_kind
            if TAC.SIEGE[name] or kind == KIND_SIEGE or kind == KIND_ARTILLERY then return true end
        end
    end
    return false
end

-- A large force can still overrun a lightly defended site. After
-- losing the last gun in a tower attack, pull its escort back on
-- the next building hit. Any remaining breach unit keeps it there.
function M.tower_shot(view, memory, g)
    if not view.guard_hits or not memory.t or g.phase ~= "task" or g.task ~= "attack" or g.mission ~= 2
        or g.sea or g.air or g.spaceship or g.crossing or not g.cx or view.town_x < 0
        or view.era < ERA.copper or view.era > ERA.industrial
        or memory.t.deathmatch or memory.t.island or memory.t.planets
        or d2(g.cx, g.cy, view.town_x, view.town_y) <= GUARD_RADIUS^2
        or (#g.units > 16 and not SIEGE.recent_tower(g, view.time)) then return end
    for _, id in ipairs(g.units) do
        if view.guard_hits[id] then
            if M.has_breach_unit(g) then return end
            return id
        end
    end
end

-- An army can defend home during muster, then take its first attack
-- later. Record the soldiers once, before any can die between samples.
local function record_march(g)
    if g.march_logged or g.sea or g.air or g.role ~= "army" or g.phase ~= "task"
        or g.task ~= "attack" or #g.units == 0 then return end
    -- A defender can die or change hands just before reassignment,
    -- ahead of the next group update. Observe without changing orders.
    local roster = {units=g.units, aims={}, lost=g.lost}
    muster(roster)
    local ids = roster.units
    if #ids == 0 then return end
    g.march_logged = true
    -- Keep each line under 400 bytes.
    local names = ai.get(ids, {"type"}).type
    for first = 1, #ids, 6 do
        local pieces = {}
        for i = first, math.min(first + 5, #ids) do
            pieces[#pieces+1] = ids[i] .. ":" .. (names[i] or "-")
        end
        print(string.format("classic_lua army.march id=%d n=%d at=%d ids=%s",
            g.id, #ids, first, table.concat(pieces, ",")))
    end
    for first = 1, #ids, 24 do
        print(string.format("classic_lua army.roster id=%d lost=%d at=%d,%d units=%s",
            g.id, roster.lost or 0, g.x, g.y,
            table.concat(ids, ",", first, math.min(first + 23, #ids))))
    end
end

-- A re-evaluation that simply alternates between the same two
-- regions should respect a living objective the group is closing on.
function M.reversal(g, pick)
    -- Let the army turn back to a nearer target. Keep its course only
    -- when the same two destinations would pull it farther away.
    return g.last_x == g.x and g.last_y == g.y and g.previous_x == pick.x and g.previous_y == pick.y
        and g.cx ~= nil and d2(g.cx, g.cy, g.x, g.y) < d2(g.cx, g.cy, pick.x, pick.y)
end

-- A skirmish on the road can end before the formation reaches
-- its objective. Keep the route the group has just resumed. Give
-- up if successive engagements leave it no closer, the site is
-- cleared, or the commander has paused the operation.
function M.on_course(memory, g)
    if g.mission ~= 2 or g.task ~= "attack" or g.state ~= "moving"
            or g.sea or g.air or g.cover_landing or g.wonder_id or not g.cx
            or (g.enemy or 0) <= 0 or not memory.spears or not U.hire_for_jobs(memory)
            or M.dispatch.home_under_attack(memory)
            or not M.dispatch.objective_ready(memory, g.x, g.y) then return false end
    local dist = d2(g.cx, g.cy, g.x, g.y)
    if dist <= G.ARRIVE^2 then return false end
    local prior = g.approach
    if prior and g.x == prior.x and g.y == prior.y and dist >= prior.distance then return false end
    if #ai.memory{player=g.enemy, buildings=true, near={g.x,g.y,4}, limit=1} == 0 then return false end
    g.approach = {x=g.x,y=g.y,distance=dist}
    print(string.format("classic_lua army.continue id=%d from=%d,%d at=%d,%d units=%d",
        g.id,g.cx,g.cy,g.x,g.y,#g.units))
    return true
end

local function update_groups(view, memory, column_ready)
    local mem = army(memory)
    local returned
    -- (the transports the crossings hold, for the ferries)
    memory.cross_ships = {}
    for _, g in ipairs(G.all(mem)) do
        if g.crossing ~= nil and g.crossing.L ~= nil then
            for _, id in ipairs(g.crossing.L.ships) do
                memory.cross_ships[id] = true
            end
        end
    end
    for _, g in ipairs(G.all(mem)) do
        if g.role == "army" and g.air then
            air_update(view, memory, g)
        elseif g.role == "army" then
            local hit = M.tower_shot(view, memory, g)
            if hit then
                print(string.format("classic_lua army.recall id=%d n=%d hit=%d by=%d at=%d,%d", g.id, #g.units,
                    hit, view.guard_hits[hit], g.cx, g.cy))
                if #g.units > 16 then
                    local line = g.line
                    print(string.format("classic_lua army.last_gun id=%d gun=%d tower=%d elapsed=%d",
                        g.id, line.gun, line.id, view.time - line.firing))
                end
                -- Walk home in legs. A stalled formation gets a direct
                -- order to the town after three minutes.
                g.phase, g.phase_t = "recover", view.time
                g.direct_home_t = view.time + 3 * 60000
                G.retreat(view, mem, g)
            elseif g.phase == "recover" then
                -- A column recalled for a home alarm arrives as a
                -- formed guard. A stop here would break it up while
                -- the threat is still active. Keep the same deadline.
                local timeout = view.time >= g.phase_t + 5 * 60000
                if g.cover_alarm and not timeout and g.task == "defend" and #g.units > 0
                        and M.dispatch.home_under_attack(memory) then
                    if not g.stand_logged then
                        print(string.format("classic_lua dispatch.stand id=%d n=%d at=%d,%d",
                            g.id, #g.units, g.x, g.y))
                        g.stand_logged = true
                    end
                elseif g.task ~= "retreat" or timeout then
                    print(string.format("classic_lua army.returned id=%d n=%d ms=%d home=%d",
                        g.id, #g.units, view.time - g.phase_t, g.task == "defend" and 1 or 0))
                    if g.task == "defend" then
                        returned = #g.units
                    end
                    -- On timeout release the soldiers without cancelling their walk.
                    G.disband(mem, g, g.task == "retreat")
                end
            elseif g.phase == "wait" then
                if #g.slots == 0 then
                    g.phase, g.phase_t = "gather", view.time
                elseif g.sea and not g.dock_checked and g.state == "arrived" and #g.units > 0 then
                    clear_dock(g)
                end
            elseif g.phase == "gather" then
                local rx, ry = rally_point(view)
                if g.sea then rx, ry = g.x, g.y end
                local all = true
                for _, id in ipairs(g.units) do
                    local u = R.unit(id)
                    if u ~= nil and rx ~= nil and d2(u.x, u.y, rx, ry) > 144 then
                        all = false
                    end
                end
                if (all or view.time - g.phase_t >= GATHER_MS) and muster(g) > 0
                        and (not column_ready or column_ready(view, memory, g)) then
                    g.phase = "task"
                    assign_task(view, memory, g)
                end
            elseif g.phase == "task" and #g.units > 0 and (g.crossing ~= nil or needs_crossing(view, memory, g)) then
                cross_step(view, memory, g)
            elseif g.phase == "task" and #g.units > 0 then
                -- (EECPASGLand: a sub-group whose fight is over goes idle and is given a task again)
                local fought = g.was_fighting and g.state ~= "fighting"
                if fought and g.state == "moving" and g.opening and view.time < (g.advance_until or 0)
                        and SIEGE.passed(g, g.opening, view.time) then
                    print(string.format("classic_lua fort.continue group=%d at=%d,%d goal=%d,%d",
                        g.id, g.opening.x, g.opening.y, g.x, g.y))
                    fought = false
                end
                g.was_fighting = g.state == "fighting"
                if g.task == "attack" and M.made_peace(view, g.enemy) then
                    assign_task(view, memory, g)
                elseif fought and not g.sea and g.mission ~= 3 then
                    assign_task(view, memory, g, true)
                elseif g.task == "attack" and g.state == "arrived" then
                    assign_task(view, memory, g)
                -- A counter force holds a home post. A random sea patrol
                -- still needs another destination once it arrives or stalls.
                elseif g.task == "defend" and (g.mission ~= 3 or g.sea and not g.spaceship and g.patrol_left)
                        and g.state ~= "fighting"
                        and (g.sea or g.state == "arrived") and view.time >= (g.task_check or 0) then
                    -- A random patrol can take longer than its check timer.
                    -- Keep the destination while the fleet is closing on it.
                    local left = g.sea and g.patrol_left and g.cx and patrol_distance(g, g.cx, g.cy)
                    if left and g.state == "moving" and left <= g.patrol_left - 3 then
                        g.patrol_left, g.task_check = left, view.time + 30000
                    elseif g.sea or ai.random(0, 1) == 0 then
                        if g.mission == 3 then
                            print(string.format("classic_lua patrol.resume id=%d state=%s n=%d at=%d,%d to=%d,%d",
                                g.id, g.state, #g.units, g.cx or -1, g.cy or -1, g.x, g.y))
                        end
                        assign_task(view, memory, g)
                    else
                        g.task_check = view.time + ai.random(10, 120) * 1000
                    end
                end
            end
            record_march(g)
        end
    end
    return returned
end

-- DropSpentGroups: the groups without units and without open slots
local function drop_spent(view, memory)
    local a = army(memory)
    if view.time < a.next_drop then
        return
    end
    a.next_drop = view.time + DROP_MS
    for _, g in ipairs(G.all(a)) do
        if g.role == "army" and #g.units == 0 and #(g.slots or {}) == 0 then
            a.groups[g.id] = nil
        end
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- The defence commander

-- Ship requests use the regular production queue and the town's population rules.
-- units_available measures a target share and can be negative with free population.
-- CheckNaval: every ship_maintenance_timer minutes, with more than 50 water tiles on the map, the warships (own and
-- asked for) topped up to the difficulty's ships_to_maintain by a group of a sea-only strategy (kind 5: a defence
-- group) against a random enemy; the peace rules hold it back as an attack's.
local function check_naval(view, memory)
    local a = army(memory)
    if view.time <= (a.next_naval or 0) then
        return
    end
    local t = memory.t
    local b = t.behavior
    if (t.water_tiles or 0) > 50 then
        local limit
        if t.deathmatch then
            limit = T.by_difficulty(memory, b.ships_to_maintain_dm_easy, b.ships_to_maintain_dm_medium,
                b.ships_to_maintain_dm_hard)
        else
            limit = T.by_difficulty(memory, b.ships_to_maintain_easy, b.ships_to_maintain_medium,
                b.ships_to_maintain_hard)
        end
        local have = #own_ships()
        for _, g in ipairs(G.all(a)) do
            for _, sl in ipairs(g.slots or {}) do
                if domain_of(cls(sl.c)) == "sea" then
                    have = have + 1
                end
            end
        end
        if have < limit then
            local target = random_enemy()
            local p = t.personality
            local peace = (view.era <= ERA.prehistoric and not p.prehistoric_attacks) or (view.era == ERA.stone and not p.stone_attacks)
            if target ~= nil and not peace then
                create_group(view, memory, 5, 1, target, "naval", limit - have)
            end
        end
        local capacity = 0
        for _, u in ipairs(own_ships()) do
            local c = cls(u.type)
            if c.ai_kind == KIND_CARRIER then capacity = capacity + (c.transport or 0) end
        end
        M.dispatch.needs(view).deck_capacity = capacity
    end
    a.next_naval = view.time + b.ship_maintenance_timer * 60000
end

-- CheckSpace: every ship_maintenance_timer minutes on a space map, the space units (own and asked for: armed space
-- classes, no transport) topped up to ships_to_maintain (the warships' number, as the C++ reads it) by a space-only
-- group (kind 5) against a random enemy; and a space carrier more while fewer than the space docks and 4.
local function check_space(view, memory)
    local a = army(memory)
    if view.time <= (a.next_space or 0) then
        return
    end
    local t = memory.t
    local b = t.behavior
    if t.space then
        local limit
        if t.deathmatch then
            limit = T.by_difficulty(memory, b.ships_to_maintain_dm_easy, b.ships_to_maintain_dm_medium,
                b.ships_to_maintain_dm_hard)
        else
            limit = T.by_difficulty(memory, b.ships_to_maintain_easy, b.ships_to_maintain_medium,
                b.ships_to_maintain_hard)
        end
        local have = 0
        for _, id in ipairs(ai.units{}) do
            local u = R.unit(id)
            if u ~= nil then
                local k = cls(u.type)
                if k.domain == "space" and not k.is_transport and not k.building and k.category ~= "citizen" and k.category ~= "boat" then
                    have = have + 1
                end
            end
        end
        for _, g in ipairs(G.all(a)) do
            for _, sl in ipairs(g.slots or {}) do
                if domain_of(cls(sl.c or sl)) == "space" then
                    have = have + 1
                end
            end
        end
        if have < limit then
            local target = random_enemy()
            if target ~= nil then
                create_group(view, memory, 5, 1, target, "space", limit - have, "space")
            end
        end
        M.dispatch.needs(view).space_docks = #ai.units{type = C.space_dock}
    end
    a.next_space = view.time + b.ship_maintenance_timer * 60000
end

-- ---------------------------------------------------------------------------------------------------------------
-- The wonders (EECPCombatManager::RespondToUnit, AttackUnit, DefendUnit, UpdateWonderRace) and the ICBM

local MISSILE_BASE = "cp_missile_base"      -- the ICBM's container (the missile base power)

-- the missile bases holding their ICBM (the ICBM is a missile: no unit of the script's lists; its base's cargo)
local function loaded_bases()
    local out = {}
    for _, id in ipairs(ai.units{type = MISSILE_BASE, built = true}) do
        local u = R.unit(id)
        if u ~= nil and (u.cargo or 0) > 0 then
            out[#out + 1] = id
        end
    end
    return out
end
local WONDER_ATTACK_MS = 150000             -- UpdateWonderRace: a wonder of the racing team attacked every 150 s
local CLOAK_TECH = 0x43d                     -- the cloaking calamity's tech (CheckSpecials)
local CLOAK_THREAT = 500                    -- kDCCalamityThreat 0.5, in the threat's thousandths
local CANNON_CHANCE_K = {200, 400, 600}     -- kCMCannonChance by difficulty: the ICBM fired with a new attack

-- the wonders this step (ai.wonders, once a step)
local function wonders()
    return R.memo("army_wonders", function()
        return ai.wonders()
    end)
end

local function wonder_by_id(id)
    for _, w in ipairs(wonders().list or {}) do
        if w.id == id then
            return w
        end
    end
    return nil
end

local function is_enemy(view, player)
    for _, e in ipairs(view.enemies or {}) do
        if e.player == player then
            return true
        end
    end
    return false
end

-- a wonder's place: its tile when known, else its owner's known town (DEVIATION: the C++ reads every wonder)
local function wonder_place(view, w)
    if w.x ~= nil then
        return w.x, w.y
    end
    for _, e in ipairs(view.enemies or {}) do
        if e.player == w.player and (e.town_x or -1) >= 0 then
            return e.town_x, e.town_y
        end
    end
    return nil
end

-- the wonders of a team (completed or not, as UpdateWonderRace collects them) and the team's count
local function team_wonders(team)
    local list, count = {}, 0
    local ws = wonders()
    for _, w in ipairs(ws.list or {}) do
        if w.team == team then
            list[#list + 1] = w
        end
    end
    for _, p in ipairs(ws.players or {}) do
        if p.team == team then
            count = count + p.count
        end
    end
    return list, count
end

-- a group's wonder task (kAGTaskAttackWonder / kAGTaskDefendWonder): attack it, or defend round it; false when the
-- wonder is gone (the task lapses: IsUnitTaskValid)
local function wonder_task(view, g)
    if g.wonder_id == nil then
        return false
    end
    local w = wonder_by_id(g.wonder_id)
    local x, y
    if w ~= nil then
        x, y = wonder_place(view, w)
    end
    if x == nil then
        g.wonder_id = nil
        return false
    end
    if g.wonder_defend then
        g.mission = 1
        set_place(g, "defend", x, y, GUARD_RADIUS, 0)
    else
        g.mission = 2
        g.enemy = w.player
        set_place(g, "attack", x, y, 0, w.player)
    end
    return true
end
M.wonder_task = wonder_task

-- the groups AttackUnit and DefendUnit may send (CollectAll): the army's sub-groups at a task, with units
local function wonder_groups(memory)
    local out = {}
    for _, g in ipairs(G.all(army(memory))) do
        if g.role == "army" and g.phase == "task" and #g.units > 0 then
            out[#out + 1] = g
        end
    end
    table.sort(out, function(p, q) return p.id < q.id end)
    return out
end

local function retask(view, memory, g, w, defend)
    g.wonder_id, g.wonder_defend = w.id, defend or nil
    if g.air then
        g.task_check = view.time + ai.random(15, 180) * 1000
    end
    wonder_task(view, g)
end

-- AttackUnit: a share of the groups by difficulty (Easy 5-10%, Medium 10-25%, Hard 25-40%, with more than 3 groups)
-- at the wonder and a new attack group; a team with enough wonders to win gets every group and five new ones, and
-- the wonder race starts
local function attack_unit(view, memory, w)
    if not M.dispatch.offense_ready(memory, "wonder") then return end
    local a = army(memory)
    local ws = wonders()
    local _, strength = team_wonders(w.team)
    local groups = wonder_groups(memory)
    local selected = {}
    local all = false
    if strength < (ws.to_win or 0) or (ws.to_win or 0) == 0 then
        if #groups > 3 then
            local lo, hi = T.by_difficulty(memory, 50, 100, 250), T.by_difficulty(memory, 100, 250, 400)
            local n = math.min((ai.random(lo, hi) * #groups + 999) // 1000, #groups)
            for k = 1, n do
                selected[#selected + 1] = groups[k]
            end
        end
    else
        a.race = true
        selected = groups
        all = true
    end
    for _, g in ipairs(selected) do
        retask(view, memory, g, w, false)
    end
    for _ = 1, all and 5 or 1 do
        local g = create_group(view, memory, 0, 2, w.player, "wonder")
        if g ~= nil then
            g.wonder_id = w.id
        end
    end
    print(string.format("classic_lua army.wonder attack id=%d player=%d sent=%d race=%d", w.id, w.player, #selected,
        a.race and 1 or 0))
end

-- DefendUnit: a share of the groups by difficulty (Easy 30-40%, Medium 20-30%, Hard 10-15%, with more than 3 groups)
-- round the own or allied wonder (every group when its team is about to win) and a new defence group
local function defend_unit(view, memory, w)
    local ws = wonders()
    local _, strength = team_wonders(w.team)
    local groups = wonder_groups(memory)
    local selected = {}
    if (ws.to_win or 0) == 0 or strength < ws.to_win then
        if #groups > 3 then
            local lo, hi = T.by_difficulty(memory, 300, 200, 100), T.by_difficulty(memory, 400, 300, 150)
            local n = math.min((ai.random(lo, hi) * #groups + 999) // 1000, #groups)
            for k = 1, n do
                selected[#selected + 1] = groups[k]
            end
        end
    else
        selected = groups
    end
    for _, g in ipairs(selected) do
        retask(view, memory, g, w, true)
    end
    local g = create_group(view, memory, 1, 1, random_enemy(), "wonder")
    if g ~= nil then
        g.wonder_id, g.wonder_defend = w.id, true
    end
    print(string.format("classic_lua army.wonder defend id=%d player=%d sent=%d", w.id, w.player, #selected))
end

-- RespondToUnit (WonderStarted: another player's wonder completed, with the victory conditions on): an own or allied
-- wonder defended, an enemy's attacked (and the next attack choice goes for the leading wonder racer); in the wonder
-- race the 150-s attacks start. UpdateWonderRace: while an enemy team has enough wonders to win, one of its wonders
-- (at random) is attacked every 150 s
local function update_wonders(view, memory)
    local a = army(memory)
    local ws = wonders()
    if not ws.victory then
        return
    end
    a.wonders_known = a.wonders_known or {}
    for _, w in ipairs(ws.list or {}) do
        local key = tostring(w.id)
        if w.built and not a.wonders_known[key] then
            a.wonders_known[key] = true
            if w.player ~= view.player then
                if is_enemy(view, w.player) then
                    a.was_attacked = true
                    attack_unit(view, memory, w)
                    if a.race and a.wonder_t == nil then
                        a.wonder_t = view.time + WONDER_ATTACK_MS
                    end
                else
                    defend_unit(view, memory, w)
                end
            end
        end
    end
    if not a.race then
        return
    end
    -- UpdateWonderRace: the enemy teams with enough wonders
    local racer = nil
    if (ws.to_win or 0) > 0 then
        local teams = {}
        for _, p in ipairs(ws.players or {}) do
            if p.player ~= view.player and is_enemy(view, p.player) then
                teams[p.team] = (teams[p.team] or 0)
            end
        end
        for _, p in ipairs(ws.players or {}) do
            if teams[p.team] ~= nil then
                teams[p.team] = teams[p.team] + p.count
            end
        end
        for _, team in ipairs(ai.keys(teams)) do
            if teams[team] >= ws.to_win then
                racer = team
            end
        end
    end
    a.race = racer ~= nil
    if not a.race then
        a.wonder_t = nil
        return
    end
    if a.wonder_t ~= nil and view.time >= a.wonder_t then
        local list = team_wonders(racer)
        if #list > 0 then
            attack_unit(view, memory, list[ai.random(1, #list)])
            a.wonder_t = view.time + WONDER_ATTACK_MS
        else
            a.wonder_t = nil
        end
    end
end

-- the ICBM fired at a unit: its missile base (the ICBM's container) given the attack
local function fire_icbm(target_id)
    local bases = loaded_bases()
    if #bases == 0 then
        return false
    end
    local code = ai.attack({bases[1]}, target_id)
    print(string.format("classic_lua army.icbm target=%d %s", target_id, tostring(code)))
    return code == "ok"
end

-- Update's ICBM with a new attack (kCMCannonChance by difficulty): the target player's seen unit with the most hit
-- points of 1500 or more (DEVIATION: the most hit points of the class as the player's own improvements give them)
local function icbm_at_player(memory, player)
    if T.random_k() > CANNON_CHANCE_K[(memory.t.difficulty or 2) + 1] then
        return
    end
    if #loaded_bases() == 0 then
        return
    end
    local best, bh = nil, nil
    local recs = {}
    for _, id in ipairs(ai.seen{enemy = true, player = player}) do
        local u = ai.unit(id)
        if u ~= nil then
            recs[#recs + 1] = u
        end
    end
    -- (and its remembered buildings, which ai.attack takes: DEVIATION, the C++ needs the tile seen now)
    for _, m in ipairs(ai.memory{player = player}) do
        if m.building then
            recs[#recs + 1] = m
        end
    end
    for _, u in ipairs(recs) do
        local hp = cls(u.type).hp or 0
        if hp >= 1500 and (bh == nil or hp > bh or (hp == bh and u.id < best)) then
            best, bh = u.id, hp
        end
    end
    if best ~= nil then
        fire_icbm(best)
    end
end

-- Update after a wonder response (mWasAttacked): the enemy with the most wonders (its file's victory share), its
-- team's wonder nearest the town attacked by a new group, and the ICBM at it
local function attack_wonder_racer(view, memory)
    local a = army(memory)
    a.was_attacked = false
    local ws = wonders()
    local best, bc = nil, 0
    for _, p in ipairs(ws.players or {}) do
        if p.player ~= view.player and is_enemy(view, p.player) and p.count > bc then
            best, bc = p, p.count
        end
    end
    if best == nil then
        return
    end
    local tx, ty = R.town(view)
    local near, nd = nil, nil
    for _, w in ipairs(team_wonders(best.team)) do
        local x, y = wonder_place(view, w)
        if x ~= nil and tx ~= nil then
            local d = d2(x, y, tx, ty)
            if nd == nil or d < nd then
                near, nd = w, d
            end
        end
    end
    if near == nil then
        return
    end
    local g = create_group(view, memory, 0, 2, near.player, "wonder")
    if g ~= nil then
        g.wonder_id = near.id
    end
    print(string.format("classic_lua army.wonder racer id=%d player=%d", near.id, near.player))
    fire_icbm(near.id)
end

-- Check special abilities and report strategic missile readiness.
local function check_specials(view, memory)
    local a = army(memory)
    if view.time <= (a.next_special or 0) then
        return
    end
    a.next_special = view.time + memory.t.behavior.ship_maintenance_timer * 30000
    M.dispatch.needs(view).missiles = #loaded_bases()
    -- the cloaking power (kCivPowerCloaking): a capitol whose nearest town's threat passes kDCCalamityThreat (0.5) casts
    -- the cloak (calamity tech 0x43d) at its own tile. DEVIATION: the capitol's power against the calamity's cost is
    -- not read (the cast is refused without it)
    local cloak = ai.techs{id = CLOAK_TECH}
    if cloak ~= nil and cloak[1] ~= nil and cloak[1].available then
        for _, id in ipairs(ai.units{type = C.capitol}) do
            local u = R.unit(id)
            if u ~= nil then
                local best, bd = nil, nil
                for _, tw in ipairs(towns()) do
                    local px, py = hull_closest(tw, u.x, u.y)
                    local d = d2(px, py, u.x, u.y)
                    if bd == nil or d < bd then
                        best, bd = tw, d
                    end
                end
                if best ~= nil and town_threat(memory, best, false) > CLOAK_THREAT then
                    ai.cast({id}, CLOAK_TECH, u.x, u.y)
                    print(string.format("classic_lua army.cloak capitol=%d", id))
                end
            end
        end
    end
end

-- CounterAttack: a defence group (kind 1, mission 3) for the package's town against its attacker
local function counter_attack(view, memory, pk)
    if pk.player == 0 or unit_allowance(view, memory) <= 0 then
        return false
    end
    local g = create_group(view, memory, 1, 3, pk.player, "counter")
    if g == nil then
        return false
    end
    g.pkg = pk.town
    g.task_town = pk.town
    pk.groups[#pk.groups + 1] = g.id
    return true
end

-- SendBestSubGroup: a free land sub-group (not attacking, in no package) best matching the net threat (else the
-- nearest) goes to the town (mission 3)
local function send_best(view, memory, pk, tw)
    local a = army(memory)
    local inpkg = {}
    for _, key in ipairs(ai.keys(a.packages)) do
        for _, id in ipairs(a.packages[key].groups) do
            inpkg[id] = true
        end
    end
    local _, points = worst_threats(memory, tw)
    local net = 0
    for _, p in ipairs(points) do
        net = p.enemy - p.own   -- (the last point's: the C++ assigns, it does not sum)
    end
    local best, bd = nil, nil
    for _, g in ipairs(G.all(a)) do
        if g.role == "army" and not g.sea and not g.air and g.mission ~= 2 and not inpkg[g.id] and #g.units > 0 and g.phase == "task" then
            local d
            if net > 0 then
                local s = 0
                for _, id in ipairs(g.units) do
                    local u = R.unit(id)
                    if u ~= nil then
                        s = s + (cls(u.type).influence or 0)
                    end
                end
                d = math.abs(net - s)
            else
                d = d2(g.cx or g.x, g.cy or g.y, tw.cx, tw.cy)
            end
            if bd == nil or d < bd then
                best, bd = g, d
            end
        end
    end
    if best == nil then
        return false
    end
    best.mission = 3
    best.pkg = pk.town
    pk.groups[#pk.groups + 1] = best.id
    if not M.dispatch.in_core(memory, tw.cx, tw.cy) or not M.dispatch.covering(memory, best, GUARD_RADIUS) then
        set_place(best, "defend", tw.cx, tw.cy, GUARD_RADIUS, 0)
    end
    print(string.format("classic_lua army.aid id=%d town=%d units=%d", best.id, pk.town, #best.units))
    return true
end

-- AssignSubGroups: a free sub-group (unless counter-attack only), else a counter-attack group
local function assign_subgroups(view, memory, pk, counter_only)
    local tw = defense_site(view, memory, town_by_id(pk.town))
    if tw == nil then return false end
    if not counter_only and send_best(view, memory, pk, tw) then
        return true
    end
    return counter_attack(view, memory, pk)
end

-- SendAid: the town's package (made when there is none: its threat, its attacker or a random enemy)
local function send_aid(view, memory, tw, counter_only)
    local a = army(memory)
    local pk = a.packages[tw.id]
    if pk ~= nil then
        return assign_subgroups(view, memory, pk, counter_only)
    end
    local threat, player = town_threat(memory, tw, false)
    pk = {town = tw.id, threat = threat, player = player or 0, groups = {}, state = "recalled", next_update = 0,
          next_send = 0}
    if pk.player == 0 then
        pk.player = random_enemy() or 0
    end
    local ok = false
    if pk.player ~= 0 then
        ok = assign_subgroups(view, memory, pk, counter_only)
    end
    if ok then
        a.packages[tw.id] = pk
    end
    return ok
end

local function town_guard_delay(memory)
    local b = memory.t.behavior
    if memory.t.deathmatch then
        return T.by_difficulty(memory, b.dm_town_guard_update_easy, b.dm_town_guard_update_medium,
            b.dm_town_guard_update_hard)
    end
    return T.by_difficulty(memory, b.town_guard_update_easy, b.town_guard_update_medium, b.town_guard_update_hard)
end

-- Deploy: the package's groups near the town go to the threat points in turn (a combat task there)
local function deploy(view, memory, pk, tw, threats)
    if #threats == 0 then
        return
    end
    local a = army(memory)
    -- A threat point at the edge of town can lie under an enemy
    -- tower. The guard would continue attacking it after the raiders
    -- left. Try the other posts before leaving a small party in place.
    local covered, cursor = {}, 1
    local function next_post(g)
        local check = view.era >= ERA.copper and not memory.t.deathmatch and #g.units <= 16
            and view.town_x >= 0
        local first = threats[cursor]
        for _ = 1, #threats do
            local p = threats[cursor]
            cursor = cursor % #threats + 1
            if not check or d2(p.x, p.y, view.town_x, view.town_y) <= GUARD_RADIUS^2 then return p end
            if covered[p] == nil then
                covered[p] = G.defended(G.defences_near(p.x, p.y, 30, 1), p.x, p.y)
            end
            if not covered[p] or (p == first and M.has_breach_unit(g)) then return p end
        end
        print(string.format("classic_lua army.guard_hold id=%d units=%d at=%d,%d", g.id, #g.units, first.x, first.y))
    end
    local sent = 0
    for k = #pk.groups, 1, -1 do
        local g = a.groups[pk.groups[k]]
        if g ~= nil and not g.sea and not g.air and #g.units > 0 and g.phase ~= "wait" then
            local gx, gy = g.cx or g.x, g.cy or g.y
            local cx, cy = hull_closest(tw, gx, gy)
            local dist = d2(cx, cy, gx, gy)
            local skip = dist > DEPLOY_RANGE2 and not hull_contains(tw, gx, gy)
            if not skip and dist <= DEPLOY_NEAR2 then
                for _, p in ipairs(threats) do
                    if p.x == cx and p.y == cy then
                        skip = true
                    end
                end
            end
            if not skip and g.combat then
                for _, p in ipairs(threats) do
                    if p.x == g.x and p.y == g.y then
                        skip = true
                    end
                end
            end
            local p = not skip and next_post(g)
            if p then
                g.combat = true
                g.phase = "task"
                set_place(g, "defend", p.x, p.y, GUARD_RADIUS + 6, 0)
                sent = sent + 1
            end
        end
    end
    if sent > 0 then
        print(string.format("classic_lua army.deploy town=%d groups=%d threats=%d", pk.town, sent, #threats))
    end
end

-- Gather: more groups while the worst threats outnumber them (own towns: twice, with a net threat), then Deploy
local function gather(view, memory, pk, tw)
    local threats, points = worst_threats(memory, tw)
    if #threats == 0 then
        return
    end
    local sent = false
    if #pk.groups < #threats then
        if pk.next_send <= view.time then
            assign_subgroups(view, memory, pk, false)
            sent = true
        end
    elseif #pk.groups < #threats * 2 then
        local total = 0
        for _, p in ipairs(points) do
            total = total + p.enemy - p.own
        end
        if total > 0 and pk.next_send <= view.time then
            assign_subgroups(view, memory, pk, false)
            sent = true
        end
    end
    deploy(view, memory, pk, tw, threats)
    if sent then
        pk.next_send = view.time + town_guard_delay(memory)
    end
end

-- Recall: aid groups (mission 3) keep their combat task; the others drop theirs (a new task)
local function recall(view, memory, pk)
    local a = army(memory)
    for _, id in ipairs(pk.groups) do
        local g = a.groups[id]
        if g ~= nil and #g.units > 0 then
            g.combat = false
            if g.mission ~= 3 and g.phase == "task" then
                assign_task(view, memory, g)
            end
        end
    end
end

-- UpdatePackages: each due package (recalled: gathers once the threat passes aid_threat_threshold; gathering:
-- recalls below it, else gathers again); finished packages go
local function update_packages(view, memory)
    local a = army(memory)
    local thr = memory.t.behavior.aid_threat_threshold_k
    for _, key in ipairs(ai.keys(a.packages)) do
        local pk = a.packages[key]
        -- DropDeadSubGroups
        local keep = {}
        for _, id in ipairs(pk.groups) do
            if a.groups[id] ~= nil then
                keep[#keep + 1] = id
            end
        end
        pk.groups = keep
        local tw = town_by_id(pk.town)
        if view.time >= pk.next_update then
            local delay = 35000
            if #pk.groups > 0 then
                if not defense_site(view, memory, tw) then
                    for _, id in ipairs(pk.groups) do
                        local g = a.groups[id]
                        if g ~= nil then
                            g.mission, g.pkg = 1, nil
                        end
                    end
                    pk.groups, pk.next_send, pk.threat = {}, 0, 0
                else
                    pk.threat = town_threat(memory, tw, false)
                    if pk.state == "recalled" then
                        if pk.threat > thr then
                            pk.state = "gathering"
                            gather(view, memory, pk, tw)
                            delay = 20000
                        end
                    else
                        if pk.threat <= thr then
                            pk.state = "recalled"
                            recall(view, memory, pk)
                        else
                            gather(view, memory, pk, tw)
                            delay = 20000
                        end
                    end
                end
            end
            pk.next_update = view.time + delay
        end
        local units = 0
        for _, id in ipairs(pk.groups) do
            units = units + #a.groups[id].units + #(a.groups[id].slots or {})   -- (a waiting group counts its slots)
        end
        local finished = not (pk.threat > thr and #pk.groups > 0)
        if finished and units == 0 and pk.next_send <= view.time then
            for _, id in ipairs(pk.groups) do
                a.groups[id].pkg = nil
            end
            a.packages[key] = nil
        end
    end
end

-- CreateDefendGroup: a defence group (kind 1, mission 1) against a random enemy
local function create_defend_group(view, memory)
    local p = random_enemy()
    if p ~= nil and unit_allowance(view, memory) > 0 then
        create_group(view, memory, 1, 1, p, "defend")
    end
end

-- PlanAid: with units allowed, by the town-guard chance aid to the most threatened own town (counter-attack only;
-- unthreatened: one of the 3 largest), else a defence group; the next in defensive_unit_update
local function plan_aid(view, memory)
    local cp = memory.cp
    local b = memory.t.behavior
    if unit_allowance(view, memory) > 0 then
        if T.random_k() < b.town_guard_percentage_k then
            local tw, threat = threatened_town(memory)
            if tw ~= nil then
                if threat > 0 then
                    send_aid(view, memory, tw, true)
                else
                    local list = {}
                    for _, t in ipairs(towns()) do
                        list[#list + 1] = t
                    end
                    table.sort(list, function(p, q)
                        if p.value ~= q.value then
                            return p.value > q.value
                        end
                        return p.id < q.id
                    end)
                    while #list > 3 do
                        list[#list] = nil
                    end
                    if T.random_k() <= 250 then
                        T.shuffle(list)
                    end
                    send_aid(view, memory, list[1], true)
                end
            end
        else
            create_defend_group(view, memory)
        end
    end
    local delay
    if memory.t.deathmatch then
        delay = T.by_difficulty(memory, b.dm_defensive_unit_update_easy, b.dm_defensive_unit_update_medium,
            b.dm_defensive_unit_update_hard)
    else
        delay = T.by_difficulty(memory, b.defensive_unit_update_easy, b.defensive_unit_update_medium,
            b.defensive_unit_update_hard)
    end
    cp.next_aid = view.time + delay
end

-- EECPDefenseCommander::Update (every 8 s, or the packages' next update): packages, own towns' aid, PlanAid
-- AidAllies (every defence update): the allies in a shuffled order; the first with a threatened town (FindThreatenedTown:
-- the most threatened), else a town of more than 2 buildings without a package, gets a new aid package (AssignSubGroups)
-- while the unit allowance holds; one package an update. (The C++'s threat test passes for every ally: an ally is no
-- enemy.) A human ally's package is sent at once
local function aid_allies(view, memory)
    local a = army(memory)
    local list = {}
    for _, p in ipairs(allies()) do
        list[#list + 1] = p
    end
    T.shuffle(list)
    for _, p in ipairs(list) do
        local tws = ally_towns(p)
        local pick, pt = nil, 0
        for _, tw in ipairs(tws) do
            local t = town_threat(memory, tw, false)
            if t > pt then
                pick, pt = tw, t
            end
        end
        if pick == nil then
            for k = #tws, 1, -1 do
                if tws[k].value > 2 and a.packages[tws[k].id] == nil then
                    pick = tws[k]
                    break
                end
            end
        end
        if pick ~= nil then
            if a.packages[pick.id] == nil and unit_allowance(view, memory) > 0 and send_aid(view, memory, pick, false) then
                local pk = a.packages[pick.id]
                pk.ally = p
                for _, pl in ipairs(ai.players()) do
                    if pl.id == p and pl.human then
                        pk.next_send = 0
                    end
                end
                print(string.format("classic_lua army.aid_ally player=%d town=%d threat=%d groups=%d", p, pick.id, pt,
                    #pk.groups))
            end
            break
        end
    end
end

-- AttackPlayer / DefendPlayer (the attack-players order: a player's call): the player's most valuable unit
-- (ChooseTargetUnit: influence, fixed buildings first; DEVIATION: of its buildings seen or remembered) attacked with
-- every group and a new attack group (AttackUnit on a unit that is no wonder), or defended by every group and a new
-- defence group (DefendUnit); the aid timers halved
local function choose_target_unit(player)
    local best, bv = nil, nil
    local recs = {}
    for _, id in ipairs(ai.seen{player = player, category = "building"}) do
        local u = ai.unit(id)
        if u ~= nil then
            recs[#recs + 1] = u
        end
    end
    for _, m in ipairs(ai.memory{player = player}) do
        if m.building then
            recs[#recs + 1] = m
        end
    end
    for _, u in ipairs(recs) do
        local v = cls(u.type).influence or 0
        if string.sub(u.type, 1, 2) ~= "w_" and (bv == nil or v > bv or (v == bv and u.id < best.id)) then
            best, bv = u, v
        end
    end
    return best
end

-- AttackUnit on a unit that is no wonder: every group at it and a new attack group
local function attack_target(view, memory, player, u)
    local groups = wonder_groups(memory)
    for _, g in ipairs(groups) do
        g.wonder_id, g.wonder_defend = nil, nil
        g.mission, g.enemy = 2, player
        set_place(g, "attack", u.x, u.y, 0, player)
    end
    create_group(view, memory, 0, 2, player, "retaliate")
    return #groups
end

local function answer_call(view, memory, player, defend)
    if not defend and not M.dispatch.offense_ready(memory, "ally") then return end
    local a = army(memory)
    local u = choose_target_unit(player)
    if u == nil then
        return
    end
    local groups = wonder_groups(memory)
    for _, g in ipairs(groups) do
        g.wonder_id, g.wonder_defend = nil, nil
        if defend then
            g.mission = 1
            set_place(g, "defend", u.x, u.y, GUARD_RADIUS, 0)
        else
            g.mission, g.enemy = 2, player
            set_place(g, "attack", u.x, u.y, 0, player)
        end
    end
    if defend then
        create_group(view, memory, 1, 1, random_enemy(), "call")
    else
        create_group(view, memory, 0, 2, player, "call")
    end
    for _, pk in pairs(a.packages) do
        pk.next_send = (pk.next_send or 0) // 2
    end
    memory.cp.next_aid = (memory.cp.next_aid or 0) // 2
    print(string.format("classic_lua army.call %s player=%d at=%d,%d groups=%d", defend and "defend" or "attack",
        player, u.x, u.y, #groups))
end

-- BuildUp (a deathmatch's start, three times): a random class of the screen (a land defence unit the player can make
-- now, not obsolete; no mine, priest, medic, converter or citizen; no special, field weapon, anti-air, artillery, siege,
-- anti-submarine helicopter or Mech Zeus kind; only while the difficulty's min_military_buildings_*_dm is set), as
-- many as the unit allowance up to 20, in a defence group (kind 5) of that class alone
local BUILDUP_SKIP = {[KIND_SPECIAL] = true, [0xa] = true, [KIND_ANTI_AIR] = true, [KIND_ARTILLERY] = true,
                      [KIND_SIEGE] = true, [KIND_ANTI_SUB_HELICOPTER] = true, [KIND_MECH_ZEUS] = true}

local function build_up(view, memory)
    local b = memory.t.behavior
    if (T.by_difficulty(memory, b.min_military_buildings_easy_dm, b.min_military_buildings_medium_dm,
            b.min_military_buildings_hard_dm) or 0) == 0 then
        return
    end
    local list = {}
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k = cls(c.type)
            local t = U.class_tech(view, c.type)
            if k.category == "soldier" and domain_of(k) == "land" and k.defense_unit and (k.speed or 0) > 0
                    and (k.epoch or 0) <= view.epoch and t ~= nil and not t.obsolete and not k.mine
                    and not k.medic and not k.converts and not BUILDUP_SKIP[k.ai_kind or 0] then
                list[#list + 1] = c.type
            end
        end
    end
    table.sort(list)
    if #list == 0 then
        return
    end
    local class = list[ai.random(1, #list)]
    local n = math.min(unit_allowance(view, memory), 20)
    if n <= 0 then
        return
    end
    local slots = {}
    for k = 1, n do
        slots[k] = class
    end
    create_group(view, memory, 5, 1, random_enemy(), "buildup", nil, nil,
        {count = n, held = {}, slots = slots, strength = 0, sea_k = 0})
end

-- EpochReached (the Atomic Age - WW1 reached in a game started before it): a defence group (kind 1: the specials,
-- the counters, the favourites) against a random enemy, and on a map of 250 water tiles or more, with the cruiser
-- available, a group of 1-4 cruisers
function M.epoch_reached(view, memory)
    local t = memory.t
    if view.era ~= ERA.atomic_ww1 or (t.era_start or 0) >= ERA.atomic_ww1 then
        return
    end
    local enemy = random_enemy()
    if enemy == nil then
        return
    end
    create_group(view, memory, 1, 1, enemy, "ww1")
    local ct = U.class_tech(view, "s10_cruiser")
    if (t.water_tiles or 0) >= 250 and ct ~= nil and ct.available then
        local n = ai.random(1, 4)
        local slots = {}
        for k = 1, n do
            slots[k] = "s10_cruiser"
        end
        create_group(view, memory, 1, 1, enemy, "ww1", nil, nil,
            {count = n, held = {}, slots = slots, strength = 0, sea_k = 1000})
    end
end

-- CombatManager::Attack (an ally's flare, the cover of a landing): the attack groups' units against the difficulty's
-- share of the unit limit (Easy all, Medium 75%, Hard 50%); while under it, the nearest groups of the wanted kinds
-- (land, air, sea, space) up to the first that is not attacking already are sent at the tile; else the nearest
-- attacking group with no active task or within ~17 tiles; none sent and the share not reached: a new attack group
-- (when allowed). Fleets cover the water beside a landing. The space map's transport rule is not ported.
function M.attack_at(view, memory, x, y, opts)
    if opts.why ~= "cover" and not M.dispatch.offense_ready(memory, "location") then return end
    local a = army(memory)
    local needed = unit_limit(view, memory)
    needed = (needed * T.by_difficulty(memory, 1000, 750, 500) + 999) // 1000
    local attacking = {}
    local units = 0
    local ok = true
    for _, g in ipairs(G.all(a)) do
        if g.role == "army" and g.phase == "task" and g.task == "attack" and #g.units > 0 then
            attacking[#attacking + 1] = g
            if ok then
                units = units + #g.units
                ok = units < needed
            end
        end
    end
    local function destination(g)
        if g.sea and opts.water_x ~= nil then return opts.water_x, opts.water_y end
        return x, y
    end
    local function kind_ok(g)
        if g.sea and not fleet_can_reach(g, destination(g)) then return false end
        if g.space or g.spaceship then
            return opts.space
        elseif g.air then
            return opts.air
        elseif g.sea then
            return opts.sea
        end
        return opts.land
    end
    local function by_distance(list)
        table.sort(list, function(p, q)
            local dp = d2(p.cx or p.x, p.cy or p.y, x, y)
            local dq = d2(q.cx or q.x, q.cy or q.y, x, y)
            if dp ~= dq then
                return dp < dq
            end
            return p.id < q.id
        end)
        return list
    end
    local selected = {}
    if ok then
        local cands = {}
        for _, g in ipairs(G.all(a)) do
            if g.role == "army" and g.phase == "task" and #g.units > 0 and kind_ok(g) then
                cands[#cands + 1] = g
            end
        end
        for _, g in ipairs(by_distance(cands)) do
            selected[#selected + 1] = g
            if g.task ~= "attack" then
                break
            end
        end
    else
        for _, g in ipairs(by_distance(attacking)) do
            if kind_ok(g) and (g.x < 0 or d2(g.cx or g.x, g.cy or g.y, x, y) <= 300) then
                selected[#selected + 1] = g
                break
            end
        end
    end
    local enemy = random_enemy() or 0
    for _, g in ipairs(selected) do
        g.wonder_id, g.wonder_defend = nil, nil
        g.mission, g.enemy = 2, enemy
        if g.air then
            g.goto_x, g.goto_y = x, y
            g.cover_landing = opts.why == "cover"
            assign_air_task(view, memory, g)
            g.cover_landing = nil
        else
            local tx, ty = destination(g)
            set_place(g, "attack", tx, ty, 0, enemy)
        end
    end
    if #selected == 0 and ok and opts.allow_new then
        local g = create_group(view, memory, 0, 2, enemy, "location")
        if g ~= nil then
            g.goto_x, g.goto_y = x, y
        end
    end
    print(string.format("classic_lua army.attack_at %s at=%d,%d sent=%d units=%d/%d", opts.why or "", x, y, #selected,
        units, needed))
end

-- CheckRaids: when the town is almost lost the original orders every
-- citizen toward an enemy building. Keep the workforce available to
-- rebuild. A military counterattack still needs a safe home front.
local function check_raids(view, memory)
    local a = army(memory)
    local b = memory.t.behavior
    if a.next_raid_check == nil then
        a.next_raid_check = (b.initial_attack_delay_max or 0) * 60000
    end
    if not memory.cp.attack_started or view.time < a.next_raid_check then
        return
    end
    a.next_raid_check = view.time + 80000
    local n = 0
    for _, id in ipairs(ai.units{category = "building"}) do
        local u = R.unit(id)
        if u ~= nil and not u.type:find("^b_wall") and u.type ~= C.farm and u.type ~= C.robotic_farm then
            n = n + 1
        end
    end
    local bm = require("classic_lua.build").state(memory)
    for _, list in pairs(bm.q) do
        for _, req in ipairs(list) do
            if not req.class:find("^b_wall") then
                n = n + 1
            end
        end
    end
    if n >= (b.bonzai_attack_level or 0) or not M.dispatch.offense_ready(memory, "retaliate") then
        return
    end
    local enemy = random_enemy()
    if enemy == nil or enemy == 0 then
        return
    end
    local u = choose_target_unit(enemy)
    if u ~= nil then
        attack_target(view, memory, enemy, u)
        print(string.format("classic_lua army.retaliate player=%d at=%d,%d buildings=%d citizens=0",
            enemy, u.x, u.y, n))
    end
    a.next_raid_check = view.time + 300000
end

function M.support_towns(view, memory)
    local a = army(memory)
    update_packages(view, memory)
    -- AidOwnTowns
    local list = towns()
    for k = #list, 1, -1 do
        if a.packages[list[k].id] == nil then
            send_aid(view, memory, list[k], false)
        end
    end
end

function M.attack_player(view, memory, target, reserve)
    local formed = create_group(view, memory, 0, 2, target, "attack", nil, nil, nil, reserve)
    icbm_at_player(memory, target)
    return formed
end

-- NoteThreat: the own citizens lost per 9-tile region (where they were last hit); past 20 the nearest army group
-- not attacking goes there (CombatManager::Attack on the own tile)
local function note_deaths(view, memory, events)
    local a = army(memory)
    for _, e in ipairs(events) do
        if e.kind == "attacked" then
            local u = ai.unit(e.unit)
            if u ~= nil and u.category == "citizen" then
                a.hits[e.unit] = {x = u.x, y = u.y, t = view.time}
            end
            local by = e.attacker ~= nil and ai.unit(e.attacker) or nil
            if by ~= nil and by.player ~= nil and by.player ~= memory.me then
                a.damage[by.player] = (a.damage[by.player] or 0) + (e.damage or 0)
                -- Remember a fight near a completed granary. A tower can
                -- cover a later raid once the builders have a safe route.
                -- Standalone battles use this event handler without a town or economy.
                if u and memory.t and view.era and view.era >= ERA.copper and (e.damage or 0) > 0
                    and by.player > 0 and not (memory.allies and memory.allies[by.player])
                    and not (memory.t.deathmatch or memory.t.island or memory.t.planets) then
                    for _, id in ipairs(R.of_type(C.granary)) do
                        local granary = R.unit(id)
                        if granary and granary.built and d2(u.x, u.y, granary.x, granary.y) <= GUARD_RADIUS^2 then
                            a.field_alarm = a.field_alarm or {}
                            a.field_alarm[id] = view.time + 15 * 60000
                        end
                    end
                end
                if u and by.armed and (TAC.SIEGE[u.type] or by.category == "building") then
                    view.guard_hits = view.guard_hits or {}
                    view.guard_hits[e.unit] = e.attacker
                end
            end
        elseif e.kind == "died" then
            local h = a.hits[e.unit]
            if h ~= nil then
                a.hits[e.unit] = nil
                local key = (h.x // REGION) * 1000 + h.y // REGION
                a.deaths[key] = (a.deaths[key] or 0) + 1
                if a.deaths[key] > CITIZEN_DEATHS then
                    a.deaths[key] = nil
                    local best, bd = nil, nil
                    for _, g in ipairs(G.all(a)) do
                        if g.role == "army" and not g.sea and not g.air and g.mission ~= 2 and #g.units > 0 and g.phase == "task" then
                            local d = d2(g.cx or g.x, g.cy or g.y, h.x, h.y)
                            if bd == nil or d < bd then
                                best, bd = g, d
                            end
                        end
                    end
                    if best ~= nil then
                        set_place(best, "attack", h.x, h.y, 0, 0)
                        best.task_check = view.time + 60000
                        print(string.format("classic_lua army.respond id=%d at=%d,%d", best.id, h.x, h.y))
                    end
                end
            end
        end
    end
    -- old hits go
    if view.time % 60000 < 1000 then
        if a.field_alarm then
            for _, id in ipairs(ai.keys(a.field_alarm)) do
                if view.time >= a.field_alarm[id] then a.field_alarm[id] = nil end
            end
        end
        for _, id in ipairs(ai.keys(a.hits)) do
            if view.time - a.hits[id].t > 60000 then
                a.hits[id] = nil
            end
        end
    end
end

-- Towns are keyed by their lowest building ID. Upgrading that building
-- can leave the same post under another key (often a different building).
-- Follow the replacement through the actual cluster, never a nearby town.
function M.repost(memory, old, new)
    local a = memory.army
    local pk = a and a.packages and a.packages[old]
    if not pk or not new then return end
    local u = ai.unit(new)
    if not u then return end
    local ids = ai.units{category = "building"}
    local _, tw = cluster_towns(ids, ai.get(ids, {"x", "y", "type"}), u.id)
    if not tw or tw.id == old then return end
    local target = a.packages[tw.id]
    a.packages[old] = nil
    if not target then
        pk.town = tw.id
        a.packages[tw.id] = pk
    end
    for _, id in ipairs(pk.groups) do
        if target then target.groups[#target.groups + 1] = id end
        local g = a.groups[id]
        if g and g.pkg == old then
            g.pkg = tw.id
            if g.task_town == old then g.task_town = tw.id end
        end
    end
    print(string.format("classic_lua army.repost old=%d new=%d town=%d groups=%d", old, u.id, tw.id, #pk.groups))
end

function M.on_events(view, memory, events)
    note_deaths(view, memory, events)
    for _, e in ipairs(events) do
        if e.kind == "swapped" then
            M.repost(memory, e.unit, e.new)
        elseif e.kind == "flare" then
            -- FlareReceived: an ally's flare, CombatManager::Attack at its tile with every kind and a new group
            M.attack_at(view, memory, e.x, e.y, {land = true, air = true, sea = true, space = true, allow_new = true,
                                                 why = "flare"})
        elseif e.kind == "attack_player" then
            answer_call(view, memory, e.player, false)
        elseif e.kind == "defend_player" then
            answer_call(view, memory, e.player, true)
        end
    end
end

-- lib.tactics POOL: every 5 s the land soldiers the engine holds on the town's land (no explorer: explore.lua
-- takes its own) go into the pool group, a defence at the town over the claim range; the group is made again when
-- it died out
local POOL_MS, POOL_MAX = 5000, 40   -- (at most POOL_MAX in the pool: a 100-unit defence group's targeting passed the
                                     -- step's instruction budget; the rest stay the engine's)
local function pool_step(view, memory)
    local a = army(memory)
    if not TAC.opts.pool or view.town_x < 0 or view.time - (a.pool_t or 0) < POOL_MS then
        return
    end
    a.pool_t = view.time
    local free = G.free_soldiers(view.town_x, view.town_y, 40)
    local land = ai.tile(view.town_x, view.town_y)
    land = land and land.continent or 0
    local take = {}
    if #free > 0 then
        local cols = ai.get(free, {"x", "y"})
        for k, id in ipairs(free) do
            local t = cols.x[k] ~= nil and ai.tile(cols.x[k], cols.y[k]) or nil
            if t ~= nil and (land == 0 or t.continent == land) then
                take[#take + 1] = id
            end
        end
    end
    local g = G.role(a, "pool")
    local r = math.max(view.claim_range or 0, GUARD_RADIUS)
    if g == nil and #take > 0 then
        while #take > POOL_MAX do
            take[#take] = nil
        end
        g = G.create(a, {task = "defend", role = "pool", x = view.town_x, y = view.town_y, radius = r, target = 0})
        g.mission = 1
    end
    if g ~= nil then
        g.x, g.y, g.radius = view.town_x, view.town_y, r
        local room = POOL_MAX - #g.units
        while #take > math.max(room, 0) do
            take[#take] = nil
        end
        if #take > 0 then
            G.add(a, g, take)
        end
    end
end

-- New (AI_RESEARCH 8.93): the raids. With the C++ attack commander gone (AI_RESEARCH 8.90) the pool's soldiers stayed
-- home, and the enemy's economy lost the raids the commander's continent groups made of the classic's free soldiers.
-- A raid is a lib.groups raid (the enemy's gatherers and fishing boats away from its known towers, soldiers only
-- near, home when the seen soldiers and towers there are 1.5 times its strength) made of the pool's soldiers: from
-- the Stone Age and RAID.start, when the pool holds RAID.min, all but RAID.keep of them (RAID.max at most) go at the
-- nearest enemy with a known town on its land, at its gather spots as last seen (lib.groups note_spots). Without
-- a known town, a threatened mine can prompt one raid on the tower owner's exposed gather spot. A raid ends
-- after escaping, running out of places, losing two thirds of the party or reaching RAID.out_ms. The survivors go
-- back to the engine and the pool takes them in again. The next raid after RAID.gap_ms. Unit-level commands only
-- (lib.groups: ai.move, ai.attack).
M.RAID = {start = 20 * 60000, min = 16, max = 40, keep = 2, gap_ms = 60000, out_ms = 420000, check_ms = 5000,
          task = "raid"}

local RAID_ROUTE_AVOID = 8   -- (lib.raid's)
local SPOTS_MS = 2000   -- the gather spots noted every 2 s (one ai.seen over the enemies' citizens and boats)

local function raid_target(view, memory, a, eligible)
    local best, bd
    for _, e in ipairs(view.enemies or {}) do
        -- (on its land only: the raid walks)
        if e.town_x ~= nil and e.town_x >= 0 and ai.reach(view.town_x, view.town_y, e.town_x, e.town_y)
                and (not eligible or eligible(e.town_x, e.town_y)
                    or G.raid_place(view, a, e.player, -1, -1, {view.town_x, view.town_y}, eligible)) then
            local d = d2(e.town_x, e.town_y, view.town_x, view.town_y)
            if bd == nil or d < bd or (d == bd and e.player < best.player) then
                best, bd = e, d
            end
        end
    end
    if best then return best end
    -- A worker can discover a hostile tower before anyone sees the town.
    -- Allow one raid on that player's exposed gatherers per mine warning.
    for _, t in ipairs(memory.worker_towers or {}) do
        if not t.answered and view.time < (t.mine_until or 0) then
            for _, e in ipairs(view.enemies or {}) do
                if e.player == t.player and G.raid_place(view, a, e.player, -1, -1, {view.town_x, view.town_y}, eligible) then
                    return e, t
                end
            end
        end
    end
end

-- Roster chunks keep the combat log within the print limit. The
-- corresponding swap records follow soldiers through class upgrades.
local function log_members(g, epoch, label)
    for k = 1, #g.units, 20 do
        print(string.format("classic_lua %s.sent id=%d n=%d phase=%d members=%s",
            label, g.id, #g.units, epoch, table.concat(g.units, ",", k, math.min(k + 19, #g.units))))
    end
end

function M.observe_spots(view, a)
    if view.time - (a.spots_t or 0) >= SPOTS_MS then
        a.spots_t = view.time
        G.note_spots(a)
    end
end

M.raid_target = raid_target
M.muster = muster

-- A raid with no next destination normally hands its soldiers back
-- to the pool. Inside tower range, keep command until they get clear.
-- A working battery or an opening it just made can still be used.
local function exposed_party(view, g)
    if g.task ~= M.RAID.task or g.state ~= "arrived" or #g.units == 0
            or view.era < ERA.copper or not g.cx or not g.home_x or g.home_x < 0
            or d2(g.cx, g.cy, g.home_x, g.home_y) <= G.LEG^2
            or SIEGE.raid_goal(g, view.time) then return false end
    if #ai.seen{enemy=true, category="building", armed=true, near={g.cx,g.cy,G.ENGAGE}, limit=1} == 0 then
        return false
    end
    local types = ai.get(g.units, {"type"}).type
    for i = 1, #g.units do
        if TAC.SIEGE[types[i]] then return false end
    end
    return true
end

function M.follow_raid(view, memory, g)
    local a, o = memory.army, M.RAID
    -- Start the raid cooldown once, even if the alert clears early.
    if g.respond_until and g.task == "defend" and #g.units > 0 then
        g.escape_t = g.escape_t or view.time
        if view.time < g.respond_until and M.dispatch.home_under_attack(memory) then return end
    end
    if g.task == o.task and M.made_peace(view, g.target) then
        print(string.format("classic_lua army.raid back why=peace id=%d enemy=%d", g.id, g.target))
        G.retreat(view, a, g, g.home_x, g.home_y)
    elseif exposed_party(view, g) then
        print(string.format("classic_lua raid.withdraw id=%d n=%d at=%d,%d home=%d,%d why=tower",
            g.id, #g.units, g.cx, g.cy, g.home_x, g.home_y))
        G.retreat(view, a, g, g.home_x, g.home_y)
    end
    -- Fleeing changes the task immediately. Give the forced move a
    -- full leg to clear the fight before returning control to the pool.
    if g.task == "retreat" and #g.units > 0 then
        if not g.escape_t then
            g.escape_t = view.time
            print(string.format("classic_lua army.raid escape id=%d units=%d", g.id, #g.units))
        end
        local elapsed = view.time - g.escape_t
        if elapsed < G.MOVE_MS then return end
        -- A routed retreat only orders the next waypoint. While still
        -- in contact far from the rally, give the engine the destination
        -- and keep command until the group has broken contact. Release
        -- a trapped group after two more raid intervals.
        local far = elapsed >= o.gap_ms and elapsed < 3 * o.gap_ms
            and g.cx and g.x and g.x >= 0 and d2(g.cx, g.cy, g.x, g.y) > G.LEG^2
        if (elapsed < o.gap_ms or far) and g.cx and
                #ai.seen{enemy=true, armed=true, near={g.cx,g.cy,G.ENGAGE}, limit=1} > 0 then
            if far and (not g.direct_home_t or g.direct_home_t > view.time) then
                g.direct_home_t, g.way_t = view.time, 0
                print(string.format("classic_lua raid.hold id=%d n=%d at=%d,%d", g.id, #g.units, g.cx, g.cy))
                log_members(g, view.epoch or view.era or 0, "cover")
            end
            return
        end
    end
    local alive = #g.units
    local elapsed = view.time - (g.raid_sent or 0)
    local fort = elapsed >= o.out_ms and elapsed < o.out_ms + 120000 and SIEGE.raid_goal(g, view.time)
    local over = g.task ~= o.task or g.state == "arrived" or alive * 3 < (g.raid_n or 0)
        or (elapsed >= o.out_ms and not fort)
    if not over and fort and not g.extra_fire then
        g.extra_fire = true
        print(string.format("classic_lua fort.extend group=%d target=%d at=%d,%d", g.id, fort.id or 0, fort.x, fort.y))
    end
    if over then
        -- "back" is the number handed off, even far from home.
        -- Log the actual roster before another group takes over.
        if alive > 0 then
            local tx, ty = g.home_x, g.home_y
            if g.task == "retreat" then tx, ty = g.x, g.y end
            for k = 1, alive, 20 do
                print(string.format("classic_lua party.release id=%d n=%d x=%d y=%d tx=%d ty=%d members=%s",
                    g.id, alive, g.cx or -1, g.cy or -1, tx or -1, ty or -1,
                    table.concat(g.units, ",", k, math.min(k + 19, alive))))
            end
        end
        print(string.format("classic_lua army.raid done ms=%d sent=%d back=%d why=%s task=%s", view.time - (g.raid_sent or 0),
            g.raid_n or 0, alive, g.respond_until and "defended" or g.task ~= o.task and "fled" or (g.state == "arrived" and "nowhere"
            or (alive * 3 < (g.raid_n or 0) and "spent" or "time")), g.task))
        G.disband(a, g, g.respond_until ~= nil or (g.escape_t ~= nil and g.task == "retreat"))
        return true
    end
end

function M.send_raid(view, memory, pool, ids, e, warning, x, y)
    local a, o = memory.army, M.RAID
    local g = G.create(a, {task = o.task, role = "raid", target = e.player, x = x or -1, y = y or -1, home_x = view.town_x,
                     home_y = view.town_y})
    G.add(a, g, ids)
    -- A land raid has no transports. Use the same reachability
    -- check as a party that has already landed on an island.
    if view.era >= ERA.copper then g.same_land = true end
    if x then
        g.same_land = true
        print(string.format("classic_lua spear.party n=%d x=%d y=%d", #g.units, x, y))
    end
    g.route, g.route_avoid = true, RAID_ROUTE_AVOID   -- (lib.groups: the legs by ai.route round the known towers)
    g.raid_n, g.raid_sent = #g.units, view.time
    -- Stone raids need the accepted roster too. A count of departures
    -- cannot distinguish kills by the party from fights back home.
    log_members(g, view.epoch, "party")
    if warning then
        warning.answered, g.same_land = true, true
        print(string.format("classic_lua army.raid response id=%d tower=%d,%d", g.id, warning.x, warning.y))
    end
    local classes, guns = ai.get(g.units, {"type"}).type, 0
    for i = 1, #g.units do
        if TAC.SIEGE[classes[i]] then guns = guns + 1 end
    end
    print(string.format("classic_lua army.raid sent=%d enemy=%d town=%d,%d pool=%d guns=%d", g.raid_n, e.player,
        e.town_x or -1, e.town_y or -1, #pool.units, guns))
    return g.raid_n
end

-- New (AI_RESEARCH 8.94): the push. The raids kill gatherers but never take a town, and close games ran to the time
-- cap with the classic's army standing at home. When it is clearly ahead, the home soldiers go at the nearest enemy
-- town on its land as a lib.groups push: soldiers near first, then towers, citizens near, the town centre, the other
-- buildings, but nothing that a known tower other than itself covers (g.cover_max: the town is taken from its edges;
-- Age of AI's paleolithic towers killed most of a push that chased its soldiers into them).
-- - Ahead (looked at every PUSH.check_ms from the Stone Age and PUSH.start, no push out): at least PUSH.min soldiers at
--   home (the pool, free soldiers and land groups at home outside combat). Strategy compares strength (hp x
--   attack) at its chosen margin to the known enemy army (the memory's soldiers, or the strength last seen
--   at once, the larger) plus its known towers within PUSH.town_r of the place (hit points x attack / PUSH.tower_k);
--   not an epoch behind it, and at least as many citizens as the most it was seen with at once (fogged: what the
--   player saw, a lower bound). The place: the enemy's town as last seen, else its nearest known building (many
--   towns were never seen until late).
-- - It goes with all but PUSH.keep_pct (PUSH.keep_min at least) of them, PUSH.max at most. No raid starts while it is
--   out or about to go.
-- - Judged every PUSH.judge_ms: home (lib.groups retreat: a forced move; disbanded there, the next push no sooner than
--   PUSH.gap_ms) when the armed enemies it sees within PUSH.judge_r tiles (soldiers hp x attack, towers / tower_k) are
--   above PUSH.back_pct percent of its strength twice running, when it lost PUSH.trend_pct of its strength in the
--   last trend_n looks with that enemy at half its strength or more, when it is under PUSH.bleed_pct of what it left
--   with, or after PUSH.out_ms. At an empty destination the pool takes them home. An intact party may first
--   search in pairs for the last opponent for up to PUSH.search_ms if home is quiet and it has no other leads.
-- Unit-level commands only (lib.groups: ai.move, ai.attack); the memory and the seen units only (no fog deviation).
M.PUSH = {start = 30 * 60000, check_ms = 10000, min = 20, max = 48, ratio = 200, keep_pct = 20, keep_min = 4,
          tower_k = 4, town_r = 30, gap_ms = 180000, out_ms = 900000, search_ms = 150000, judge_ms = 4000, judge_r = 12, back_pct = 150,
          trend_n = 5, trend_pct = 20, bleed_pct = 60, cover_max = 0}

-- hit points x attack of seen or remembered records (towers / tower_k); ids: seen units, recs: memory records
local function foe_strength(recs, tower_k)
    local s = 0
    for _, m in ipairs(recs) do
        -- The class has our upgrades. A visible enemy has its own.
        local atk = m.attack
        if atk == nil then
            local c = ai.class(m.type)
            atk = c and c.attack or 0
        end
        if atk > 0 then
            local v = (m.hp or 0) * atk
            if m.category == "building" or m.building then
                v = v // tower_k
            end
            s = s + v
        end
    end
    return s
end

-- the soldiers at home a push may take: the pool's, the free ones, those of the land army groups at home that are
-- not attacking, fighting or crossing (ids, strength)
local function push_candidates(view, a)
    local o = M.PUSH
    local ids, seen = {}, {}
    local function add(id)
        if not seen[id] then
            seen[id] = true
            ids[#ids + 1] = id
        end
    end
    local function include(g)
        for _, id in ipairs(g.units) do add(id) end
    end
    local pool = G.role(a, "pool")
    if pool then include(pool) end
    for _, id in ipairs(G.free_soldiers(view.town_x, view.town_y, 40)) do
        add(id)
    end
    for _, g in ipairs(G.all(a)) do
        if g.role == "army" and not g.sea and not g.air and g.mission ~= 2 and g.phase == "task" and g.crossing == nil
                and g.state ~= "fighting" and g.cx ~= nil and d2(g.cx, g.cy, view.town_x, view.town_y) <= 40 * 40 then
            include(g)
        end
    end
    local out, strength, classes = {}, {}, {}
    if #ids == 0 then return out, strength, classes end
    local land = ai.tile(view.town_x, view.town_y)
    land = land and land.continent or 0
    -- A visible convert can still have HP and attack. Two old handles
    -- can also refer to one upgraded soldier. Reading the roster must
    -- leave the original groups untouched until strategy commits.
    local me, counted, upgrades = ai.me(), {}, nil
    local cols = ai.get(ids, {"id", "player", "hp", "attack", "x", "y", "inside", "type"})
    for k, old in ipairs(ids) do
        local id = cols.id[k]
        if id and cols.player[k] == me and id ~= old then
            upgrades = upgrades or {}
            upgrades[old] = id
        end
        if id and cols.player[k] == me and not counted[id] and cols.hp[k] ~= nil
                and cols.inside[k] == nil and #out < o.max * 2 then
            counted[id] = true
            local t = ai.tile(cols.x[k], cols.y[k])
            if t ~= nil and (land == 0 or t.continent == land) then
                out[#out + 1] = id
                -- The first n are the ones send_push will take. The
                -- player can price any such column without the guard.
                strength[#out] = (strength[#out-1] or 0) + cols.hp[k] * (cols.attack[k] or 0)
                classes[#out] = cols.type[k]
            end
        end
    end
    return out, strength, classes, upgrades
end

-- the push's enemy and place: the nearest enemy whose town (as last seen) is on the own land; one whose town was never
-- seen counts by its nearest known building on the own land (walls left out) - the classic scouts little, and many
-- towns stayed unknown until late (the raids wait for the town). nil: none
local function push_target(view, memory, a)
    local best, bx, by, bd
    for _, e in ipairs(view.enemies or {}) do
        local x, y = nil, nil
        if e.town_x ~= nil and e.town_x >= 0 then
            if ai.reach(view.town_x, view.town_y, e.town_x, e.town_y) then
                x, y = e.town_x, e.town_y
            end
        else
            for _, m in ipairs(ai.memory{player = e.player, buildings = true, near = {view.town_x, view.town_y, 1000},
                                         limit = 8}) do
                local t = string.sub(m.type, 1, 7)
                if t ~= "b_wall_" and t ~= "b_gate_" and M.dispatch.objective_ready(memory, m.x, m.y)
                        and ai.reach(view.town_x, view.town_y, m.x, m.y) then
                    x, y = m.x, m.y
                    break
                end
            end
        end
        if x ~= nil and M.dispatch.objective_ready(memory, x, y) then
            local d = d2(x, y, view.town_x, view.town_y)
            if bd == nil or d < bd or (d == bd and e.player < best.player) then
                best, bx, by, bd = e, x, y, d
            end
        end
    end
    return best, bx, by
end

-- The last enemy is still in play, but the town is empty. Follow
-- a single visible, armed target or search explored land in pairs.
local function spread_out(view, a, g)
    if view.era < ERA.bronze or view.threat_strength ~= 0 or #g.units < M.PUSH.min
            or #g.units ~= g.push_n or (g.target or 0) <= 0 or G.over_share(700) then return false end
    local last
    for _, p in ipairs(ai.players()) do
        if p.enemy and p.alive and not p.me then
            if last then return false end
            last = p.id
        end
    end
    if last ~= g.target then return false end
    local known = ai.memory{player = last, limit = 2}
    if #known > 1 then return false end
    local seen = ai.seen{player = last, limit = 2}
    if #known > 0 or #seen > 0 then
        -- Keep the party together. Even a ship can be exposed in
        -- the shallows. Never chase a remembered position in fog.
        if #known ~= 1 or #seen ~= 1 or known[1].building or known[1].id ~= seen[1] then return false end
        local u = ai.unit(seen[1])
        if not u or u.player ~= last or u.inside or (u.attack or 0) <= 0 then return false end
        if not ai.reach(view.town_x, view.town_y, u.x, u.y) then return false end
        local result = ai.attack(g.units, u.id)
        print(string.format("classic_lua sweep.focus id=%d enemy=%d unit=%d class=%s at=%d,%d result=%s",
            g.id, g.target, u.id, u.type, u.x, u.y, result))
        if result ~= "ok" then return false end
        g.manual, g.search_target = true, u.id
        g.search_end = view.time + M.PUSH.search_ms
        return true
    end
    -- No more than 20 rows and 20 columns, even on a large map.
    local m = ai.map()
    local step = math.max(8, (math.max(m.width, m.height) + 19) // 20)
    local sites = {}
    for y = step // 2, m.height - 1, step do
        for x = step // 2, m.width - 1, step do
            local tile = ai.tile(x, y)
            if tile and tile.explored and not tile.visible and ai.reach(view.town_x, view.town_y, x, y) then
                sites[#sites + 1] = {x = x, y = y}
            end
        end
    end
    if #sites == 0 then return false end
    -- Rotate through the list if there are more places than pairs.
    local first, count = a.search_start or 0, 0
    for i = 1, #g.units - 1, 2 do
        local k = 1 + (first + (i - 1) // 2) % #sites
        local s = sites[k]
        local code = ai.move({g.units[i], g.units[i + 1]}, s.x, s.y)
        if code == "ok" then count = count + 1 end
    end
    if count == 0 then return false end
    a.search_start = (first + count) % #sites
    g.manual = true
    g.search_end = view.time + M.PUSH.search_ms
    print(string.format("classic_lua sweep.start id=%d enemy=%d sites=%d pairs=%d", g.id, g.target, #sites, count))
    return true
end

-- A remembered soldier can still be visible. Use its actual attack
-- when the current record is for that same opponent and unit type.
local function seen_weapons(units, player)
    if #units == 0 then return end
    local ids = {}
    for i, m in ipairs(units) do ids[i] = m.id end
    local fields = ai.get(ids, {"player", "type", "attack"})
    for i, m in ipairs(units) do
        if fields.player[i] == player and fields.type[i] == m.type then m.attack = fields.attack[i] end
    end
end

function M.release_push(view, memory, g, why)
    print(string.format("classic_lua army.push done ms=%d sent=%d back=%d why=%s", view.time - (g.push_sent or 0),
        g.push_n or 0, #g.units, why))
    G.disband(memory.army, g, g.task == "retreat")
end

function M.follow_push(view, memory, g)
    local a, o = memory.army, M.PUSH
    if view.time - (a.push_judge_t or 0) < o.judge_ms then
        return
    end
    a.push_judge_t = view.time
    local why = nil
    local peace = g.task == "push" and M.made_peace(view, g.target)
    if g.task ~= "push" and g.task ~= "retreat" then
        why = "home"
    elseif g.task == "push" and g.state == "arrived" and not peace then
        if g.search_end then
            -- A lone straggler is what the pairs are looking for. A town or
            -- several armed opponents call for a fresh attack as a group.
            local target = g.search_target and ai.unit(g.search_target)
            if view.time < g.search_end and view.threat_strength == 0 and #g.units == g.push_n
                    and (not g.search_target or target and target.player == g.target and not target.inside)
                    and #ai.seen{player = g.target, category = "building", limit = 1} == 0
                    and #ai.seen{player = g.target, armed = true, limit = 3} < 3 then
                return
            end
            print(string.format("classic_lua sweep.end id=%d left=%d threat=%d", g.id, #g.units, view.threat_strength))
        elseif spread_out(view, a, g) then
            return
        end
        why = "nowhere"
    end
    if why then return why end
    if g.task ~= "push" or g.cx == nil then
        return
    end
    local foes = ai.seen{enemy = true, armed = true, near = {g.cx, g.cy, o.judge_r}}
    local recs = {}
    if #foes > 0 then
        local cols = ai.get(foes, {"type", "hp", "category", "attack"})
        for k = 1, #foes do
            if cols.type[k] ~= nil and (cols.category[k] == "soldier" or cols.category[k] == "building"
                    or cols.category[k] == "siege" or cols.category[k] == "hero") then
                local known = view.era >= ERA.copper and not memory.t.deathmatch
                recs[#recs + 1] = {type = cols.type[k], hp = cols.hp[k], category = cols.category[k],
                    attack = known and cols.attack[k] or nil}
            end
        end
    end
    local foe = foe_strength(recs, o.tower_k)
    local own = g.strength or 0
    -- (the strength a few looks ago: the attrition test)
    g.hist = g.hist or {}
    local h = g.hist
    h[#h + 1] = own
    while #h > o.trend_n + 1 do
        table.remove(h, 1)
    end
    if foe > 0 and foe * 100 > own * o.back_pct then
        g.losing = (g.losing or 0) + 1
    else
        g.losing = 0
    end
    local back = nil
    if peace then
        back = "peace"
        g.manual, g.search_end = false, nil
    elseif g.losing >= 2 then
        back = "losing"
    elseif #h > o.trend_n and h[1] > 0 and (h[1] - own) * 100 >= h[1] * o.trend_pct and foe * 2 >= own then
        back = "attrition"
    elseif own * 100 < (g.push_str or 0) * o.bleed_pct then
        back = "bled"
    elseif view.time - (g.push_sent or 0) >= o.out_ms then
        back = "time"
    end
    if back ~= nil then
        print(string.format("classic_lua army.push back why=%s ms=%d sent=%d alive=%d own=%d foe=%d at=%d,%d", back,
            view.time - (g.push_sent or 0), g.push_n or 0, #g.units, own, foe, g.cx, g.cy))
        -- Give a stalled return the rally point after three
        -- minutes. Keep waypoints for normal withdrawals.
        if view.era >= ERA.copper and not memory.t.deathmatch then
            g.direct_home_t = view.time + 3 * 60000
        end
        G.retreat(view, a, g, g.home_x, g.home_y)
    end
end

M.push_target = push_target
M.push_candidates = push_candidates

function M.resistance(view, memory, e, bx, by)
    local o = M.PUSH
    local troops = ai.memory{player = e.player, category = "soldier"}
    if view.era >= ERA.copper and not memory.t.deathmatch then seen_weapons(troops, e.player) end
    local army_foe = foe_strength(troops, o.tower_k)
    army_foe = math.max(army_foe, e.seen_strength or 0)
    local towers = {}
    for _, m in ipairs(ai.memory{player = e.player, buildings = true, near = {bx, by, o.town_r}}) do
        towers[#towers + 1] = {type = m.type, hp = m.hp, building = true}
    end
    local tower_foe = foe_strength(towers, o.tower_k)
    return army_foe, tower_foe
end

-- Keep the original formation's combat log linked across upgrades.
local function update_member(g, k, old, id)
    g.units[k] = id
    g.aims[old] = nil
    if g.role == "army" and g.phase == "task" and not g.sea and not g.air then
        local u = ai.unit(id)
        print(string.format("classic_lua army.swap id=%d old=%d new=%d type=%s",
            g.id, old, id, u and u.type or "-"))
    end
    if g.role == "raid" or g.role == "push" then
        local label = g.role == "raid" and "party" or "push"
        print(string.format("classic_lua %s.swap id=%d old=%d new=%d", label, g.id, old, id))
    end
end

function M.send_push(view, memory, e, bx, by, ids, n, army_foe, tower_foe, upgrades)
    local a, o = memory.army, M.PUSH
    local take = {}
    for k = 1, n do
        take[k] = ids[k]
    end
    if upgrades then
        -- G.add removes exact IDs from their former groups.
        local leaving = {}
        for _, id in ipairs(take) do leaving[id] = true end
        for _, group in ipairs(G.all(a)) do
            for k, old in ipairs(group.units) do
                local id = upgrades[old]
                if id and leaving[id] then update_member(group, k, old, id) end
            end
        end
    end
    local g = G.create(a, {task = "push", role = "push", target = e.player, x = bx, y = by,
                     home_x = view.town_x, home_y = view.town_y})
    G.add(a, g, take)
    take = g.units  -- use the roster accepted by the group for both strength and losses
    g.cover_max = o.cover_max
    g.route, g.route_avoid = true, RAID_ROUTE_AVOID   -- (lib.groups: the legs by ai.route round the known towers)
    local cols = ai.get(take, {"hp", "attack", "type"})
    local str, guns = 0, 0
    for k = 1, #take do
        if TAC.SIEGE[cols.type[k]] then guns = guns + 1 end
        str = str + (cols.hp[k] or 0) * (cols.attack[k] or 0)
    end
    g.push_n, g.push_sent, g.push_str = #take, view.time, str
    a.push_judge_t = view.time
    log_members(g, view.epoch, "push")
    print(string.format("classic_lua army.push sent=%d enemy=%d at=%d,%d town=%s own=%d army=%d towers=%d cit=%d/%d epoch=%d/%d guns=%d",
        #take, e.player, bx, by, tostring(e.town_x >= 0), str, army_foe, tower_foe, view.citizens, a.cit_seen[e.player],
        view.epoch, e.epoch or 0, guns))
    return g.push_n
end

-- explore.lua's draft with lib.tactics POOL: a pool soldier of the class, out of the pool (nil: none)
function M.pool_take(memory, class)
    local set = pool_set(memory)
    if set == nil then
        return nil
    end
    local g = G.role(army(memory), "pool")
    if g == nil then
        return nil
    end
    for _, id in ipairs(g.units) do
        local u = ai.unit(id)
        if u ~= nil and u.type == class and u.inside == nil then
            local keep = {}
            for _, o in ipairs(g.units) do
                if o ~= id then
                    keep[#keep + 1] = o
                end
            end
            g.units = keep
            g.aims[id] = nil
            return id
        end
    end
    return nil
end

-- The engine forwards the old IDs of upgraded soldiers for ten
-- minutes. Refresh the group's own list while both IDs still work.
-- Otherwise a living soldier can stay held after the group loses it.
local function refresh_members(view, memory, a)
    if view.time < (a.next_ids or 0) or G.over_share(700) then return end
    a.next_ids = view.time + 30000
    for _, g in ipairs(G.all(a)) do
        if #g.units > 0 then
            local cols = ai.get(g.units, {"id", "player"})
            for k, old in ipairs(g.units) do
                local id = cols.id[k]
                if id and id ~= old and cols.player[k] == memory.me then
                    update_member(g, k, old, id)
                end
            end
        end
    end
end

-- A hospital visit ends once the guard is fit or after two minutes.
-- A unit can still be called away to fight before it heals.
local function check_visits(now, memory, a)
    local booked = {}
    if not a.ward then return booked end
    for _, id in ipairs(ai.keys(a.ward)) do
        local last = a.ward[id]
        local u, h = ai.unit(id), ai.unit(last.site)
        local why
        if not u or u.player ~= memory.me or (u.hp or 0) <= 0 then
            why = "lost"
        elseif not h or h.player ~= memory.me or (h.hp or 0) <= 0 then
            why = "site"
        else
            if R.d2(u.x, u.y, h.x, h.y) <= 16 then last.near = 1 end
            if u.hp * 10 >= u.hp_max * 9 then
                why = "well"
            elseif now - last.start >= 120000 then
                why = "time"
            end
        end
        if why then
            print(string.format("classic_lua clinic.end id=%d why=%s near=%d ms=%d hp=%d gain=%d",
                id, why, last.near, now - last.start, u and u.hp or 0, u and u.hp and u.hp - last.hp or 0))
            a.ward[id] = nil
        else
            booked[u.id] = true
        end
    end
    return booked
end

-- Let idle guards near a completed hospital recover between fights.
-- They remain available for new orders from their group or the militia.
local function guard_rest(view, memory, a)
    if view.era < ERA.copper or memory.t.deathmatch or view.time ~= a.pool_t
            or G.over_share(700) then return end
    local now = view.time
    local booked = check_visits(now, memory, a)
    local x, y = view.town_x, view.town_y
    if x < 0 or view.threat_strength > 0 or a.push_hold then return end
    local g = G.role(a, "pool")
    if not g or g.task ~= "defend" or g.state ~= "arrived" or #g.units < 3 then return end
    local sites = ai.units{type = C.hospital, built = true, near = {x, y, 12}, limit = 4}
    if #sites == 0 then return end
    local wards = {}
    for _, id in ipairs(sites) do
        local h = ai.unit(id)
        if h and h.player == memory.me and (h.hp or 0) > 0 and not R.danger_at(memory, h.x, h.y)
                and #ai.seen{enemy = true, armed = true, near = {h.x, h.y, 8}, limit = 1} == 0 then
            wards[#wards + 1] = h
        end
    end
    if #wards == 0 then return end
    -- A guard may have upgraded since the group was last refreshed.
    -- Check the active unit ID as well as the one held by the group.
    local col = ai.get(g.units, {"hp", "hp_max", "id"})
    local patient, site, dist
    for i, id in ipairs(g.units) do
        local hp, mx = col.hp[i], col.hp_max[i]
        if hp and mx and hp > 0 and hp * 10 < mx * 9 and not G.committed[id]
                and not G.committed[col.id[i]] and not booked[col.id[i]]
                and (not patient or hp * patient.hp_max < patient.hp * mx) then
            local u = ai.unit(id)
            if u and u.player == memory.me and not u.inside and u.action == "idle" and (u.speed or 0) > 0
                    and R.d2(u.x, u.y, x, y) <= 100 then
                local closest, dd
                for _, h in ipairs(wards) do
                    local d = R.d2(u.x, u.y, h.x, h.y)
                    if not dd or d < dd then closest, dd = h, d end
                end
                if dd > 16 and dd <= 14 * 14 and ai.reach(u.x, u.y, closest.x, closest.y)
                        and not R.tower_risk(memory, u, closest, true) then
                    local tech, kind = U.class_tech(view, u.type), R.class_of(u.type).ai_kind
                    if not (tech and tech.obsolete) and kind ~= KIND_ARTILLERY and kind ~= KIND_SIEGE then
                        patient, site, dist = u, closest, dd
                    end
                end
            end
        end
    end
    if not patient then return end
    if ai.move({patient.id}, site.x, site.y, {forced = false}) == "ok" then
        a.ward = a.ward or {}
        a.ward[patient.id] = {site = site.id, start = now, hp = patient.hp, near = 0}
        print(string.format("classic_lua clinic.visit id=%d cls=%s site=%d x=%d y=%d hp=%d max=%d d=%d",
            patient.id, patient.type, site.id, site.x, site.y, patient.hp, patient.hp_max, dist))
    end
end

function M.review_dispatch(view, memory, a)
    if not memory.dispatch or view.town_x < 0 then return end
    local groups = G.all(a)
    -- Keep the recruitment request intact. Once the alert has passed
    -- the new soldiers can catch up at the original rally point.
    for _, g in ipairs(groups) do
        local old = g.relief_rally
        if old and (g.phase ~= "wait" or not M.dispatch.covering(memory, g, GUARD_RADIUS)) then
            if (g.phase == "wait" or g.phase == "gather") and g.task == "defend" then
                set_place(g, "defend", old.x, old.y, old.radius, 0)
                print(string.format("classic_lua dispatch.rally id=%d n=%d at=%d,%d", g.id, #g.units, g.x, g.y))
            end
            g.relief_rally = nil
        end
    end
    local guard, x, y = M.dispatch.relief_group(view, memory, groups, GUARD_RADIUS)
    for _, g in ipairs(groups) do
        if g == guard then
            if g.phase == "wait" then
                g.relief_rally = {x=g.x,y=g.y,radius=g.radius}
            end
            set_place(g, "defend", x, y, GUARD_RADIUS, 0)
            g.task_t, g.task_check = view.time, view.time + 15000
        elseif g.role == "raid" or g.role == "push" or (g.role == "army" and g.phase == "task") then
            local reason = M.dispatch.review(memory, g)
            if reason then
                print(string.format("classic_lua dispatch.release id=%d task=%s why=%s at=%d,%d n=%d",
                    g.id, g.task, reason, g.x, g.y, #g.units))
                if g.role == "army" then
                    g.phase, g.phase_t = "recover", view.time
                    -- Dispatch returns "home" only for land groups.
                    g.cover_alarm = reason == "home" and g.mission == 2 and #g.units >= 12 or nil
                end
                local x, y
                if reason == "home" then x, y = M.dispatch.response_post(view, memory, g) end
                if x then
                    set_place(g, "defend", x, y, 8, 0)
                    g.respond_until = view.time + M.RAID.gap_ms
                    print(string.format("classic_lua dispatch.response id=%d n=%d at=%d,%d", g.id, #g.units, x, y))
                else
                    g.direct_home_t = view.time + 3 * 60000
                    G.retreat(view, a, g)
                end
            end
        end
    end
end

function M.prepare(view, memory)
    local a = army(memory)
    G.init(a)
    refresh_members(view, memory, a)
    pool_step(view, memory)
    M.review_dispatch(view, memory, a)
    return a
end

-- Field operations are called by the player strategy. Formation upkeep
-- and movement must run even on a step with no new strategic orders.
M.enemies = enemies
M.enemy_file = file_of
M.form_reserve = build_up
M.fill_requests = fill_requests
M.update_groups = update_groups
M.protect_wonders = update_wonders
M.attack_wonder_racer = attack_wonder_racer
M.aid_allies = aid_allies
M.plan_aid = plan_aid
M.retaliate = check_raids
M.naval_defense = check_naval
M.space_defense = check_space
M.specials = check_specials

function M.move_groups(view, memory)
    local a = army(memory)
    drop_spent(view, memory)
    -- (a sub-group waiting for its first units is no lib.groups group yet: lib.groups drops empty groups)
    local parked, waiting = {}, {}
    for _, g in ipairs(G.all(a)) do
        if #(g.slots or {}) > 0 then
            if #g.units == 0 then
                parked[#parked + 1] = g
                a.groups[g.id] = nil
            else
                waiting[#waiting + 1] = g
            end
        end
    end
    -- (the soldiers the militia sent to fight are left to it)
    G.committed = {}
    local mi = memory.militia
    if mi ~= nil and mi.fight ~= nil then
        for _, id in ipairs(ai.keys(mi.fight)) do
            if view.time < mi.fight[id] then
                G.committed[id] = true
            else
                mi.fight[id] = nil
            end
        end
    end
    -- (lib.tactics: the units its tactics hold, and the leash and focus flags of the groups)
    local tactics = TAC.any()
    local function home()
        return rally_point(view)
    end
    if tactics then
        TAC.commit(memory, G.committed, view.time)
        for _, g in ipairs(G.all(a)) do
            TAC.flags(g, memory, home)
        end
    end
    -- (at most GROUPS_A_STEP groups a step, in turn: lib.groups' step_max; a deathmatch's groups passed the step's
    -- instruction budget)
    a.step_max = GROUPS_A_STEP
    a.step_used_k = GROUPS_USED_K
    local classic_land = view.era >= ERA.copper and not memory.t.deathmatch
    -- Stone defenders use the short sight radius, even at their post.
    view.stone_guard = view.era == ERA.stone and not memory.t.deathmatch
    local battery = classic_land and SIEGE or memory.t.island and memory.t.deathmatch
        and view.era >= ERA.atomic_modern and SIEGE.ashore
    G.step(view, a, U.tree_work(view), classic_land, not TAC.opts.siege and battery,
           M.dispatch.objective_filter(memory))
    if tactics then
        local all = G.all(a)
        -- JUDGE's way home: a retreat (lib.groups: a forced move, then a defence there), the attack mission over (the
        -- group's next task is a defence task, update_groups)
        TAC.judge(memory, all, view.time, home, function(g, hx, hy)
            g.mission, g.wonder_id, g.wonder_defend, g.goto_x, g.goto_y = 0, nil, nil, nil, nil
            set_place(g, "retreat", hx, hy, 0, 0)
            g.was_fighting = false
        end)
        TAC.siege(memory, all, view.time)
        TAC.hurt(memory, all, view.time, home)
        TAC.report(memory, view.time)
    end
    -- (a waiting group whose last units died in the step keeps its slots)
    for _, g in ipairs(waiting) do
        if a.groups[g.id] == nil then
            g.units, g.aims = {}, {}
            parked[#parked + 1] = g
        end
    end
    for _, g in ipairs(parked) do
        a.groups[g.id] = g
    end
    if view.time % 60000 < 1000 and not G.over_share(800) then
        if memory.t.space and view.era == ERA.space then
            print(string.format("classic_lua fleet docks=%d carriers=%d corvettes=%d fighters=%d capitals=%d",
                #ai.units{type = C.space_dock, built = true}, #ai.units{type = SPACE_CARRIER},
                #ai.units{type = "sp15_space_corvette"}, #ai.units{type = "sp15_space_fighter"},
                #ai.units{type = "sp15_capital_ship"}))
        end
        local used, n, units, slots = groups_pop(memory, true)
        print(string.format("classic_lua army groups=%d units=%d slots=%d packages=%d allowance=%d room=%d", n, units,
            slots, #ai.keys(a.packages), unit_allowance(view, memory, used), units_available(view, memory)))
    end
    guard_rest(view, memory, a)
end

return M
