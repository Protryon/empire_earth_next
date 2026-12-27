-- EECPResourceManager::Update in Lua (the classic port; ORIGIN in this folder): the wanted gatherers every 5 s (the
-- original's needs split with the personality's stock correction, or the demand split: economy.demand_split, with
-- the claimed centres, the patch settlements and the site towers of economy.forage_patches), the assignment every
-- 10 s (RebalanceGatherers, then the idle citizens by resource: food by hunt, bushes, farms, fish), the resource
-- check every 15 s. require("classic_lua.econ").
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C

local M = {}

local RES = R.RES

local function U()
    return require("classic_lua.units")
end

local function B()
    return require("classic_lua.build")
end

local function F()
    return require("classic_lua.ferry")
end

-- ---------------------------------------------------------------------------------------------------------------
-- GetGatherCapacity(r): what the centres' units hold (the active centres; all when none is): the mining limit a unit,
-- wood the personality's wood_slots; food also what works farms, fish and game (forage_patches: the game near home
-- up to 12), and the coast boats to come. nil: the sum

local HUNT_RANGE, HUNT_SLOTS = R.HUNT_RANGE, R.HUNT_SLOTS

-- the food gatherers outside the centres: boats, farmers, hunters; the game within 45 tiles (EECPRMFoodOutsideCenters)
local function food_outside(view, memory)
    local rm = R.state(memory)
    local farm = memory.civ ~= nil and memory.civ.farm_type or C.farm
    local count, hunters = 0, 0
    for _, id in ipairs(rm.lists.food) do
        local u = R.unit(id)
        if u ~= nil then
            if u.category == "boat" then
                count = count + 1
            elseif u.target ~= nil then
                local t = R.unit(u.target)
                if t ~= nil and t.type == farm then
                    count = count + 1
                elseif t ~= nil and t.type ~= C.forage_bush and t.type ~= C.fish then
                    hunters = hunters + 1
                end
            end
        end
    end
    local game = 0
    local tx, ty = R.town(view)
    if tx ~= nil then
        for _, id in ipairs(rm.mines) do
            local u = R.unit(id)
            if u ~= nil and (u.amount or 0) > 0 and R.d2(u.x, u.y, tx, ty) <= HUNT_RANGE * HUNT_RANGE then
                game = game + 1
            end
        end
    end
    if game > HUNT_SLOTS then
        game = HUNT_SLOTS
    end
    return count + math.max(hunters, game)
end

-- the coast's boats wanted (EECPRMCoastBoatsWanted): from the Stone Age, 2 a fish within 30 tiles of the town, 8 at
-- most (32 with the forage patches)
function M.coast_boats_wanted(view, memory)
    return R.memo("coast_boats", function()
        return M.coast_boats_wanted_now(view, memory)
    end)
end

function M.coast_boats_wanted_now(view, memory)
    local rm = R.state(memory)
    local p = memory.t.personality
    if rm.uses_fishing or not p.coast_fishing or view.era < ERA.stone then
        return 0
    end
    local tx, ty = R.town(view)
    if tx == nil then
        return 0
    end
    -- New (AI_RESEARCH 8.97): on island and planets maps the fish within 30 tiles of a built dock count too (a second
    -- dock at fresh fishing grounds, island_dock below)
    local docks = {}
    if F().water_map(memory) then
        for _, id in ipairs(ai.units{type = C.dock, built = true}) do
            local d = R.unit(id)
            if d ~= nil then
                docks[#docks + 1] = d
            end
        end
    end
    local n = 0
    for _, id in ipairs(rm.fish) do
        local u = R.unit(id)
        if u ~= nil and (u.amount or 0) > 0 then
            local ok = R.d2(u.x, u.y, tx, ty) <= 900
            for k = 1, #docks do
                if ok then
                    break
                end
                ok = R.d2(u.x, u.y, docks[k].x, docks[k].y) <= 900
            end
            if ok then
                n = n + 1
            end
        end
    end
    local max = p.forage_patches and 32 or 8
    n = n * 2
    return n < max and n or max
end

local function fishes(view, memory)
    return R.state(memory).uses_fishing or M.coast_boats_wanted(view, memory) > 0
end

-- untapped: count the untapped sites only (a resource's hit points fall from 1 when it is first gathered from), as
-- the classic's GetGatherCapacity does for the citizen target (GetWantedCitizens); a resource's own room (the demand
-- split, an advance's reachable resources) counts every site with something left, as the classic since its fix
-- (AI_RESEARCH 8.58, 8.63: counting only the untapped sites there starved a small island's food)
-- One resource's room works out that resource only: the food outside the centres takes three loops over units.
function M.gather_capacity(view, memory, which, untapped)
    return R.memo("capacity_" .. tostring(which) .. (untapped and "_u" or ""), function()
        return M.gather_capacity_now(view, memory, which, untapped)
    end)
end

function M.gather_capacity_now(view, memory, which, untapped)
    local rm = R.state(memory)
    local sites = {food = 0, wood = 0, stone = 0, gold = 0, iron = 0}
    local active = 0
    for pass = 1, 2 do
        if active > 0 then
            break
        end
        for _, c in ipairs(rm.centres) do
            if pass == 2 or c.active then
                active = active + 1
                for _, id in ipairs(c.u) do
                    -- (the classic counts a centre's units with mHitPoints > 0: a resource's hit points fall from 1
                    -- when it is first gathered from, so only the untapped ones count; the record's `untapped`)
                    -- New (AI_RESEARCH 8.88): not the sites with an enemy near (FindResourceTarget sends no one
                    -- there): on a small map half the claimed gold lay by the enemy's town, the wanted gold was twice
                    -- what could be placed, and the rest of the citizens went to wood
                    local u = R.unit(id)
                    if u ~= nil and u.kind ~= nil and (which == nil or u.kind == which)
                        and (not untapped or u.untapped ~= false)
                        and not R.enemy_near(u.x, u.y) then
                        sites[u.kind] = sites[u.kind] + 1
                    end
                end
            end
        end
    end
    local limit = T.b(memory, "mining_limit")
    if limit <= 0 then
        limit = 1
    end
    local total = 0
    local p = memory.t.personality
    for _, r in ipairs(which ~= nil and {which} or RES) do
        local cap = r == "wood" and p.wood_slots or sites[r] * limit
        if r == "food" then
            if p.forage_patches then
                cap = cap + food_outside(view, memory)
            else
                cap = cap + #rm.lists.food
            end
            local boats = M.coast_boats_wanted(view, memory)
            if boats > 0 then
                if boats > view.boats then
                    cap = cap + boats - view.boats
                end
            end
        end
        total = total + cap
    end
    return total
end

-- ---------------------------------------------------------------------------------------------------------------
-- the boats (EECPRMRequestBoats / RequestFishingBoats)

local function request_boats(view, memory)
    local wanted = M.coast_boats_wanted(view, memory)
    local boat = T.fishing_boat_class(view.era)
    if wanted == 0 then
        -- RequestFishingBoats(1): unless one exists or is requested
        if view.boats == 0 and not U().is_requested(memory, boat) and not U().in_production(view, boat) then
            U().request(view, memory, boat, 1)
        end
        return
    end
    local built = #ai.units{type = C.dock, built = true}
    if built == 0 then
        B().queue(view, memory, C.dock, false, true)
        return
    end
    -- (EECPRMRequestBoats' count: the boats it has, requested or being made; fixed in the C++ too, AI_RESEARCH 8.56)
    local um = U().state(memory)
    if (um.waiting[boat] or 0) == 0 and not U().in_production(view, boat) and view.boats < wanted then
        U().request(view, memory, boat, 1)
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- the forage patches' rules (economy.forage_patches): the patch settlements, the site towers, the centres claimed

local SETTLE_MS, GUARD_MS = 20000, 30000

-- Place storage against the resource. A diagonal corner still makes
-- some of the six gatherers walk between deliveries.
local function drop_site(view, memory, class, target, radius)
    local align = B().patch_drop(memory, class)
    local blocked = align and target.kind == "iron" and B().blocked_tiles(view, memory, class) or nil
    local function usable(x, y)
        return x and not (blocked and blocked[x .. "," .. y])
            and (not align or not B().stalled_site(view, memory, class, x, y))
    end
    if align then
        local tx, ty = R.town(view)
        if tx then
            local s = math.max(1, R.class_of(class).size or 1)
            local r = math.max(1, R.class_of(target.type).size or 1)
            local function fits(ax, ay)
                local ok, bx, by = B().drop_footprint_fits(class, ax, ay)
                if ok then return true end
                blocked = blocked or {}
                for dx = 0, s - 1 do
                    for dy = 0, s - 1 do
                        blocked[(bx - dx) .. "," .. (by - dy)] = true
                    end
                end
                return false
            end
            local best, x, y
            for _, off in ipairs({{-s, 0}, {0, -s}, {r, 0}, {0, r}}) do
                local ax, ay = target.x + off[1], target.y + off[2]
                local d = R.d2(ax, ay, tx, ty)
                if ax >= 0 and ay >= 0 and (not best or d < best) and usable(ax, ay)
                        and ai.can_place(class, ax, ay) and fits(ax, ay) then
                    best, x, y = d, ax, ay
                end
            end
            if x then return x, y end
            for _ = 1, 3 do
                x, y = require("lib.place").spot(class, {target.id}, tx, ty, blocked)
                if not usable(x, y) then break end
                if fits(x, y) then return x, y end
            end
        end
    end
    local x, y = R.find_site(class, target.x, target.y, {min = 2, max = radius, margin = true})
    if usable(x, y) then return x, y end
end

-- A distant berry settlement can land outside the three-tile
-- placement search but inside the workers' delivery radius. Wait for
-- a crew before paying for a closer drop at the same patch.
local function patch_served(memory, u, food, tx, ty)
    local radius = 3
    if food and U().hire_for_jobs(memory) and R.gatherers(u.id) == 0 then
        local delivery = T.b(memory, "drop_off_distance")
        if R.d2(u.x, u.y, tx, ty) >= 4 * delivery * delivery then
            radius = math.max(radius, delivery)
        end
    end
    return R.drop_near(u.x, u.y, radius, food)
end

-- EECPRMSettlePatches: a settlement by the forage patch (and the worked mines) of an active centre in the claim range
-- with no drop site within 3 tiles, nearest the town first, one every 20 s
local function settle_patches(view, memory)
    local rm = R.state(memory)
    if not rm.settle_enabled then
        return
    end
    local storage, t = U().drop_class(view)
    if t == nil or not t.producible then
        return
    end
    if rm.settle_last ~= nil and view.time - rm.settle_last < SETTLE_MS then
        return
    end
    if B().is_queued(memory, storage) or U().has_unfinished(storage) then
        return
    end
    local tx, ty = R.town(view)
    if tx == nil then
        return
    end
    local kinds = memory.spears and view.era == ERA.prehistoric and {"food"} or {"food", "stone", "gold", "iron"}
    local best, bd
    for _, c in ipairs(rm.centres) do
        if c.active then
            for _, r in ipairs(kinds) do
                local u = R.find_resource_unit(c, r)
                if u ~= nil and (r ~= "food" or u.type == C.forage_bush) and (r == "food" or R.gatherers(u.id) > 0)
                    and R.in_claim(view, memory, u.x, u.y) and not patch_served(memory, u, r == "food", tx, ty)
                    and not R.enemy_near(u.x, u.y) and not R.danger_at(memory, u.x, u.y) then
                    local dd = R.d2(u.x, u.y, tx, ty)
                    if bd == nil or dd < bd then
                        best, bd = u, dd
                    end
                end
            end
        end
    end
    if best == nil then
        return
    end
    local x, y = drop_site(view, memory, storage, best, 5)
    if x == nil then
        R.claim_expand(view, memory)
        return
    end
    rm.settle_last = view.time
    B().queue(view, memory, storage, false, false, x, y)
end

-- EECPRMGuardSites: a tower for each worked site of an active centre in the claim range with none within 8 tiles, one
-- every 30 s
local function guard_sites(view, memory)
    local rm = R.state(memory)
    if rm.guard_last ~= nil and view.time - rm.guard_last < GUARD_MS then
        return
    end
    local tower = T.tower_class(view.era)
    local t = U().class_tech(view, tower)
    if t == nil or not t.producible or B().is_queued(memory, tower) or U().has_unfinished(tower) then
        return
    end
    for _, c in ipairs(rm.centres) do
        if c.active then
            for _, r in ipairs(RES) do
                local u = R.find_resource_unit(c, r)
                if u ~= nil and R.gatherers(u.id) > 0 and R.in_claim(view, memory, u.x, u.y)
                    and not B().tower_near(view, u.x, u.y, 64) then
                    rm.guard_last = view.time
                    local req = B().queue(view, memory, tower, false, true)
                    if req and view.era >= ERA.copper and not memory.t.deathmatch then req.guard = u.id end
                    return
                end
            end
        end
    end
end

-- BuildSettlementFor (EEUGGather::FindStorage asks it when a computer player's gatherer looks for a drop site: the
-- engine hook skips a script's seat, so the port looks every 4 s at the gatherers at work): a gatherer whose
-- resource has no drop site within the drop-off distance builds a settlement by it, with settlements enabled and
-- producible, none ordered for that resource yet, not for game, a forest of 5 trees at least, the site within the
-- drop-off distance of the resource and no town centre within 3/4 of it. DEVIATION: the gatherer's own storage is
-- the nearest drop site (any drop within the distance counts); the site is the rings 2 .. the distance round the
-- resource (the centre's FindBuildSite and FindWoodSite are not ported apart)
local SETTLE_FOR_MS, SETTLE_FOR_STALE = 4000, 120000

-- A crew working a mine at home should unload next to it. Save wood for
-- the first dock while the opening still depends on berries and fishing.
local function close_iron(view, memory, storage, res, first_food)
    if not res or res.kind ~= "iron" or R.gatherers(res.id) < 3 then return false end
    if first_food and view.stock.wood < 400 + (U().cost(storage).wood or 0) then return false end
    return R.in_claim(view, memory, res.x, res.y) and not R.enemy_near(res.x, res.y)
        and not R.danger_at(memory, res.x, res.y)
        and not B().is_queued(memory, storage) and not U().has_unfinished(storage)
end

-- Only a flush placement earns the exception to normal spacing.
-- A mine with a blocked edge can still get a regular drop site later.
local function storage_fits(storage, res, x, y, radius, close, first_food)
    if not x then return false end
    local dist = R.d2(x, y, res.x, res.y)
    if close then
        local edge = math.max(R.class_of(storage).size or 1, R.class_of(res.type).size or 1)
        if dist <= edge * edge then return true end
        if first_food or R.drop_near(res.x, res.y, radius, false) then return false end
    end
    if dist > radius * radius then return false end
    for _, d in ipairs(R.drops(false)) do
        if R.d2(d.x, d.y, x, y) * 16 <= radius * radius * 9 then return false end
    end
    return true
end

local function settlement_for(view, memory)
    local rm = R.state(memory)
    if not rm.settle_enabled or view.time < (rm.settle_for_next or 0) then
        return
    end
    rm.settle_for_next = view.time + SETTLE_FOR_MS
    rm.settle_for = rm.settle_for or {}
    -- IsSettlementQueued: an order stands until a drop site stands there or it went stale
    for _, k in ipairs(ai.keys(rm.settle_for)) do
        local o = rm.settle_for[k]
        if view.time - o.t > SETTLE_FOR_STALE or R.drop_near(o.x, o.y, 1, false) then
            rm.settle_for[k] = nil
        end
    end
    local storage, t = U().drop_class(view)
    if t == nil or not t.producible or not U().can_afford(view, memory, U().cost(storage), 1, storage) then
        return
    end
    local r = T.b(memory, 'drop_off_distance')
    local ids = ai.units{category = 'citizen', held = 'lua'}
    if #ids == 0 then
        return
    end
    local cols = ai.get(ids, {'gathers', 'target'})
    local first_food = memory.spears and view.era == ERA.prehistoric
    local check_target = B().patch_drop(memory, storage)
    local tried = {}   -- (a resource tested once a call: its gatherers share the answer; the late game's 120 gatherers
                       -- tested each blew the step's budget)
    for k = 1, #ids do
        local kind, target = cols.gathers[k], cols.target[k]
        if kind ~= nil and target ~= nil and (not first_food or kind == "food" or kind == "iron")
                and rm.settle_for[kind] == nil and not tried[target] then
            tried[target] = true
            local res = R.unit(target)
            local c = res ~= nil and R.class_of(res.type) or nil
            local close = kind == "iron" and close_iron(view, memory, storage, res, first_food)
            if res ~= nil and (not check_target or res.kind == kind)
                    and c.family ~= 0x11 and res.type ~= C.farm and res.type ~= C.robotic_farm
                    and (not first_food or kind == "food" or close)
                    and not R.drop_near(res.x, res.y, close and 2 or r, kind == 'food') then
                local ok = true
                if kind == 'wood' then
                    ok = #ai.resources{kind = 'wood', near = {res.x, res.y, 3}, limit = 5} >= 5
                end
                if ok then
                    local x, y = drop_site(view, memory, storage, res, r)
                    if storage_fits(storage, res, x, y, r, close, first_food)
                            and B().builder_clear(memory, R.unit(ids[k]), {type=storage, x=x, y=y}) then
                        local code = R.send_crew(memory, {ids[k]}, ai.build, storage, x, y)
                        if code == 0 or code == true or code == 'ok' then
                            rm.settle_for[kind] = {x = x, y = y, t = view.time}
                            print(string.format("classic_lua settlement.order resource=%s x=%d y=%d patch=%d,%d workers=%d",
                                kind, x, y, res.x, res.y, R.gatherers(target)))
                            return
                        end
                    end
                end
            end
        end
    end
end

-- EECPRMActivateNeeded: the forage patches kept claimed (3 in the Prehistoric, 5 later), the patch settlements and
-- site towers, the claim range grown before the farms when no patch is left; economy.claim_needed: a centre with the
-- next epoch's missing stone, gold or iron claimed
local function activate_needed(view, memory)
    local rm = R.state(memory)
    local p = memory.t.personality
    local tx, ty = R.town(view)
    if tx == nil then
        return
    end
    if p.forage_patches then
        local patches = 0
        for _, c in ipairs(rm.centres) do
            if c.active then
                for _, id in ipairs(c.u) do
                    local u = R.unit(id)
                    if u ~= nil and u.type == C.forage_bush and (u.amount or 0) > 0 then
                        patches = patches + 1
                    end
                end
            end
        end
        local wanted = view.era <= ERA.prehistoric and 3 or 5
        if p.claim_range then
            settle_patches(view, memory)
            guard_sites(view, memory)
        end
        if patches < wanted then
            local best, bd
            for _, c in ipairs(rm.centres) do
                if not c.active then
                    local u = R.find_resource_unit(c, "food")
                    if u ~= nil and u.type == C.forage_bush and not R.danger_at(memory, u.x, u.y)
                        and (not p.claim_range or R.in_claim(view, memory, u.x, u.y)) then
                        local dd = R.d2(u.x, u.y, tx, ty)
                        if bd == nil or dd < bd then
                            best, bd = c, dd
                        end
                    end
                end
            end
            if best ~= nil then
                best.active = true
            elseif p.patch_expand and p.claim_range and patches == 0 and view.era < ERA.copper then
                R.claim_expand(view, memory)
            end
        end
    end
    if not p.claim_needed then
        return
    end
    local e = ai.epoch(view.epoch + 1)
    if e == nil then
        return
    end
    for _, r in ipairs({"stone", "gold", "iron"}) do
        if (e.cost[r] or 0) > view.stock[r] and M.gather_capacity(view, memory, r) <= 0 then
            local best, bd
            for _, c in ipairs(rm.centres) do
                if not c.active then
                    local u = R.find_resource_unit(c, r)
                    if u ~= nil and not R.danger_at(memory, u.x, u.y)
                        and (not p.claim_range or R.in_claim(view, memory, u.x, u.y)) then
                        local dd = R.d2(u.x, u.y, tx, ty)
                        if bd == nil or dd < bd then
                            best, bd = c, dd
                        end
                    end
                end
            end
            if best ~= nil then
                best.active = true
            end
        end
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- the splits

-- EECPRMGetDemand: tier 1 the next citizens (15 at most), the standing army's shortfall, the first two buildings of
-- each build queue; tier 2 the pending epoch by its pressure; tier 3 the other unit requests, the research, the rest
-- of the build queues
local PRIORITY_CITIZENS = 15

local function demand(view, memory)
    local tiers = {{}, {}, {}}
    for t = 1, 3 do
        for _, r in ipairs(RES) do
            tiers[t][r] = 0
        end
    end
    local function add(tier, cost, n)
        if cost == nil or n <= 0 then
            return
        end
        for _, r in ipairs(RES) do
            tiers[tier][r] = tiers[tier][r] + (cost[r] or 0) * n
        end
    end
    local um = U().state(memory)
    -- Keep food production ready for the next batch of replacements.
    -- This affects gatherer demand only. Hiring still requires openings.
    local batch = PRIORITY_CITIZENS
    if not U().hire_for_jobs(memory) then
        batch = math.min(batch, U().wanted_citizens(view, memory) - U().workers(view, memory))
    end
    add(1, U().cost(C.citizen), batch)
    local fav = memory.cp.favorite_land
    if fav ~= nil then
        local target = memory.t.personality.standing_army_k * U().workers(view, memory) // 1000
        local short = target - U().military(view, memory, false)
        if short > 15 then
            short = 15
        end
        add(1, U().cost(fav), short)
    end
    for e = 1, #um.req do
        for _, q in ipairs(um.req[e]) do
            if q.class ~= C.citizen then
                add(3, U().cost(q.class), q.n)
            end
        end
    end
    local bm = B().state(memory)
    for e = 1, #bm.q do
        for k, q in ipairs(bm.q[e]) do
            add(k <= 2 and 1 or 3, U().cost(q.class), 1)
        end
    end
    local rs = memory.rs
    if rs ~= nil then
        local tree = U().tree(view)
        for e = 1, #rs.ids do
            for _, id in ipairs(rs.ids[e]) do
                if id >= memory.t.epoch_count then
                    local t = tree.byId[id]
                    if t ~= nil then
                        add(3, t.cost, 1)
                    end
                end
            end
        end
    end
    local share, reserved = U().reserve_share(view, memory)
    if reserved ~= nil and share > 0 then
        for _, r in ipairs(RES) do
            tiers[2][r] = tiers[2][r] + (reserved[r] or 0) * share // 1000
        end
    end
    return tiers
end

-- A raid can leave an entire ring of finished fields unstaffed.
-- Wait for a better site only if we can feed the next batch of
-- citizens, supply immediate orders and still afford the advance.
-- Return the figures at decision time. The periodic demand sample
-- can be nearly 30 seconds old when the builder chooses a site.
function M.can_wait_for_fields(view, memory)
    local farm = memory.civ and memory.civ.farm_type or C.farm
    local empty = 0
    for _, id in ipairs(ai.units{type = farm, built = true}) do
        if R.gatherers(id) == 0 then
            empty = empty + 1
            if empty >= 8 then
                local tiers = demand(view, memory)
                local batch = PRIORITY_CITIZENS * (U().cost(C.citizen).food or 0)
                local need = math.max(batch, tiers[1].food) + tiers[2].food
                return view.stock.food >= need, string.format(" food=%d need=%d orders=%d batch=%d advance=%d",
                    view.stock.food, need, tiers[1].food, batch, tiers[2].food)
            end
        end
    end
    return false, string.format(" empty=%d", empty)
end

-- A single untouched Granary under attack can block all extra food
-- production. Once it has blocked demand for three minutes, try one
-- backup near town. Leave enough wood for another normal Granary.
local function backup_granary(view, memory, rm)
    if memory.t.deathmatch then return end
    local list = ai.units{type = C.granary, built = false, limit = 2}
    if #list ~= 1 then return end
    local b = R.unit(list[1])
    if not b or b.pending or b.built then return end
    if b.hp ~= 1 then
        rm.wait_granary = nil
        return
    end
    local wait = rm.wait_granary
    if not wait or wait.id ~= b.id then
        rm.wait_granary = {id = b.id, since = view.time}
        return
    end
    if wait.requested or view.time - wait.since < 180000 then return end
    if view.stock.wood < 2 * (U().cost(C.granary).wood or 0) then return end
    if not R.danger_at(memory, b.x, b.y) and not R.enemy_near(b.x, b.y) then return end
    -- The caller already ruled out a queued Granary. Only bypass the
    -- check for the unfinished building, once for this foundation.
    local request = B().queue(view, memory, C.granary, true, false)
    if request then
        request.backup_of = b.id
        wait.requested = true
        rm.granary_more_t = view.time
        print(string.format("classic_lua granary.second id=%d age=%d", b.id, view.time - wait.since))
    end
end

-- EECPRMSplitByDemand: half the personality's floors first, the rest by the shortfall (demand less stock) plus a
-- quarter of the demand, capped by the capacity; what the caps leave goes to the heaviest with room
local function split_by_demand(view, memory)
    local rm = R.state(memory)
    activate_needed(view, memory)
    local gatherers = R.total_gatherers(rm)
    local tiers = demand(view, memory)
    local nofood = view.era > ERA.nano
    local weight, total, food_short = {}, 0, false
    for _, r in ipairs(RES) do
        weight[r] = 0
        if not (r == "food" and nofood) then
            local want = tiers[1][r] + tiers[2][r] + tiers[3][r] // 2
            local short = want - view.stock[r]
            if r == "food" then food_short = short > 0 end
            weight[r] = (short > 0 and short or 0) + want // 4
            total = total + weight[r]
        end
    end
    -- An empty field has no farmer in food_outside yet. Give spare
    -- woodcutters a path back to those fields after a raid.
    local vacancies = 0
    local log_demand = view.time % 30000 < 5000
    if food_short and gatherers > 0 and view.era >= ERA.copper and not rm.uses_fishing then
        vacancies = #R.farms(memory, true, 8, log_demand)
    end
    local wanted = {food = 0, wood = 0, stone = 0, gold = 0, iron = 0}
    if gatherers > 0 then
        local floor = memory.t.personality.floor_k
        local floorsum = 0
        for _, r in ipairs(RES) do
            if not (r == "food" and nofood) then
                floorsum = floorsum + floor[r] // 2
            end
        end
        if floorsum > 1000 then
            floorsum = 1000
        end
        local room, left = {}, gatherers
        for _, r in ipairs(RES) do
            room[r] = M.gather_capacity(view, memory, r)
            if r == "food" then room[r] = room[r] + vacancies end
            local base = (r == "food" and nofood) and 0 or floor[r] // 2
            local part = total > 0 and (1000 - floorsum) * weight[r] // total or 0
            local share = ((base + part) * gatherers + 500) // 1000
            if share > room[r] then
                share = room[r]
            end
            if share == 0 and weight[r] > 0 and room[r] > 0 then
                share = 1
            end
            wanted[r] = share
            left = left - share
        end
        while left > 0 do
            local best
            for _, r in ipairs(RES) do
                if weight[r] > 0 and wanted[r] < room[r]
                    and (best == nil or weight[r] * (wanted[best] + 1) > weight[best] * (wanted[r] + 1)) then
                    best = r
                end
            end
            if best == nil then
                break
            end
            wanted[best] = wanted[best] + 1
            left = left - 1
        end
    end
    if memory.spears and view.era == ERA.prehistoric then
        wanted = require("classic_lua.spears").wanted(gatherers)
    end
    rm.wanted = wanted
    -- Extra Granaries beyond the regular building count are for a real
    -- food shortfall. Finish most of the last ring before starting another.
    local more = "none"
    if food_short and gatherers > 0 and view.era >= ERA.copper and not rm.uses_fishing then
        local placed = 0
        for _, r in ipairs(RES) do
            placed = placed + wanted[r]
        end
        if vacancies > 0 then more = "vacancies"
        elseif gatherers - placed < 10 then more = "labor"
        elseif wanted.food < M.gather_capacity(view, memory, "food") then more = "capacity"
        elseif B().is_queued(memory, C.granary) then more = "queued"
        elseif U().has_unfinished(C.granary) then
            more = "building"
            backup_granary(view, memory, rm)
        elseif view.time - (rm.granary_more_t or -60000) < 60000 then more = "cooldown"
        -- Count only foundations the builder assignment below will use.
        -- Four plots under attack at an outpost cannot feed the town.
        elseif #R.farms(memory, false, 4) >= 4 then more = "unfinished"
        else
            more = "request"
            rm.granary_more_t = view.time
            B().queue(view, memory, C.granary, false, false)
            print(string.format("classic_lua granary.more spare=%d", gatherers - placed))
        end
    end
    if log_demand then
        local function row(t)
            return string.format("%d/%d/%d/%d/%d", t.food, t.wood, t.stone, t.gold, t.iron)
        end
        print(string.format("classic_lua demand t1=%s t2=%s t3=%s wanted=%s of=%d vacant=%d granary=%s",
            row(tiers[1]), row(tiers[2]), row(tiers[3]), row(wanted), gatherers, vacancies, more))
    end
end

-- UpdateWantedGatherers (economy.demand_split false: the original's needs ledger): the gatherers by the needs' shares
-- (the lowest need lifted to 0), the minerals capped by their centres' units x the mining limit, at least 1 while a
-- need stands; then the personality's stock correction (surplus_cut over surplus, the floor under low_stock with
-- the standing army's floor)
local function update_wanted(view, memory)
    if memory.t.personality.demand_split then
        return split_by_demand(view, memory)
    end
    local rm = R.state(memory)
    local limit = T.b(memory, "mining_limit")
    local needs = rm.needs
    local lowest = 100000
    for _, r in ipairs(RES) do
        if needs[r] <= lowest then
            lowest = needs[r]
        end
    end
    if lowest < 0 then
        for _, r in ipairs(RES) do
            if needs[r] ~= 0 then
                needs[r] = needs[r] - lowest
            end
        end
    end
    local gatherers, total = #rm.lists.idle, 0
    for _, r in ipairs(RES) do
        gatherers = gatherers + #rm.lists[r]
        total = total + needs[r]
    end
    if gatherers > 0 and total > 0 then
        for _, r in ipairs(RES) do
            local need = needs[r]
            if need >= 0 then
                local w = (need * gatherers * 2 + total) // (2 * total)   -- UMFloatToLong: round to nearest
                if r == "food" then
                    if view.era > ERA.nano then
                        w, need = 0, 0
                    end
                elseif r ~= "wood" then
                    local found = 0
                    for _, c in ipairs(rm.centres) do
                        for _, id in ipairs(c.u) do
                            local u = R.unit(id)
                            if u ~= nil and u.kind == r then
                                found = found + 1
                            end
                        end
                    end
                    if found * limit < w then
                        w = found * limit
                    end
                end
                if need > 0 and w <= 1 then
                    w = 1
                end
                rm.wanted[r] = w
            else
                rm.wanted[r] = 0
            end
        end
    end
    -- the stock correction with the standing army's floor
    local p = memory.t.personality
    if gatherers > 0 then
        local armyfloor = {food = 0, wood = 0, stone = 0, gold = 0, iron = 0}
        local fav = memory.cp.favorite_land
        if fav ~= nil and (p.army_floor_k or 0) > 0 then
            local target = p.standing_army_k * U().workers(view, memory) // 1000
            local army = U().military(view, memory, false)
            if target > 0 and army < target then
                local cost = U().cost(fav)
                local sum = 0
                for _, r in ipairs(RES) do
                    sum = sum + (cost[r] or 0)
                end
                if sum > 0 then
                    for _, r in ipairs(RES) do
                        armyfloor[r] = p.army_floor_k * (target - army) * (cost[r] or 0) // (target * sum)
                    end
                end
            end
        end
        for _, r in ipairs(RES) do
            local w = rm.wanted[r]
            local stock = view.stock[r]
            if stock > p.surplus then
                w = (w * p.surplus_cut_k + 500) // 1000
            elseif stock < p.low_stock then
                local floor = ((p.floor_k[r] + armyfloor[r]) * gatherers + 500) // 1000
                if r == "food" and view.era > ERA.nano then
                    floor = 0
                end
                if w < floor then
                    w = floor
                end
            end
            rm.wanted[r] = w
        end
    end
end
M.update_wanted = update_wanted

-- ---------------------------------------------------------------------------------------------------------------
-- RebalanceGatherers: the builders done with their building freed; up to moves_per_cycle gatherers of a resource
-- more than one over its wanted count freed while another resource is short

local function rebalance(view, memory, records)
    local rm = R.state(memory)
    for id, u in pairs(records) do
        if u.action == "build" and u.target ~= nil then
            local b = R.unit(u.target)
            if b == nil or (b.built and (b.hp or 0) >= (b.hp_max or 0)) then
                ai.stop({id})
                R.add_idle(rm, id)
                u.action = "idle"
            end
        end
    end
    local short = false
    for _, r in ipairs(RES) do
        if #rm.lists[r] < rm.wanted[r] then
            short = true
        end
    end
    if not short then
        return
    end
    local moves, max = 0, memory.t.personality.moves_per_cycle or 0
    for _, r in ipairs(RES) do
        local keep_food = memory.spears and view.era == ERA.prehistoric and r == "food"
        while not keep_food and moves < max and #rm.lists[r] > rm.wanted[r] + 1 do
            local id = rm.lists[r][#rm.lists[r]]
            local u = records[id]
            if u == nil or u.category == "boat" or u.action == "build" then
                break
            end
            -- Keep this only on the current scan's worker record.
            -- A miner can move to wood in either assignment pass.
            if (r == "gold" or r == "iron") and u.action == "gather" and u.target then
                local site = R.unit(u.target)
                if site and site.kind == r then
                    local wood = rm.lists.wood
                    local last = records[wood[#wood]]
                    u.released = {kind=r, crew=#rm.lists[r], wood=#wood, tail=last and last.action or "none"}
                end
            end
            ai.stop({id})
            R.add_idle(rm, id)
            u.action = "idle"
            moves = moves + 1
        end
    end
end

local function log_wood_order(rm, u, tree, pass)
    local old = u.released
    print(string.format("classic_lua crew.%s worker=%d kind=%s mine=%d tree=%d crew=%d want=%d wood=%d wantwood=%d tail=%s",
        pass, u.id, old.kind, u.target, tree.id, old.crew, rm.wanted[old.kind], old.wood, rm.wanted.wood, old.tail))
end

-- AssignIdleGatherers: each idle citizen to the most under-served of gold, iron, stone, wood (the C++ port's order)
local IDLE_A_PASS = 12   -- the idle citizens placed a pass (every 10 s; the rest at the next: the instruction budget)

local function assign_idle_gatherers(view, memory, idle)
    local rm = R.state(memory)
    for k, u in ipairs(idle) do
        if k > IDLE_A_PASS then
            break
        end
        local order = memory.spears and view.era == ERA.prehistoric and {"wood"} or {"gold", "iron", "stone", "wood"}
        table.sort(order, function(a, b)
            local da, db = rm.wanted[a] - #rm.lists[a], rm.wanted[b] - #rm.lists[b]
            if da ~= db then
                return da > db
            end
            local rank = {gold = 1, iron = 2, stone = 3, wood = 4}
            return rank[a] < rank[b]
        end)
        local sent, pause = false, false
        for _, r in ipairs(order) do
            local res
            if r == "wood" then
                res, pause = R.find_forest_target(view, memory, 1, u)
            end
            if not res and (r ~= "wood" or not pause) then
                res = R.find_resource_target(view, memory, r, u, false)
            end
            if res ~= nil then
                sent = R.send_to_gather(memory, u.id, res)
                if sent then
                    if u.released and res.kind == "wood" then log_wood_order(rm, u, res, "fallback") end
                    break
                end
            end
        end
        -- In the spear opening one idle citizen checks local patches.
        -- Leave long-range exploration to the dog, even while it trains.
        if not sent and not pause and u.action ~= "explore" and not (memory.spears and view.era == ERA.prehistoric)
                and not require("classic_lua.dispatch").home_under_attack(memory) then
            ai.explore({u.id})
            R.touch(u.id)
        end
    end
end

-- Let the forced move finish before AssignIdleBoats sends the boat
-- back out. Lost towers and stalled moves must release the boat too.
local function release_boats(view, memory)
    if not memory.boat_escape then return end
    local active = false
    for _, id in ipairs(ai.keys(memory.boat_escape)) do
        local escape = memory.boat_escape[id]
        local tower, boat = ai.unit(escape.tower), ai.unit(id)
        local protected = tower and tower.player == memory.me and (tower.attack or 0) > 0
        local range = protected and tower.range or 0
        local safe = boat and range > 0 and R.d2(tower.x, tower.y, boat.x, boat.y) * 10000 <= range^2
        if not boat or range == 0 or safe or view.time >= escape.until_ms then
            memory.boat_escape[id] = nil
            if boat then
                print(string.format("classic_lua sea.arrival boat=%d tower=%d pos=%d,%d under=%d action=%s"
                    .. " center=%d,%d range=%d reason=%s",
                    id, escape.tower, boat.x, boat.y, safe and 1 or 0, boat.action or "-",
                    tower and tower.x or -1, tower and tower.y or -1, range,
                    safe and "covered" or (range == 0 and "tower_lost" or "timeout")))
            end
        else
            active = true
        end
    end
    if not active then memory.boat_escape = nil end
end

-- AssignGatherers: every 10 s
local function assign_gatherers(view, memory)
    release_boats(view, memory)
    local rm = R.state(memory)
    local ids = R.refresh_lists(memory)
    local records = {}
    if #ids > 0 then
        local cols = ai.get(ids, {"action", "target", "category", "x", "y", "gathers", "inside", "waiting", "id"})
        for k, id in ipairs(ids) do
            if cols.action[k] ~= nil then
                records[id] = {id = id, action = cols.action[k], target = cols.target[k], category = cols.category[k],
                               x = cols.x[k], y = cols.y[k], gathers = cols.gathers[k], inside = cols.inside[k],
                               waiting = cols.waiting[k]}
            end
        end
    end
    rebalance(view, memory, records)
    -- the listed gatherers that gather something else are moved to its list (the theMoved pass); idle ones collected
    local idle, boats = {}, {}
    for _, key in ipairs({"idle", "food", "wood", "stone", "gold", "iron"}) do
        local list = rm.lists[key]
        for k = #list, 1, -1 do
            local u = records[list[k]]
            local kind = u ~= nil and u.action == "gather" and u.gathers or nil
            if kind ~= nil and u.target ~= nil then
                local t = R.unit(u.target)
                if t ~= nil and t.kind ~= nil then
                    kind = t.kind
                elseif t ~= nil and (t.type == C.farm or t.type == C.robotic_farm) then
                    -- A farm is a player building, so it lacks a neutral
                    -- resource's kind. The worker may still carry wood.
                    kind = "food"
                end
            end
            if kind ~= nil and kind ~= key then
                table.remove(list, k)
                R.add_gatherer(rm, u.id, kind)
            elseif u ~= nil and u.category == "boat" and key ~= "idle" and u.action ~= "gather" then
                -- A boat off its fish rejoins the idle list. A retreating
                -- boat stays there until it reaches cover or times out.
                table.remove(list, k)
                R.add_gatherer(rm, u.id, "idle")
            end
        end
    end
    for _, key in ipairs({"idle", "food", "wood", "stone", "gold", "iron"}) do
        for _, id in ipairs(rm.lists[key]) do
            local u = records[id]
            if u ~= nil and u.inside == nil then
                if u.category == "boat" then
                    -- Give the first boat time to clear the launch.
                    local launch = memory.spears and memory.spears.launch
                    local leaving = launch and launch.boat == id and view.time < (launch.resume or 0)
                    if key == "idle" and not leaving and not (memory.boat_escape and memory.boat_escape[id]) then
                        boats[#boats + 1] = u
                    end
                elseif F().busy(memory, u.id) then
                    -- (on a ferry trip: the landing has them)
                elseif u.action == "idle" or u.action == "explore" or (u.action == "gather" and u.waiting) then
                    -- (an exploring citizen: one with nothing known to gather; a gatherer waiting for room at its
                    -- resource, as the classic's idle list takes it)
                    idle[#idle + 1] = u
                end
            end
        end
    end
    if memory.spears and view.era == ERA.prehistoric then
        require("classic_lua.spears").home(view, memory, ids, records, idle)
    end
    local function take()
        return table.remove(idle, 1)
    end
    if #idle > 0 then
        for _, r in ipairs(RES) do
            local wanted = rm.wanted[r] - #rm.lists[r]
            -- (IsIslandExpansionDue: the minerals are looked at with none wanted, for the ferry below)
            local mineral = r == "stone" or r == "gold" or r == "iron"
            if wanted > 0 or (mineral and F().due(view, memory)) then
                if r == "food" and fishes(view, memory) and #boats < 8 and view.time >= rm.next_fish_boat then
                    request_boats(view, memory)
                    rm.next_fish_boat = view.time + 30000
                end
                if wanted > #idle + #boats then
                    wanted = #idle + #boats
                end
                if r == "food" then
                    local function bushes(needs_drop, near)
                        local target = R.find_farm(view, memory, needs_drop, near, idle[1])
                        while target ~= nil and wanted > 0 and #idle > 0 do
                            if R.gatherers(target.id) < T.b(memory, "mining_limit") then
                                if not R.travel_clear(memory, idle[1], target, "gather") then break end
                                local u = take()
                                R.send_to_gather(memory, u.id, target)
                                wanted = wanted - 1
                            else
                                target = R.find_farm(view, memory, needs_drop, near, idle[1])
                            end
                        end
                    end
                    bushes(true, true)
                    if wanted > 0 then
                        -- the idle farms
                        for _, f in ipairs(R.farms(memory, true, math.min(wanted, #idle))) do
                            local u = idle[1]
                            if u == nil then break end
                            if R.travel_clear(memory, u, f, "gather") then
                                take()
                                R.send_to_gather(memory, u.id, {id = f.id, kind = "food"})
                                wanted = wanted - 1
                            end
                        end
                    end
                    if wanted > 0 then
                        for _, a in ipairs(R.find_mines(view, memory, math.min(wanted, #idle), true)) do
                            local u = idle[1]
                            if u ~= nil and ai.reach(u.x, u.y, a.x, a.y) and R.travel_clear(memory, u, a, "gather") then
                                take()
                                R.send_to_gather(memory, u.id, a)
                                wanted = wanted - 1
                            end
                        end
                    end
                    if wanted > 0 then
                        bushes(false, true)
                    end
                    if wanted > 0 then
                        bushes(false, false)
                    end
                    if wanted > 0 then
                        for _, a in ipairs(R.find_mines(view, memory, math.min(wanted, #idle), false)) do
                            local u = idle[1]
                            if u ~= nil and ai.reach(u.x, u.y, a.x, a.y) and R.travel_clear(memory, u, a, "gather") then
                                take()
                                R.send_to_gather(memory, u.id, a)
                                wanted = wanted - 1
                            end
                        end
                    end
                    if wanted > 0 and not rm.uses_fishing then
                        -- the unfinished farms: the citizens build them
                        for _, f in ipairs(R.farms(memory, false, math.min(wanted, #idle))) do
                            local u = idle[1]
                            if u == nil then break end
                            if R.travel_clear(memory, u, f, "gather") and B().builder_clear(memory, u, f)
                                    and R.send_crew(memory, {u.id}, ai.repair, f.id) == "ok" then
                                take()
                                wanted = wanted - 1
                            end
                        end
                    end
                    if wanted > 0 and fishes(view, memory) then
                        for _, b in ipairs(boats) do
                            local dock = R.nearest_dock(b)
                            if dock == nil then
                                break
                            end
                            local fish = R.find_fish(memory, dock, b)
                            if fish == nil then
                                break
                            end
                            R.send_to_gather(memory, b.id, fish)
                            b.sent = true
                        end
                        local left = {}
                        for _, b in ipairs(boats) do
                            if not b.sent then
                                left[#left + 1] = b
                            end
                        end
                        boats = left
                    end
                elseif r == "wood" then
                    local target = R.find_forest_target(view, memory, wanted, idle[1])
                    if target ~= nil then
                        local n = math.min(wanted, #idle)
                        while n > 0 and #idle > 0 do
                            if not R.travel_clear(memory, idle[1], target, "gather") then break end
                            local u = take()
                            if R.send_to_gather(memory, u.id, target) and u.released then
                                log_wood_order(rm, u, target, "demand")
                            end
                            n = n - 1
                        end
                    end
                else
                    local target = R.find_resource_target(view, memory, r, idle[1], true)
                    local n = math.min(wanted, #idle)
                    while target ~= nil and n > 0 and #idle > 0 do
                        if R.gatherers(target.id) < T.b(memory, "mining_limit") then
                            if not R.travel_clear(memory, idle[1], target, "gather") then break end
                            local u = take()
                            R.send_to_gather(memory, u.id, target)
                            n = n - 1
                        else
                            target = R.find_resource_target(view, memory, r, idle[1], true)
                        end
                    end
                    -- RequestFerry: wanted (or the island expansion due) on a water map, the resource's first target with
                    -- no unit's reach test; the idle citizens of the town's land that cannot walk to it are ferried
                    if (wanted > 0 or F().due(view, memory)) and F().water_map(memory) and #idle > 0 then
                        local far = R.find_resource_target(view, memory, r, nil, true)
                        local tx, ty = R.town(view)
                        if far ~= nil and tx ~= nil then
                            local stranded = {}
                            for _, u in ipairs(idle) do
                                if ai.reach(tx, ty, u.x, u.y) and not ai.reach(u.x, u.y, far.x, far.y) then
                                    stranded[#stranded + 1] = u
                                end
                            end
                            if #stranded > 0 and F().request(view, memory, stranded, far) then
                                local keep = {}
                                for _, u in ipairs(idle) do
                                    if not F().busy(memory, u.id) then
                                        keep[#keep + 1] = u
                                    end
                                end
                                idle = keep
                            end
                        end
                    end
                end
            end
        end
        if #idle > 0 then
            assign_idle_gatherers(view, memory, idle)
        end
    end
    -- AssignIdleBoats
    for _, b in ipairs(boats) do
        local dock = R.nearest_dock(b)
        if dock ~= nil then
            local fish = R.find_fish(memory, dock, b)
            if fish ~= nil then
                R.send_to_gather(memory, b.id, fish)
            elseif b.action == "idle" then
                -- New (AI_RESEARCH 8.89; DEVIATION, fog): no fish known, the boat explores the water (the scout)
                ai.explore({b.id})
                R.touch(b.id)
            end
        end
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- New (AI_RESEARCH 8.89): the Stone Age dock and its scout boat

-- From the Stone Age, on any map with water, a dock when the player has none (built or unfinished) and none is
-- queued, once a dock site is known; checked every 30 s. The classic's dock comes from the building counts (the
-- first military buildings, which the managers' rotation leaves off for long stretches) or from the coast's boats
-- (fish known near the town). DEVIATION (fog): the classic reads the map's fish from the start; the port knows only
-- what it has explored, and nothing explores the water before a dock and a boat exist.
-- With a dock built, no fishing boat and none requested or being made, while no fish is known to work (fishes),
-- one boat is requested: the scout. An idle boat with no fish to go to explores (AssignIdleBoats above), as an
-- idle citizen with nothing known to gather does (assign_idle_gatherers).
local DOCK_CHECK_MS = 30000

local function dock_check(view, memory)
    local rm = R.state(memory)
    if view.time < (rm.next_dock_check or 0) then
        return
    end
    rm.next_dock_check = view.time + DOCK_CHECK_MS
    if view.era < ERA.stone or memory.t.waterless then
        return
    end
    local tech = U().class_tech(view, C.dock)
    if tech == nil or tech.obsolete or not tech.available or view.epoch < tech.epoch then
        return
    end
    if #ai.units{type = C.dock} == 0 then
        if not B().is_queued(memory, C.dock) and #B().water_sites(view, memory) > 0 then
            B().queue(view, memory, C.dock, false, true)
            print("classic_lua dock.stone queue")
        end
        return
    end
    if #ai.units{type = C.dock, built = true} == 0 or fishes(view, memory) then
        return
    end
    local boat = T.fishing_boat_class(view.era)
    if view.boats == 0 and not U().is_requested(memory, boat) and not U().in_production(view, boat) then
        U().request(view, memory, boat, 1)
        print("classic_lua dock.stone scout")
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- New (AI_RESEARCH 8.97): the island food. On Large Islands the food fell from about 114 a minute (40-60 min) to 59
-- (75-90 min): the forage bushes of the small island run out at 60-80 minutes, the granary (whose foundations are the
-- farms) waited for the building counts' rotation (a median 78 minutes, 20 after the Copper Age), the boats were
-- requested only while idle citizens were being assigned and then waited behind the epoch's reserve (a town had a dock
-- and no boat all game; units.lua can_afford now pays the island's boats, granary and farms from the stock), a dock
-- stood with its first boat queued for 50 minutes, and the coast's boats counted only the fish within 30 tiles of the
-- town, so the boats worked the fish by the first dock out and then sailed 20-30 tiles to the next. On island and
-- planets maps, every 30 s from the Stone Age:
--  - a stuck dock replaced (island_stuck_docks below);
--  - the boats: with a dock built and fish to work (fishes), one more boat requested while the boats (every fishing
--    class), requested or being made, are fewer than the coast's boats wanted (EECPRMRequestBoats' count);
--  - a second dock: while the fish within FISH_NEAR tiles of the docks hold less than FISH_LOW, a dock at the
--    nearest placeable site of the town's land within 8 tiles of the explored fish with the most food left within
--    FISH_NEAR of it (FISH_RICH at least, more than FISH_NEAR tiles from every dock), DOCKS_MAX docks at most;
--  - the granary: from the epoch of the farms, with no granary (built or not) and none queued, when the forage
--    bushes left on the town's land hold less than BUSH_LOW food.
-- DEVIATION (fog): the fish and bushes are the explored ones.
local ISLAND_FOOD_MS = 30000
local FISH_NEAR, FISH_LOW, FISH_RICH, DOCKS_MAX, BUSH_LOW = 12, 1500, 1800, 3, 3000

local function island_boats(view, memory)
    if #ai.units{type = C.dock, built = true} == 0 or not fishes(view, memory) then
        return
    end
    local boat = T.fishing_boat_class(view.era)
    local um = U().state(memory)
    local wanted = M.coast_boats_wanted(view, memory)
    if (um.waiting[boat] or 0) == 0 and not U().in_production(view, boat) and view.boats < wanted then
        U().request(view, memory, boat, 1)
    end
end

local function island_dock(view, memory)
    local docks = {}
    for _, id in ipairs(ai.units{type = C.dock}) do
        local u = R.unit(id)
        if u ~= nil then
            docks[#docks + 1] = u
        end
    end
    if #docks == 0 or #docks >= DOCKS_MAX or B().is_queued(memory, C.dock) then
        return
    end
    for _, d in ipairs(docks) do
        if not d.built then
            return
        end
    end
    local fish = {}
    for _, id in ipairs(R.state(memory).fish) do
        local u = R.unit(id)
        if u ~= nil and (u.amount or 0) > 0 then
            fish[#fish + 1] = u
        end
    end
    local near, r2 = 0, FISH_NEAR * FISH_NEAR
    for _, u in ipairs(fish) do
        for _, d in ipairs(docks) do
            if R.d2(u.x, u.y, d.x, d.y) <= r2 then
                near = near + u.amount
                break
            end
        end
    end
    if near >= FISH_LOW then
        return
    end
    -- the fish with the most food within FISH_NEAR of it, away from the docks (ties: the lower id)
    local best, bs
    for _, u in ipairs(fish) do
        local free = true
        for _, d in ipairs(docks) do
            if R.d2(u.x, u.y, d.x, d.y) <= r2 then
                free = false
                break
            end
        end
        if free then
            local sum = 0
            for _, v in ipairs(fish) do
                if R.d2(u.x, u.y, v.x, v.y) <= r2 then
                    sum = sum + v.amount
                end
            end
            if sum >= FISH_RICH and (bs == nil or sum > bs or (sum == bs and u.id < best.id)) then
                best, bs = u, sum
            end
        end
    end
    if best == nil then
        return
    end
    local tx, ty = R.town(view)
    for _, s in ipairs(ai.water_sites(best.x, best.y, {max = 16})) do
        local x, y = s[1], s[2]
        if R.d2(x, y, best.x, best.y) > 64 then
            break
        end
        local apart = true
        for _, d in ipairs(docks) do
            if R.d2(x, y, d.x, d.y) <= 75 then
                apart = false
            end
        end
        if apart and tx ~= nil and ai.reach(tx, ty, x, y) and ai.can_place(C.dock, x, y) and not R.enemy_near(x, y)
                and not B().stalled_site(view, memory, C.dock, x, y) then
            B().queue(view, memory, C.dock, true, false, x, y)
            print(string.format("classic_lua dock.fish queue at=%d,%d fish=%d near=%d", x, y, bs, near))
            return
        end
    end
end

local function island_granary(view, memory)
    if R.state(memory).uses_fishing or #ai.units{type = C.granary} > 0 or B().is_queued(memory, C.granary) then
        return
    end
    local farm = memory.civ ~= nil and memory.civ.farm_type or C.farm
    local tech = U().class_tech(view, farm)
    if tech == nil or tech.obsolete or not tech.available or view.epoch < tech.epoch then
        return
    end
    local tx, ty = R.town(view)
    if tx == nil then
        return
    end
    local left = 0
    for _, id in ipairs(ai.resources{kind = "food"}) do
        local u = R.unit(id)
        if u ~= nil and u.type == C.forage_bush and (u.amount or 0) > 0 and ai.reach(tx, ty, u.x, u.y) then
            left = left + u.amount
            if left >= BUSH_LOW then
                return
            end
        end
    end
    B().queue(view, memory, C.granary, false, true)
    print(string.format("classic_lua granary.island queue bushes=%d", left))
end

-- a dock that has been making a unit for DOCK_STUCK_MS while no unit of that category came out (a fishing boat takes
-- 30 s) cannot let its ships out (a Large Islands dock stood on a shore whose water the new ship could not reach, its
-- boat queued for 50 minutes): it is deleted and its site never used again (build.lua's stalls, forever);
-- dock_check and island_dock build the next
local DOCK_STUCK_MS = 300000

local function island_stuck_docks(view, memory)
    local rm = R.state(memory)
    rm.dock_prod = rm.dock_prod or {}
    local seen = {}
    local tree = U().tree(view)
    for _, id in ipairs(ai.units{type = C.dock, built = true}) do
        local u = R.unit(id)
        local t = u ~= nil and u.producing ~= nil and tree.byId[u.producing] or nil
        if t ~= nil and t.makes ~= nil then
            seen[id] = true
            -- (by the class's category: a unit made is upgraded at once to the epoch's class of it)
            local k = ai.class(t.makes)
            local made = #ai.units{category = k ~= nil and k.category or "ship"}
            local p = rm.dock_prod[id]
            -- (at the population cap the engine holds the unit back: no fault of the dock's)
            local full = view.population + 2 >= view.population_cap
            if p == nil or p.item ~= u.producing or made ~= p.made or full then
                rm.dock_prod[id] = {item = u.producing, made = made, t = view.time}
            elseif view.time - p.t >= DOCK_STUCK_MS then
                rm.dock_prod[id] = nil
                B().forbid_site(memory, C.dock, u.x, u.y)
                ai.delete({id})
                print(string.format("classic_lua dock.stuck at=%d,%d item=%s", u.x, u.y, t.makes))
            end
        end
    end
    for _, id in ipairs(ai.keys(rm.dock_prod)) do
        if not seen[id] then
            rm.dock_prod[id] = nil
        end
    end
end

local function island_food(view, memory)
    local rm = R.state(memory)
    if view.time < (rm.next_island_food or 0) then
        return
    end
    rm.next_island_food = view.time + ISLAND_FOOD_MS
    if view.era < ERA.stone or not F().water_map(memory) then
        return
    end
    island_stuck_docks(view, memory)
    island_boats(view, memory)
    island_dock(view, memory)
    island_granary(view, memory)
end

-- ---------------------------------------------------------------------------------------------------------------
-- Update

function M.update(view, memory)
    local rm = R.state(memory)
    if not rm.init then
        R.refresh_resources(view, memory)
        rm.next_fish_boat = view.time + 30000
        rm.next_wanted = view.time + 5000
        rm.next_assign = view.time + 10000
        rm.next_check = view.time + 15000
        rm.init = true
    end
    R.spend_income(view, memory)
    dock_check(view, memory)
    if memory.spears and view.era == ERA.stone then
        require("classic_lua.spears").boats(view, memory, M.coast_boats_wanted)
    end
    island_food(view, memory)
    F().step(view, memory)
    settlement_for(view, memory)
    if view.time >= rm.next_wanted then
        update_wanted(view, memory)
        rm.next_wanted = view.time + 5000
    end
    if view.time >= rm.next_assign then
        assign_gatherers(view, memory)
        rm.next_assign = view.time + 10000
    end
    if view.time >= rm.next_check then
        -- (the port's fog: the centres and the game grow with what is explored)
        R.update_groups(view, memory)
        R.refresh_resources(view, memory)
        rm.next_check = view.time + 15000
    end
    -- the danger zones expire after 30 s
    if rm.danger ~= nil then
        for k = #rm.danger, 1, -1 do
            if view.time - rm.danger[k].t > 30000 then
                table.remove(rm.danger, k)
            end
        end
    end
end

return M
