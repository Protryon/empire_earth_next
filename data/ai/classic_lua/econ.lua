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
local D = require("classic_lua.dispatch")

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
            if u ~= nil and (u.amount or 0) > 0 and R.d2(u.x, u.y, tx, ty) <= HUNT_RANGE * HUNT_RANGE
                    and R.hunt_allowed(memory, u) then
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
            local ok = R.d2(u.x, u.y, tx, ty) <= R.FISHING_RADIUS2
            for k = 1, #docks do
                if ok then
                    break
                end
                ok = R.d2(u.x, u.y, docks[k].x, docks[k].y) <= R.FISHING_RADIUS2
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
                    -- Use the same danger and cover checks as job selection. Counting
                    -- unreachable gold can leave surplus workers chopping wood.
                    local u = R.unit(id)
                    if u ~= nil and u.kind ~= nil and (which == nil or u.kind == which)
                        and (not untapped or u.untapped ~= false)
                        and not D.mining_risk(memory, u) and D.mine_ready(memory, u) then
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

-- A crowded metal patch can have room for a settlement without
-- room for the margin used by find_site. Keep the whole footprint
-- clear and its center close enough to serve the mine.
local function mine_drop(view, memory, class, target, radius, usable)
    if not memory.spears or view.era < ERA.stone
            or (target.kind ~= "iron" and target.kind ~= "gold")
            or R.site_budget_spent() or R.gatherers(target.id) < 5
            or not U().hire_for_jobs(memory) or R.drop_near(target.x, target.y, 3) then return end
    local tx, ty = R.town(view)
    if not tx or R.enemy_near(target.x, target.y) or R.danger_at(memory, target.x, target.y) then return end
    local groups = require("lib.groups")
    if groups.over_share(700) then return end
    local half = (R.class_of(class).size or 1) // 2
    local reach = math.min(radius, 3 + half)
    local sites = {}
    for dx = -reach, reach do
        for dy = -reach, reach do
            local x, y = target.x + dx - half, target.y + dy - half
            local d = dx * dx + dy * dy
            if d > 0 and d <= reach * reach and x >= 0 and y >= 0
                    and R.d2(target.x, target.y, x, y) <= radius * radius then
                sites[#sites+1] = {x=x, y=y, distance=d, home=R.d2(tx, ty, x, y)}
            end
        end
    end
    table.sort(sites, function(a, b)
        if a.distance ~= b.distance then return a.distance < b.distance end
        if a.home ~= b.home then return a.home < b.home end
        if a.x ~= b.x then return a.x < b.x end
        return a.y < b.y
    end)
    local build = B()
    for _, site in ipairs(sites) do
        if groups.over_share(750) then return end
        local x, y = site.x, site.y
        if usable(x, y) and ai.can_place(class, x, y) and build.drop_footprint_fits(class, x, y)
                and ai.reach(tx, ty, x, y) and not R.enemy_near(x, y)
                and not R.danger_at(memory, x, y) and not build.blocks_cutters(view, memory, class, x, y) then
            print(string.format("classic_lua bins.gap id=%d patch=%d,%d site=%d,%d d=%d",
                target.id, target.x, target.y, x, y, site.distance))
            return x, y
        end
    end
end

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
                if ok then
                    if target.kind ~= "wood" or not B().blocks_cutters(view, memory, class, ax, ay) then return true end
                    blocked = blocked or {}
                    blocked[ax .. "," .. ay] = true
                    return false
                end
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
    if align then return mine_drop(view, memory, class, target, radius, usable) end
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
            D.needs(view).develop = true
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
    -- The scout can reach a contested mine before the town claim
    -- grows that far. Open jobs out to the normal dispatch limit.
    -- Dispatch still checks the individual walk before assigning it.
    if view.opening_mines then
        for _, centre in ipairs(rm.centres) do
            if not centre.active then
                for _, id in ipairs(centre.u) do
                    local ore = R.unit(id)
                    if ore and (ore.kind == "iron" or ore.kind == "gold") and (ore.amount or 0) > 0
                            and (R.in_claim(view, memory, ore.x, ore.y)
                                or R.d2(tx, ty, ore.x, ore.y) <= D.MINE_RADIUS^2)
                            and not R.enemy_near(ore.x, ore.y)
                            and not R.danger_at(memory, ore.x, ore.y) and ai.reach(tx, ty, ore.x, ore.y)
                            and not R.tower_risk(memory, {x=tx, y=ty}, ore, true) then
                        centre.active = true
                        break
                    end
                end
            end
        end
    end
    if not view.epoch_shortage then return end
    for _, r in ipairs({"stone", "gold", "iron"}) do
        if view.epoch_shortage[r] and M.gather_capacity(view, memory, r) <= 0 then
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

-- Work towards one in four on iron and one in five on gold. Use
-- unallocated labor first. Leave all food jobs, up to three stone
-- workers and eight woodcutters alone. Either metal can already be
-- above its minimum when the ordinary spending plan needs it.
function M.staff_metals(wanted, room, gatherers, left)
    for _, metal in ipairs({"iron", "gold"}) do
        local goal = math.min(room[metal], gatherers // (metal == "iron" and 4 or 5))
        local need = goal - wanted[metal]
        if need > 0 then
            local extra = math.min(need, math.max(left, 0))
            left = left - extra
            for _, r in ipairs({"stone", "wood"}) do
                local keep = r == "stone" and 3 or 8
                local n = math.min(need - extra, math.max(0, wanted[r] - keep))
                wanted[r] = wanted[r] - n
                extra = extra + n
            end
            wanted[metal] = wanted[metal] + extra
        end
    end
    return left
end

-- EECPRMSplitByDemand: half the personality's floors first, the rest by the shortfall (demand less stock) plus a
-- quarter of the demand, capped by the capacity; what the caps leave goes to the heaviest with room
local function split_by_demand(view, memory)
    local rm = R.state(memory)
    activate_needed(view, memory)
    local gatherers = R.total_gatherers(rm)
    local tiers = view.demand
    local nofood = R.automatic_fields(memory)
    local plan = tiers[1].food + tiers[2].food + tiers[3].food
    local local_only = not nofood and R.local_hunts(view, memory, plan)
    if (rm.local_hunts or false) ~= local_only then
        print(string.format("classic_lua hunt.local active=%d stock=%d plan=%d",local_only and 1 or 0,view.stock.food,plan))
        rm.local_hunts = local_only
    end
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
        if view.opening_mines then
            left = M.staff_metals(wanted, room, gatherers, left)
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
        wanted = require("classic_lua.spears").wanted(gatherers, view.opening_food)
    end
    rm.wanted = wanted
    D.needs(view).employment = {workers=gatherers, vacancies=vacancies, food_short=food_short, log=log_demand}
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
                    if R.automatic_fields(memory) then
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
        local weights = view.army_weights or {}
        for _, r in ipairs(RES) do
            local w = rm.wanted[r]
            local stock = view.stock[r]
            if stock > p.surplus then
                w = (w * p.surplus_cut_k + 500) // 1000
            elseif stock < p.low_stock then
                local floor = ((p.floor_k[r] + (weights[r] or 0)) * gatherers + 500) // 1000
                if r == "food" and R.automatic_fields(memory) then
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

-- A worker stays on the current job until the engine accepts the stop.
-- Release the placement, trip and cached record together so the next
-- assignment in this pass can see the newly available place.
local function stop_worker(memory, rm, id, u)
    local code, _, sent = R.return_crew(memory, {id})
    if code ~= "ok" or sent ~= 1 then return false end
    R.touch(id)
    R.add_idle(rm, id)
    u.action = "idle"
    return true
end

local function rebalance(view, memory, records)
    local rm = R.state(memory)
    for id, u in pairs(records) do
        if u.action == "build" and u.target ~= nil then
            local b = R.unit(u.target)
            if b == nil or (b.built and (b.hp or 0) >= (b.hp_max or 0)) then
                stop_worker(memory, rm, id, u)
            end
        end
    end
    -- Count open jobs before releasing anybody. A stopped worker joins
    -- the idle list immediately, so count free hands again after a stop.
    local short = 0
    for _, r in ipairs(RES) do
        short = short + math.max(0, rm.wanted[r] - #rm.lists[r])
    end
    if short == 0 then
        return
    end
    local function crew_available()
        if #rm.lists.idle < short then return false end
        local n = 0
        for _, id in ipairs(rm.lists.idle) do
            local u = records[id]
            if u and u.category == "citizen" and u.inside == nil and u.action == "idle"
                    and D.can_join(id, "gather") and not F().busy(memory, id) then
                n = n + 1
                if n >= short then return true end
            end
        end
        return false
    end
    local moves, max = 0, memory.t.personality.moves_per_cycle or 0
    local cutters
    for _, r in ipairs(RES) do
        local keep_food = memory.spears and view.era == ERA.prehistoric and r == "food"
        local list = rm.lists[r]
        local k, offered = #list, 0
        while k > 0 and not keep_food and moves < max and #list - offered > rm.wanted[r] + 1 do
            if r == "stone" and view.quarry_floor and #rm.lists[r] <= view.quarry_floor then
                print(string.format("classic_lua quarry.keep assigned=%d wanted=%d stock=%d",
                    #rm.lists[r],rm.wanted[r],view.stock.stone))
                break
            end
            if r == "wood" and (rm.ashore or rm.cutting) then
                -- Keep the exit crew cutting and let coastal workers get clear.
                local cutoff = view.time + R.SHORE_REST_MS - R.SHORE_WALK_MS
                while k > 0 and ((rm.ashore and (rm.ashore[list[k]] or 0) > cutoff)
                        or R.clearing_exit(rm, records[list[k]])) do
                    k = k - 1
                end
                if k == 0 then break end
            end
            local id = list[k]
            local u = records[id]
            if u == nil or u.category == "boat" or u.action == "build" then
                break
            end
            -- Keep an accepted trip to a mine when idle citizens can
            -- cover every shortage. Waiting at a full mine is different.
            if (r == "gold" or r == "iron") and memory.spears and (view.era or 0) >= ERA.copper
                    and U().hire_for_jobs(memory) and rm.mine_orders and rm.mine_orders[id]
                    and u.inside == nil and not u.waiting and (u.action == "move" or u.action == "gather" and u.target == rm.mine_orders[id])
                    and crew_available() then
                print(string.format("classic_lua miners.kept id=%d patch=%d action=%s idle=%d demand=%d",
                    id, rm.mine_orders[id], u.action, #rm.lists.idle, short))
                break
            end
            -- Keep this only on the current scan's worker record.
            -- A miner can move to wood in either assignment pass.
            local released
            if (r == "gold" or r == "iron") and u.action == "gather" and u.target then
                local site = R.unit(u.target)
                if site and site.kind == r then
                    local wood = rm.lists.wood
                    local last = records[wood[#wood]]
                    released = {kind=r, crew=#rm.lists[r], wood=#wood, tail=last and last.action or "none"}
                end
            end
            -- A missing miner or farmer need not have a reachable
            -- vacancy. Let a productive cutter take a real job on
            -- this pass without interrupting the current trip first.
            if r == "wood" and memory.spears and view.era >= ERA.copper and U().hire_for_jobs(memory)
                    and not u.inside and not u.waiting and not F().busy(memory, id)
                    and (u.action == "gather" and u.target and R.gather_kind(u) == "wood"
                        or u.action == "move" and view.era >= ERA.bronze and R.walking_to_wood(id)) then
                cutters = cutters or {}
                cutters[#cutters+1] = u
                u.cutting = true
                offered = offered + 1
            else
                if not stop_worker(memory, rm, id, u) then break end
                u.released = released
            end
            k = k - 1
            moves = moves + 1
        end
    end
    return cutters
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
    -- Large reserves make an extra walk to the forest expendable. Keep
    -- working crews and explicit wood demand. Only limit fallback jobs.
    local wood_limit
    if memory.spears and view.era >= ERA.bronze and view.stock.wood >= 10000 and U().hire_for_jobs(memory) then
        wood_limit = math.max(memory.t.personality.wood_slots, rm.wanted.wood)
    end
    -- Keep recently recalled cutters available for other jobs. Only
    -- skip surplus wood trips while the stock and crew are sufficient.
    if rm.ashore then
        for id, until_ms in pairs(rm.ashore) do
            if view.time >= until_ms then rm.ashore[id] = nil end
        end
        if not next(rm.ashore) then rm.ashore = nil end
    end
    local covered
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
                if wood_limit and #rm.lists.wood >= wood_limit then
                    if not rm.wood_pause then
                        print(string.format("classic_lua wood.pause worker=%d stock=%d crew=%d want=%d limit=%d",
                            u.id, view.stock.wood, #rm.lists.wood, rm.wanted.wood, wood_limit))
                        rm.wood_pause = true
                    end
                    pause = true
                elseif rm.ashore and rm.ashore[u.id] and view.stock.wood >= R.SHORE_WOOD and #rm.lists.wood >= rm.wanted.wood then
                    pause = true
                else
                    res, pause = R.find_forest_target(view, memory, 1, u)
                end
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
        -- One spare worker may wait under an existing tower when
        -- fallback wood trips are paused. Keep early scouting with the dog.
        if not sent and pause and wood_limit and not covered then
            covered = D.cover_idle(view, memory, u)
        elseif not sent and not pause and u.action ~= "explore"
                and not (memory.spears and view.era == ERA.prehistoric) then
            D.explore_idle(view, memory, u)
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

-- A worker can be cut off from a herd even when the town has a route.
-- Leave skipped citizens in order for the next job. Bound the extra
-- route checks for the whole pass, including on maps with many herds.
local function hunt(view, memory, idle, wanted, near)
    local extra = IDLE_A_PASS
    for _, target in ipairs(R.find_mines(view, memory, math.min(wanted, #idle), near)) do
        for i = 1, math.min(#idle, 1 + extra) do
            if i > 1 then extra = extra - 1 end
            local u = idle[i]
            if ai.reach(u.x, u.y, target.x, target.y) then
                if R.travel_clear(memory, u, target, "gather") then
                    table.remove(idle, i)
                    if R.send_to_gather(memory, u.id, target) then wanted = wanted - 1 end
                end
                break
            end
        end
    end
    return wanted
end

-- A crew on a second island cannot walk to the trees by the
-- capital. Look for wood near its own completed drop sites once
-- higher priority jobs have been offered.
local function wood_at_outpost(memory, worker)
    if R.danger_at(memory, worker.x, worker.y) then return end
    local drops = {}
    for _, d in ipairs(R.drops(false)) do
        if d.built and R.d2(worker.x, worker.y, d.x, d.y) <= 18^2
                and ai.reach(worker.x, worker.y, d.x, d.y)
                and not R.danger_at(memory, d.x, d.y) then
            drops[#drops+1] = d
        end
    end
    if #drops == 0 then return end
    local best, score
    for _, id in ipairs(ai.resources{kind="wood", near={worker.x,worker.y,16}, limit=15}) do
        local tree = R.unit(id)
        local crew = R.gatherers(id)
        if tree and (tree.amount or 0) > 0 and crew < 3 and ai.reach(worker.x, worker.y, tree.x, tree.y)
                and not R.danger_at(memory, tree.x, tree.y) then
            local walk = R.d2(worker.x, worker.y, tree.x, tree.y)
            for _, d in ipairs(drops) do
                local haul = R.d2(tree.x, tree.y, d.x, d.y)
                local cost = walk + haul + crew*12
                if haul <= 16^2 and (not score or cost < score)
                        and R.travel_clear(memory, worker, tree, "gather", true) then
                    best, score = tree, cost
                end
            end
        end
    end
    return best
end

local function staff_outposts(view, memory, idle)
    if not memory.t.island or memory.t.deathmatch or memory.t.planets or view.era < ERA.copper
            or not view.income or (view.income.wood or 0) > 150 or view.stock.wood > 5000 then return end
    local tx, ty = R.town(view)
    if not tx then return end
    local groups = require("lib.groups")
    local attempts, sent = 0, 0
    for i = #idle, 1, -1 do
        if attempts >= 10 or sent >= 6 or groups.over_share(550) then break end
        local w = idle[i]
        if w.action == "idle" and D.can_join(w.id, "gather") and not ai.reach(tx, ty, w.x, w.y) then
            attempts = attempts + 1
            local tree = wood_at_outpost(memory, w)
            if tree and R.send_to_gather(memory, w.id, tree) then
                sent = sent + 1
                D.claim_crew({w.id}, "gather", tree.id)
                table.remove(idle, i)
                print(string.format("classic_lua timber.job worker=%d tree=%d from=%d,%d to=%d,%d",
                    w.id, tree.id, w.x, w.y, tree.x, tree.y))
            end
        end
    end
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
    D.review_scouts(memory, records, view.time)
    local cutters = rebalance(view, memory, records)
    -- the listed gatherers that gather something else are moved to its list (the theMoved pass); idle ones collected
    local idle, boats = {}, {}
    -- Only compare consecutive employment scans. A launch, retreat
    -- or normal fishing trip lets the previous order expire.
    local fishing = rm.fishing_orders
    rm.fishing_orders = nil
    local function send_boat(b, fish)
        if R.send_to_gather(memory, b.id, fish) and memory.spears then
            rm.fishing_orders = rm.fishing_orders or {}
            rm.fishing_orders[b.id] = {site=fish.id, left=fish.amount, x=b.x, y=b.y}
        elseif b.gun then
            R.break_trip(b, b.gun)
        end
    end
    for _, key in ipairs({"idle", "food", "wood", "stone", "gold", "iron"}) do
        local list = rm.lists[key]
        for k = #list, 1, -1 do
            local u = records[list[k]]
            local kind = u and u.gathers and R.gather_kind(u)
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
                    if not leaving and not (memory.boat_escape and memory.boat_escape[id]) then
                        local trip = fishing and fishing[id]
                        u.gun = memory.spears and R.fishing_threat(u)
                        if not u.gun and trip and key == "idle" and R.continue_fishing(u, trip) then
                            rm.fishing_orders = rm.fishing_orders or {}
                            rm.fishing_orders[id] = trip
                        elseif key == "idle" or u.gun then
                            boats[#boats + 1] = u
                        end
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
    if memory.spears and U().hire_for_jobs(memory) then
        -- A single idle scan is ordinary between jobs. Revisit a
        -- worker who still has no job on the same tile next time.
        local previous = rm.idle_tiles or {}
        rm.idle_tiles = {}
        for i = #idle, 1, -1 do
            local worker = idle[i]
            if worker.action == "idle" and D.can_join(worker.id, "gather") then
                local old = previous[worker.id]
                local site
                if old and old.x == worker.x and old.y == worker.y then
                    R.check_cutter(rm, worker, old.time)
                    site = R.clear_exit(memory, worker)
                end
                if site then
                    D.claim_crew({worker.id}, "gather", site)
                    table.remove(idle, i)
                else
                    rm.idle_tiles[worker.id] = {x=worker.x, y=worker.y, time=view.time}
                end
            end
        end
    end
    if memory.spears and view.era == ERA.prehistoric then
        require("classic_lua.spears").home(view, memory, ids, records, idle)
    end
    -- Give surplus cutters first choice of a real vacancy. Leave
    -- idle workers available to build and fill unfinished plots.
    if cutters then
        for i = #cutters, 1, -1 do table.insert(idle, 1, cutters[i]) end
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
                if r == "food" and fishes(view, memory) then D.needs(view).fishing = #boats end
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
                    if wanted > 0 then wanted = hunt(view, memory, idle, wanted, true) end
                    if wanted > 0 then
                        bushes(false, true)
                    end
                    if wanted > 0 then
                        bushes(false, false)
                    end
                    if wanted > 0 then wanted = hunt(view, memory, idle, wanted, false) end
                    if wanted > 0 and not rm.uses_fishing then
                        -- the unfinished farms: the citizens build them
                        for _, f in ipairs(R.farms(memory, false, math.min(wanted, #idle))) do
                            local i = 1
                            while idle[i] and idle[i].cutting do i = i + 1 end
                            local u = idle[i]
                            if not u then break end
                            if R.travel_clear(memory, u, f, "gather") and B().builder_clear(memory, u, f) then
                                local needs = D.needs(view)
                                needs.fields = needs.fields or {}
                                needs.fields[#needs.fields+1] = {worker=u.id, field=f.id}
                                table.remove(idle, i)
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
                            local fish = R.find_fish(memory, dock, b, fishing and fishing[b.id])
                            if fish == nil then
                                break
                            end
                            send_boat(b, fish)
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
                                if not u.cutting and ai.reach(tx, ty, u.x, u.y) and not ai.reach(u.x, u.y, far.x, far.y) then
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
        if cutters then
            for i = #idle, 1, -1 do
                if idle[i].cutting then table.remove(idle, i) end
            end
        end
        if #idle > 0 then staff_outposts(view, memory, idle) end
        if #idle > 0 then assign_idle_gatherers(view, memory, idle) end
    end
    -- AssignIdleBoats
    for _, b in ipairs(boats) do
        local dock = R.nearest_dock(b)
        if dock ~= nil then
            local fish, danger = R.find_fish(memory, dock, b, fishing and fishing[b.id])
            if fish ~= nil then
                send_boat(b, fish)
            elseif b.gun then
                R.break_trip(b, b.gun)
            elseif b.action == "idle" and not danger then
                if memory.spears then
                    R.look_for_fish(rm, b)
                else
                    ai.explore({b.id})
                    R.touch(b.id)
                end
            end
        elseif b.gun then
            R.break_trip(b, b.gun)
        end
    end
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
        if memory.spears and view.era == ERA.prehistoric and U().hire_for_jobs(memory) then
            -- Allow a complete round for civilization choices before
            -- the first move. Forecast demand on the same turn as work.
            rm.opening = view.time
            rm.next_wanted, rm.next_assign = view.time + 1500, view.time + 1500
        end
        rm.next_check = view.time + 15000
        rm.init = true
    end
    F().step(view, memory)
    if view.time >= rm.next_wanted then
        update_wanted(view, memory)
        rm.next_wanted = view.time + 5000
    end
    if view.time >= rm.next_assign then
        assign_gatherers(view, memory)
        rm.next_assign = view.time + 10000
        if rm.opening then
            -- Keep the original review schedule after this one early pass.
            if view.time < rm.opening + 5000 then rm.next_wanted = rm.opening + 5000 end
            if view.time < rm.opening + 10000 then rm.next_assign = rm.opening + 10000 end
            rm.opening = nil
            print("classic_lua labor.initial")
        end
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

M.fishes = fishes
M.drop_site = drop_site
M.patch_served = patch_served
M.storage_fits = storage_fits

return M
