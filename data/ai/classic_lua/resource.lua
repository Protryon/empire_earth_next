-- EECPResourceManager and EECPResourceCenter in Lua (the classic port; ORIGIN in this folder). The gatherers per
-- resource, the needs ledger and the split of the gatherers over the resources (the original's needs split, or the
-- personality's demand split: economy.demand_split), the finders (the resource centres' mines and bushes, the forest
-- nearest the town, the game, farms, fish), the assignment every 10 s, the settlements at worked centres.
-- require("classic_lua.resource").
--
-- Memory (memory.rm): needs / wanted (by resource name), lists (the gatherers by resource and "idle", ids in order),
-- centres (the resource centres: {u = resource ids, active, x, y}), grouped (resource id -> centre index), mines (the
-- huntable animals), mine_orders (worker id -> accepted mineral target), fish, the timers.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local C = T.C

local M = {}

M.HUNT_RANGE, M.HUNT_SLOTS = 45, 12
M.SHORE_WOOD = 1250
-- Keep surplus jobs on the coast closed longer than the walk to cover.
M.SHORE_REST_MS, M.SHORE_WALK_MS = 180000, 30000

-- Two full forage crews and enough wood to ease off hiring.
M.OPENING_FOOD_WORKERS = 12
function M.food_limited(view, rm)
    return view.stock.wood >= 400 and #rm.lists.food <= M.OPENING_FOOD_WORKERS
end

-- The same decision applies to forage, hunt and ordinary field jobs.
function M.automatic_fields(memory)
    return memory.civ and memory.civ.farm_type == C.robotic_farm
end

M.RES = {"food", "wood", "stone", "gold", "iron"}
local RES = M.RES
local MINERALS = {stone = true, gold = true, iron = true}

-- ---------------------------------------------------------------------------------------------------------------
-- small helpers

local function d2(ax, ay, bx, by)
    local dx, dy = ax - bx, ay - by
    return dx * dx + dy * dy
end
M.d2 = d2

local function remove_value(list, v)
    for k = #list, 1, -1 do
        if list[k] == v then
            table.remove(list, k)
        end
    end
end

-- the per-step caches (not saved): the unit records and the own units by filter, cleared every step (begin_step) and
-- for a unit when it is ordered (touch); the script's charges stay well under the step's budget with them
local sStep = {time = -1, units = {}, lists = {}, memo = {}}

function M.begin_step(view)
    sStep = {time = view.time, units = {}, lists = {}, memo = {}}
end

-- ai.unit through the step's cache (false: known gone)
function M.unit(id)
    local u = sStep.units[id]
    if u == nil then
        u = ai.unit(id) or false
        sStep.units[id] = u
    end
    return u or nil
end

function M.touch(id)
    sStep.units[id] = nil
end

-- ai.units{type = t} through the step's cache (the own units of a class)
function M.of_type(t)
    local l = sStep.lists[t]
    if l == nil then
        l = ai.units{type = t}
        sStep.lists[t] = l
    end
    return l
end

-- a value computed once a step (key -> fn())
function M.memo(key, fn)
    local v = sStep.memo[key]
    if v == nil then
        v = fn()
        sStep.memo[key] = v
    end
    return v
end

-- ai.find_site with a budget of FIND_SITE_MAX calls a step (each a ring search of up to 30 tiles): late in a game the
-- build queue's centre sites tried every centre in one step, and a step passed the 2,000,000-instruction budget at
-- 96 minutes (find_center_site). Past the budget it finds nothing this step (site_budget_spent: the callers that claim
-- more land on no site wait), and the queue tries again at its next update
local FIND_SITE_MAX = 16

function M.find_site(class, x, y, opts)
    local b = M.memo("find_site_budget", function()
        return {n = 0}
    end)
    -- Scoring the eight farm plots costs up to 179,000 instructions
    -- per search. A blocked granary can need nine searches. Leave
    -- time for walls, research and the army, then use the ordinary
    -- site retry on the next building pass.
    if b.n >= FIND_SITE_MAX or (opts and opts.farms and require("lib.groups").over_share(700)) then
        b.n = FIND_SITE_MAX
        b.spent = true
        return nil
    end
    b.n = b.n + 1
    return ai.find_site(class, x, y, opts)
end

function M.site_budget_spent()
    local b = sStep.memo["find_site_budget"]
    return b ~= nil and b.spent == true
end

-- a site search over a list of centres that the step's find_site budget can cut short: fn(entry) -> x, y or nil.
-- Where the budget ran out, the next step's search goes on from that entry (memory: rm.scan[key]); a search that ends
-- (a site, or none in the whole list) starts from the list's first entry the next time. New (AI_RESEARCH 8.88): the
-- granary search tried the same first centres every step and never reached the one with room
function M.scan_sites(memory, key, list, fn)
    local rm = M.state(memory)
    rm.scan = rm.scan or {}
    local n = #list
    if n == 0 then
        rm.scan[key] = nil
        return nil
    end
    local start = rm.scan[key] or 1
    if start > n then
        start = 1
    end
    for k = 0, n - 1 do
        local i = (start - 1 + k) % n + 1
        local x, y = fn(list[i])
        if x ~= nil then
            rm.scan[key] = nil
            return x, y
        end
        if M.site_budget_spent() then
            rm.scan[key] = i
            return nil
        end
    end
    rm.scan[key] = nil
    return nil
end

-- Take one snapshot *before* the first order. The engine can already
-- show that order by the time it returns. Transfer an accepted worker
-- between sites once, even if the same order is refreshed mid-trip.
local function assignments()
    if not sStep.counts then
        local counts, jobs = ai.gatherers(true)
        sStep.counts, sStep.jobs = counts, jobs or {}
    end
    return sStep.counts
end

-- A pathing Move can temporarily hide the Gather order. Read the
-- active job underneath it, ignoring orders still in the queue.
function M.walking_to_wood(id)
    assignments()
    local target = sStep.jobs[id]
    local tree = target and M.unit(target)
    return tree and tree.kind == "wood"
end

function M.gatherers(id)
    return assignments()[id] or 0
end

function M.add_gatherers(id, n)
    local counts = assignments()
    counts[id] = (counts[id] or 0) + n
end

local function assign(worker, site)
    if not sStep.counts then return end
    local old = sStep.jobs[worker]
    if old == site then return end
    if old then M.add_gatherers(old, -1) end
    if site then M.add_gatherers(site, 1) end
    sStep.jobs[worker] = site
end

-- Class lookups count against the group scheduler's work limit. Keep
-- exactly the records already read by this player across a reload.
-- A record from an older save lacks the fields that ai.class has gained
-- since. Read a new field with a default: (c.roles or {}).farm.
local sClass = {}
function M.bind_classes(memory)
    memory.class_cache = memory.class_cache or {}
    sClass = memory.class_cache
end

local function class_of(name)
    local c = sClass[name]
    if c == nil then
        c = ai.class(name) or {}
        sClass[name] = c
    end
    return c
end
M.class_of = class_of

local FAMILY_ANIMAL, FAMILY_FISH = 0x11, 0x12

function M.state(memory)
    local rm = memory.rm
    if rm == nil then
        rm = {needs = {}, wanted = {}, lists = {idle = {}}, centres = {}, grouped = {}, mines = {}, fish = {},
              last_income = {}, init = false, next_wanted = 0, next_assign = 0, next_check = 0, next_fish_boat = 0,
              settle_enabled = false, claim_steps = 0, claim_last = 0, next_group = 0}
        for _, r in ipairs(RES) do
            rm.needs[r] = 0
            rm.wanted[r] = 0
            rm.lists[r] = {}
        end
        memory.rm = rm
    end
    return rm
end

-- the town centre tile (the build manager's mTownCenterTile): the view's
local function town(view)
    if view.town_x == nil or view.town_x < 0 then
        return nil
    end
    return view.town_x, view.town_y
end
M.town = town

-- ---------------------------------------------------------------------------------------------------------------
-- the gatherer lists (AddGatherer / RemoveGatherer / AddIdleGatherer / CitizenLost)

-- A worker can be carrying the last resource while walking to the
-- next one. Use the current gathering target when it identifies a job.
function M.gather_kind(u)
    if not u or u.action ~= "gather" then return end
    local site = u.target and M.unit(u.target)
    if site then
        if site.kind then return site.kind end
        if site.type == C.farm or site.type == C.robotic_farm then return "food" end
    end
    return u.gathers
end

function M.remove_gatherer(rm, id)
    if rm.mine_orders then rm.mine_orders[id] = nil end
    for _, list in pairs(rm.lists) do
        remove_value(list, id)
    end
end

function M.add_gatherer(rm, id, r)
    local list = rm.lists[r]
    for _, v in ipairs(list) do
        if v == id then
            return
        end
    end
    -- The economy can also discover a change of job during its list scan.
    if rm.mine_orders then rm.mine_orders[id] = nil end
    list[#list + 1] = id
end

function M.add_idle(rm, id)
    M.remove_gatherer(rm, id)
    M.add_gatherer(rm, id, "idle")
end

-- Transfer a whole levy in one pass per list. Repeated add_idle calls
-- would scan the full workforce for every citizen joining a large battle.
function M.add_idle_batch(rm, ids)
    if #ids == 0 then return end
    if #ids == 1 then return M.add_idle(rm, ids[1]) end
    local last = {}
    for i, id in ipairs(ids) do
        last[id] = i
        if rm.mine_orders then rm.mine_orders[id] = nil end
    end
    for _, list in pairs(rm.lists) do
        local kept = 0
        for _, id in ipairs(list) do
            if not last[id] then
                kept = kept + 1
                list[kept] = id
            end
        end
        for i = #list, kept + 1, -1 do list[i] = nil end
    end
    local idle = rm.lists.idle
    for i, id in ipairs(ids) do
        if last[id] == i then idle[#idle + 1] = id end
    end
end

-- the gatherers listed: drops the dead; new citizens and boats on the idle list (UnitAdded / AddAllUnits)
function M.refresh_lists(memory)
    local rm = M.state(memory)
    local alive = {}
    local ids = ai.units{category = "citizen"}
    for _, id in ipairs(ai.units{category = "boat"}) do
        ids[#ids + 1] = id
    end
    for _, id in ipairs(ids) do
        alive[id] = true
    end
    local known = {}
    for key, list in pairs(rm.lists) do
        for k = #list, 1, -1 do
            if not alive[list[k]] then
                if rm.mine_orders then rm.mine_orders[list[k]] = nil end
                table.remove(list, k)
            else
                known[list[k]] = true
            end
        end
    end
    for _, id in ipairs(ids) do
        if not known[id] then
            M.add_gatherer(rm, id, "idle")
        end
    end
    return ids
end

function M.count(rm, r)
    return #rm.lists[r]
end

function M.total_gatherers(rm)
    local n = #rm.lists.idle
    for _, r in ipairs(RES) do
        n = n + #rm.lists[r]
    end
    return n
end

-- ---------------------------------------------------------------------------------------------------------------
-- the resource centres (EEComputerPlayer::Regroup / UpdateGroups / FlagGroup, EECPResourceCenter)

-- a centre's middle: the middle of its units' bounding box (GetCenter without its free-tile search: DEVIATION, the
-- middle is only measured from)
local function centre_middle(c)
    local x1, y1, x2, y2
    for _, id in ipairs(c.u) do
        local u = M.unit(id)
        if u ~= nil then
            if x1 == nil then
                x1, y1, x2, y2 = u.x, u.y, u.x, u.y
            else
                x1, y1 = math.min(x1, u.x), math.min(y1, u.y)
                x2, y2 = math.max(x2, u.x), math.max(y2, u.y)
            end
        end
    end
    if x1 == nil then
        return c.x, c.y
    end
    return (x1 + x2) // 2, (y1 + y2) // 2
end
M.centre_middle = centre_middle

-- GetObjectsToGroup: the explored stone, gold and iron mines and forage bushes with something left, on the town's
-- land (any land on an island map); the count of fish. DEVIATION (fog): the original groups every resource of the
-- map at the start (it reads nature's unit list); the port groups what it has explored, again every 15 s
local function objects_to_group(view, memory)
    local tx, ty = town(view)
    local out, fish = {}, 0
    local island = memory.t.island or memory.t.planets
    for _, kind in ipairs({"food", "stone", "gold", "iron"}) do
        for _, id in ipairs(ai.resources{kind = kind}) do
            local u = M.unit(id)
            if u ~= nil then
                if kind == "food" then
                    if u.type == C.forage_bush then
                        if island or tx == nil or ai.reach(tx, ty, u.x, u.y) then
                            out[#out + 1] = u
                        end
                    elseif u.type == C.fish then
                        fish = fish + 1
                    end
                elseif island or tx == nil or ai.reach(tx, ty, u.x, u.y) then
                    out[#out + 1] = u
                end
            end
        end
    end
    return out, fish
end

-- UpdateGroups (Regroup the first time): the ungrouped units into the centre within the drop-off distance, else new
-- centres (inactive); the centres sorted by distance from the town centre; Regroup activates the centres within 6
-- drop-off distances of the town; later the inactive ones before the first active and between two active go active
function M.update_groups(view, memory)
    local rm = M.state(memory)
    local tx, ty = town(view)
    if tx == nil then
        return
    end
    local r = T.b(memory, "drop_off_distance")
    local r2 = r * r
    local first = #rm.centres == 0
    local units, fish = objects_to_group(view, memory)
    local made = false
    for _, u in ipairs(units) do
        if rm.grouped[u.id] == nil then
            local found
            for k, c in ipairs(rm.centres) do
                if d2(c.x, c.y, u.x, u.y) < r2 then
                    found = k
                    break
                end
            end
            if found ~= nil then
                local c = rm.centres[found]
                c.u[#c.u + 1] = u.id
                c.x, c.y = centre_middle(c)
            else
                rm.centres[#rm.centres + 1] = {u = {u.id}, active = false, x = u.x, y = u.y}
                made = true
            end
            rm.grouped[u.id] = true
        end
    end
    -- sorted by distance from the town centre (EECPCenterDistanceLess), stable
    table.sort(rm.centres, function(a, b)
        local da, db = d2(a.x, a.y, tx, ty), d2(b.x, b.y, tx, ty)
        if da ~= db then
            return da < db
        end
        return (a.u[1] or 0) < (b.u[1] or 0)
    end)
    if first then
        -- Regroup: the nearest centre adopts the town centre when one of its units is within the drop-off distance of
        -- it; else a centre of the town centre alone goes first (its units: what is grouped round it later)
        local adopted = false
        local c1 = rm.centres[1]
        if c1 ~= nil then
            for _, id in ipairs(c1.u) do
                local u = M.unit(id)
                if u ~= nil and d2(u.x, u.y, tx, ty) <= r2 then
                    adopted = true
                end
            end
        end
        if not adopted then
            table.insert(rm.centres, 1, {u = {}, active = true, x = tx, y = ty, town = true})
        end
        -- Regroup: active within 6 drop-off distances (and on the town's land on a water map)
        local island = memory.t.island or memory.t.planets
        for _, c in ipairs(rm.centres) do
            c.active = d2(c.x, c.y, tx, ty) < r2 * 36 and (not island or ai.reach(tx, ty, c.x, c.y))
        end
        rm.uses_fishing = fish >= 10 and memory.t.island
    elseif made then
        local firstActive
        for k, c in ipairs(rm.centres) do
            if c.active then
                firstActive = k
                break
            end
        end
        if firstActive ~= nil then
            for k = 1, firstActive - 1 do
                rm.centres[k].active = true
            end
        end
        for k = 2, #rm.centres - 1 do
            if not rm.centres[k].active and rm.centres[k - 1].active and rm.centres[k + 1].active then
                rm.centres[k].active = true
            end
        end
    end
    -- the grouped units that are gone leave their centre (a mine worked out)
    for _, c in ipairs(rm.centres) do
        for k = #c.u, 1, -1 do
            if M.unit(c.u[k]) == nil then
                rm.grouped[c.u[k]] = nil
                table.remove(c.u, k)
            end
        end
    end
end

-- FlagGroup: activates the first inactive centre (on a water map one whose land holds no known enemy capitol)
function M.flag_group(view, memory)
    local rm = M.state(memory)
    local island = memory.t.island or memory.t.planets
    for _, c in ipairs(rm.centres) do
        if not c.active and #c.u > 0 then
            local safe = true
            if island then
                for _, e in ipairs(ai.memory{enemy = true, type = C.capitol}) do
                    if ai.reach(e.x, e.y, c.x, c.y) then
                        safe = false
                    end
                end
            end
            if safe then
                c.active = true
                return
            end
        end
    end
end

-- FindResourceUnit: the centre's first unit of the resource with something left
local function find_resource_unit(c, r)
    for _, id in ipairs(c.u) do
        local u = M.unit(id)
        if u ~= nil and u.kind == r and (u.amount or 0) > 0 then
            return u
        end
    end
    return nil
end
M.find_resource_unit = find_resource_unit

-- the own drop sites (town centres, capitols, settlements; with food a granary): {id, x, y (the middle), built}
function M.drops(food)
    -- (once a step, each kind: a deathmatch's build queue read the drop sites for every centre it tried and passed the
    -- step's instruction budget at 43 minutes; the callers only read the list)
    return M.memo(food and "drops_food" or "drops", function()
        return M.drops_now(food)
    end)
end

function M.drops_now(food)
    local out = {}
    local types = {C.town_center, C.capitol, C.settlement}
    if food then
        types[#types + 1] = C.granary
    end
    for _, t in ipairs(types) do
        local size = class_of(t).size or 0
        for _, id in ipairs(ai.units{type = t}) do
            local u = M.unit(id)
            if u ~= nil then
                out[#out + 1] = {id = id, x = u.x + size // 2, y = u.y + size // 2, built = u.built, size = size}
            end
        end
    end
    return out
end

-- EECPRMDropNear: a drop site within inRange (+ its half size) of a tile
function M.drop_near(x, y, range, food)
    for _, d in ipairs(M.drops(food)) do
        local reach = range + d.size // 2
        if d2(d.x, d.y, x, y) <= reach * reach then
            return true
        end
    end
    return false
end

-- ---------------------------------------------------------------------------------------------------------------
-- the claim range (economy.forage_patches with the claim range: EECPClaimRange / EECPClaimExpand)

local CLAIM, CLAIM_STEP, CLAIM_MAX = 25, 5, 45
M.CLAIM_MAX = CLAIM_MAX

function M.claim_range(memory)
    local rm = M.state(memory)
    local r = CLAIM + rm.claim_steps * CLAIM_STEP
    return r < CLAIM_MAX and r or CLAIM_MAX
end

function M.claim_expand(view, memory)
    local rm = M.state(memory)
    if M.site_budget_spent() then
        return   -- (no site only because the step's find_site budget was spent)
    end
    if rm.claim_last ~= 0 and view.time - rm.claim_last < 120000 then
        return
    end
    if M.claim_range(memory) >= CLAIM_MAX then
        return
    end
    rm.claim_steps = rm.claim_steps + 1
    rm.claim_last = view.time
end

function M.in_claim(view, memory, x, y)
    local tx, ty = town(view)
    if tx == nil then
        return true
    end
    local r = M.claim_range(memory)
    return d2(x, y, tx, ty) <= r * r
end

-- ---------------------------------------------------------------------------------------------------------------
-- Remember guard towers that actually fired on an own citizen. Only public
-- attack events with a visible attacker call this. Expire stale sightings.
local CHECK_CROSSING = true
local TOWER_MS, MINE_BAN_MS = 120000, 600000

-- The real route can cross tower fire even when the straight line is
-- clear. Pause that mine for ten minutes or until the tower is seen gone.
function M.note_mine(memory, tower, time, worker, live)
    local orders = memory.rm and memory.rm.mine_orders
    local mine = orders and orders[worker]
    if not mine then return end
    if live and live.action ~= "move" and (live.action ~= "gather" or live.target ~= mine) then
        orders[worker] = nil
        return
    end
    tower.mines = tower.mines or {}
    if time >= (tower.mines[mine] or 0) then
        print(string.format("classic_lua tower.mine id=%d tower=%d,%d", mine, tower.x, tower.y))
    end
    if time >= (tower.mine_until or 0) then tower.answered = nil end
    tower.mine_until = time + MINE_BAN_MS
    tower.mines[mine] = tower.mine_until
    tower.until_ms = math.max(tower.until_ms, tower.mine_until)
end

function M.tower_radius(tower)
    return math.max(1, ((tower.range or 0) + 99) // 100) + 1
end

function M.note_tower(memory, tower, time, worker, live)
    local list = memory.worker_towers or {}
    memory.worker_towers = list
    local radius = M.tower_radius(tower)
    local seen
    for k = #list, 1, -1 do
        local t = list[k]
        if t.until_ms <= time then
            table.remove(list, k)
        elseif t.x == tower.x and t.y == tower.y then
            seen = t
        end
    end
    if not seen then
        seen = {x = tower.x, y = tower.y}
        list[#list + 1] = seen
        print(string.format("classic_lua tower.note x=%d y=%d radius=%d", tower.x, tower.y, radius))
    end
    seen.until_ms, seen.radius = math.max(seen.until_ms or 0, time + TOWER_MS), radius
    seen.id, seen.player = tower.id, tower.player
    M.note_mine(memory, seen, time, worker, live)
end

local function mine_blocked(t, id)
    local expires = t.mines and t.mines[id]
    return expires and sStep.time < expires
end

-- A worker sent home from an outpost can pass a distant tower on
-- the way to a mine next to town. Keep the warning for long trips.
-- Only allow a short local approach, with the tower's entire reach
-- at least six tiles outside the twelve-tile home area.
local function local_mine_trip(memory, unit, target, tower)
    if not memory.cp or (memory.cp.era or 0) < ERA.copper or memory.t.deathmatch
            or (target.kind ~= "iron" and target.kind ~= "gold") then return false end
    local x, y = memory.town_x, memory.town_y
    return x and x >= 0 and d2(x, y, unit.x, unit.y) <= 12 ^ 2
        and d2(x, y, target.x, target.y) <= 12 ^ 2
        and d2(unit.x, unit.y, target.x, target.y) <= 12 ^ 2
        and d2(x, y, tower.x, tower.y) > (18 + tower.radius) ^ 2
        and ai.reach(unit.x, unit.y, target.x, target.y)
        and ai.reach(x, y, target.x, target.y)
end

-- A mine can be quiet while raiders cover the walk there. Remember
-- the accepted job at the hit even if a recall follows immediately.
local MINE_HIT_MS, MINE_REPEAT_MS, MINE_REST_MS = 15000, 90000, 60000

function M.miner_hit(memory, u, now)
    local rm = memory.rm
    local site = rm and rm.mine_orders and rm.mine_orders[u.id]
    if not site or not memory.cp or (memory.cp.era or 0) < ERA.copper or memory.t.deathmatch then return end
    if u.action ~= "move" and (u.action ~= "gather" or u.target ~= site) then return end
    local b = ai.unit(site)
    if not b or not MINERALS[b.kind] or d2(u.x, u.y, b.x, b.y) <= 12^2 then return end
    memory.mine_hits = memory.mine_hits or {}
    memory.mine_hits[u.id] = {site=site, time=now, x=u.x, y=u.y}
end

function M.end_mine_trip(memory, e, now)
    local hit = memory.mine_hits[e.unit]
    memory.mine_hits[e.unit] = nil
    if not hit or e.kind ~= "died" or not e.killer or now - hit.time > MINE_HIT_MS then return end
    local losses = memory.mine_losses or {}
    memory.mine_losses = losses
    for _, id in ipairs(ai.keys(losses)) do
        if now - losses[id].last > MINE_REPEAT_MS then losses[id] = nil end
    end
    local prev = losses[hit.site]
    local alert = prev and prev.alert
    if prev and now - prev.last <= MINE_REPEAT_MS and d2(hit.x, hit.y, prev.x, prev.y) <= 6^2 then
        memory.road_until = now + MINE_REST_MS
        alert = {x=hit.x, y=hit.y, avoid=memory.road_until}
    end
    losses[hit.site] = {last=now, alert=alert, x=hit.x, y=hit.y}
end

-- Two mining trips to the same patch ended under fire together.
-- Reject a long order only if it heads toward that part of the road.
-- Check the proposed replacement job by the same rule.
local function approaches_loss(unit, target, hit)
    local dx, dy = target.x - unit.x, target.y - unit.y
    local length = dx*dx + dy*dy
    if length <= 4^2 then return false end
    local x, y = hit.x - unit.x, hit.y - unit.y
    local along = x * dx + y * dy
    if along <= 0 then return false end
    if along >= length then return d2(target.x, target.y, hit.x, hit.y) <= 5^2 end
    local cross = x * dy - y * dx
    return cross * cross <= 5^2 * length
end

-- An economy pass can run before the next construction check. Renew
-- expired warnings here as well while enemies still hold the crossing.
local function loss_active(hit, now)
    if now < hit.expires then return true end
    if hit.hold and hit.x and M.enemy_near(hit.x, hit.y) then
        hit.expires = now + 60000
        return true
    end
    return false
end

-- Confirmed builder losses also warn other workers approaching the same
-- fights. Keep nearby jobs and trips heading away from the danger open.
function M.builder_route_risk(memory, unit, target)
    if not memory.builder_losses then return false end
    for _, hit in ipairs(memory.builder_losses) do
        if hit.road and loss_active(hit, sStep.time) then
            -- Unrelated work can use the crossing again sooner than
            -- the failed project once the enemy has left it.
            if sStep.time >= hit.road then
                hit.road = M.enemy_near(hit.x, hit.y) and sStep.time + 60000 or nil
            end
            if hit.road and approaches_loss(unit, target, hit) then return true end
        end
    end
    return false
end

local function mine_detour(memory, unit, target, inspect)
    if sStep.time >= (memory.road_until or 0) then return false end
    local alerts = M.memo("mine_roads", function()
        local active = {}
        for _, id in ipairs(ai.keys(memory.mine_losses)) do
            local loss = memory.mine_losses[id].alert
            if loss and sStep.time < loss.avoid then active[#active + 1] = loss end
        end
        return active
    end)
    for _, hit in ipairs(alerts) do
        if approaches_loss(unit, target, hit) then
            if not inspect and memory.road_report ~= sStep.time then
                print(string.format("classic_lua road.wait worker=%d site=%d from=%d,%d to=%d,%d hit=%d,%d until=%d",
                    unit.id or 0, target.id or 0, unit.x, unit.y, target.x, target.y, hit.x, hit.y, hit.avoid))
                memory.road_report = sStep.time
            end
            return true
        end
    end
    return false
end

-- The direct segment is an estimate. Let workers already under fire move
-- toward safety if their distance from the tower increases throughout.
function M.tower_risk(memory, unit, target, inspect)
    -- Use the worker's own starting point. A blocked road from the
    -- capital does not take jobs away from a nearby settlement or
    -- prevent a wounded soldier from reaching a hospital.
    if unit and unit.category == "citizen" and target and
            (M.builder_route_risk(memory, unit, target)
                or (memory.mine_losses and mine_detour(memory, unit, target, inspect))) then
        return true, "route"
    end
    if not memory.worker_towers or not target then return false end
    if not unit then
        for _, t in ipairs(memory.worker_towers) do
            if mine_blocked(t, target.id) then return true end
        end
        return false
    end
    local dx, dy = target.x - unit.x, target.y - unit.y
    local len2 = dx * dx + dy * dy
    for _, t in ipairs(memory.worker_towers) do
        if sStep.time < t.until_ms then
            local r2 = t.radius * t.radius
            local x, y = t.x - unit.x, t.y - unit.y
            local along = x * dx + y * dy
            local cross = x * dy - y * dx
            local at_site = d2(target.x, target.y, t.x, t.y) <= r2
            local crosses = CHECK_CROSSING and along > 0 and along < len2 and cross * cross <= r2 * len2
            if at_site or crosses or (mine_blocked(t, target.id) and not local_mine_trip(memory, unit, target, t)) then
                if inspect then
                    return true, at_site and "tower" or crosses and "crossing" or "warning"
                end
                if memory.tower_log ~= sStep.time then
                    memory.tower_log = sStep.time
                    print(string.format("classic_lua tower.skip kind=%s site=%d from=%d,%d to=%d,%d tower=%d,%d",
                        target.kind or target.type or "?", at_site and 1 or 0, unit.x, unit.y, target.x, target.y, t.x, t.y))
                end
                return true
            end
        end
    end
    return false
end

-- Check the same job during selection and just before sending it.
-- Site-only searches (including the ferry) have no walking route yet.
function M.travel_clear(memory, worker, site, kind, inspect)
    if M.tower_risk(memory, worker, site, inspect) then return false end
    if not worker or not memory.dispatch then return true end
    return require("classic_lua.dispatch").worker_ready(memory, worker, site, kind)
end

-- the danger checks

-- With no player filter this checks every remembered enemy town.
function M.known_fortification(player)
    for _, m in ipairs(ai.memory{player = player, buildings = true}) do
        if m.type:find("^b_guard_tower_") or m.type:find("^b_wall_") or m.type:find("^b_gate_") then
            return true
        end
    end
    return false
end

-- EECPBuildManager::HasEnemyNear: armed enemy units in the box of a region (9 tiles) round a tile. With the
-- manifest's "sees_all" (ai/ais.json: the classic's information cheat) ai.enemy_near is the original, seen or not;
-- without it, DEVIATION (fog): the port counts the armed enemies it sees or remembers
M.sees_all = false
function M.enemy_near(x, y)
    if M.sees_all then
        return ai.enemy_near(x, y)
    end
    -- HasEnemyNear: any enemy influence (an armed unit, a tower, an armed building) in the 9-tile influence regions
    -- the box x +- 9, y +- 9 touches (up to 27 tiles across). DEVIATION (fog): the classic sums the influence table
    -- over every player's units; the port takes the armed enemies it sees or remembers (ai.memory: buildings until
    -- seen gone, units for 3 minutes)
    local list = M.memo("enemy_armed", function()
        local out = {}
        local recs = ai.memory{enemy = true, armed = true}
        for _, m in ipairs(recs) do
            out[#out + 1] = {x = m.x, y = m.y}
        end
        return out
    end)
    local l, r = (x - 9) // 9 * 9, (x + 9) // 9 * 9 + 8
    local t, b = (y - 9) // 9 * 9, (y + 9) // 9 * 9 + 8
    for _, m in ipairs(list) do
        if m.x >= l and m.x <= r and m.y >= t and m.y <= b then
            return true
        end
    end
    return false
end

-- ---------------------------------------------------------------------------------------------------------------
-- the finders

-- the room of a resource unit: fewer gatherers sent than the mining limit (GetResourceUsers < mining limit; the
-- port counts the gatherers sent there, EECPNextAssigned)
local function has_room(memory, u)
    return M.gatherers(u.id) < T.b(memory, "mining_limit")
end

-- RefreshResources: the huntable animals (food, family animal, no attack) sorted by distance from the town, and the
-- fish; explored only (DEVIATION, fog: the original lists nature's every unit)
function M.refresh_resources(view, memory)
    local rm = M.state(memory)
    local tx, ty = town(view)
    rm.mines, rm.fish = {}, {}
    for _, id in ipairs(ai.resources{kind = "food"}) do
        local u = M.unit(id)
        if u ~= nil and u.type ~= C.forage_bush then
            local c = class_of(u.type)
            if c.family == FAMILY_FISH or u.type == C.fish then
                rm.fish[#rm.fish + 1] = id
            elseif c.family == FAMILY_ANIMAL and (c.attack or 0) == 0 then
                rm.mines[#rm.mines + 1] = id
            end
        end
    end
    if tx ~= nil then
        local dist = {}
        for _, id in ipairs(rm.mines) do
            local u = M.unit(id)
            dist[id] = u ~= nil and d2(u.x, u.y, tx, ty) or 1 << 40
        end
        table.sort(rm.mines, function(a, b)
            if dist[a] ~= dist[b] then
                return dist[a] < dist[b]
            end
            return a < b
        end)
    end
end

-- Replace risky long hunts with staffed fields once those fields
-- cover a full hunting crew and the food plan is already funded.
function M.local_hunts(view, memory, food)
    if not memory.spears or view.era < ERA.copper or memory.t.deathmatch or not memory.town_x
            or memory.town_x < 0 or view.stock.food < food then return false end
    local fields, assigned = 0, ai.gatherers()
    for _, id in ipairs(M.of_type(memory.civ and memory.civ.farm_type or C.farm)) do
        if (assigned[id] or 0) > 0 then
            local plot = M.unit(id)
            if plot and plot.built then
                fields = fields + 1
                if fields >= M.HUNT_SLOTS then return true end
            end
        end
    end
    return false
end

function M.hunt_allowed(memory, u)
    return not memory.rm.local_hunts or require("classic_lua.dispatch").in_core(memory, u.x, u.y)
end

-- FindMines(n, near): live animals on the town's land within 2 (near) or 6 drop-off distances of a town centre
function M.find_mines(view, memory, n, near)
    local rm = M.state(memory)
    local out = {}
    local tx, ty = town(view)
    local r = T.b(memory, "drop_off_distance")
    local range = near and r * r * 4 or r * r * 36
    local centres = {}
    for _, d in ipairs(M.drops(false)) do
        if d.built then
            centres[#centres + 1] = d
        end
    end
    for _, id in ipairs(rm.mines) do
        if #out >= n then
            break
        end
        local u = M.unit(id)
        if u ~= nil and (u.amount or 0) > 0 and (tx == nil or ai.reach(tx, ty, u.x, u.y)) and not M.enemy_near(u.x, u.y)
            and M.hunt_allowed(memory, u) and not M.herd_banned(memory, u.x, u.y) then
            local best
            for _, d in ipairs(centres) do
                local dd = d2(d.x, d.y, u.x, u.y)
                if best == nil or dd < best then
                    best = dd
                end
            end
            if best ~= nil and best < range then
                out[#out + 1] = u
            end
        end
    end
    return out
end

-- Nearby bushes can share a resource centre and drop site. Each
-- still has its own six gathering places. Apply the same safety and
-- delivery checks to every bush, including when the first is full.
function M.find_farm(view, memory, needs_drop, near, unit)
    local rm = M.state(memory)
    local tx, ty = town(view)
    local r = T.b(memory, "drop_off_distance")
    local range = near and r * r * 4 or r * r * 36
    if near and tx == nil then return nil end
    local x, y = tx, ty
    if unit then x, y = unit.x, unit.y end
    local claim = memory.t.personality.claim_range
    for _, c in ipairs(rm.centres) do
        for _, id in ipairs(c.u) do
            local u = M.unit(id)
            if u and u.type == C.forage_bush and (u.amount or 0) > 0 and has_room(memory, u)
                and (not tx or d2(u.x, u.y, tx, ty) < range)
                and (not claim or M.in_claim(view, memory, u.x, u.y))
                and (not x or ai.reach(x, y, u.x, u.y))
                and (not needs_drop or M.drop_near(u.x, u.y, r, true))
                and not M.enemy_near(u.x, u.y) and M.travel_clear(memory, unit, u, "gather") then
                return u
            end
        end
    end
    return nil
end

-- Either a builder or a miner can make the first trip. Rank the same
-- explored deposits for both. The map centre is a proxy for contested
-- ground, so this never needs the other player's starting position.
function M.forward_gold(view, memory, eligible)
    if view.era ~= ERA.stone then return end
    local dispatch = require("classic_lua.dispatch")
    local tx, ty = town(view)
    if not tx or dispatch.home_under_attack(memory) then return end
    local map = ai.map()
    local x, y = map.width // 2, map.height // 2
    local best, distance = nil, d2(tx, ty, x, y)
    for _, c in ipairs(M.state(memory).centres) do
        if c.active then
            for _, id in ipairs(c.u) do
                local u = M.unit(id)
                if u and u.kind == "gold" and (u.amount or 0) > 0 then
                    local home, front = d2(tx, ty, u.x, u.y), d2(x, y, u.x, u.y)
                    if home > 18^2 and home <= dispatch.MINE_RADIUS^2 and front < distance
                            and eligible(u) then
                        best, distance = u, front
                    end
                end
            end
        end
    end
    return best
end

local function available_job(dispatch, memory, u, unit)
    return has_room(memory, u) and dispatch.mine_ready(memory, u)
        and M.travel_clear(memory, unit, u, "gather")
        and not dispatch.mining_risk(memory, u)
        and not M.danger_at(memory, u.x, u.y)
end

-- FindResourceTarget(r, unit, backwards): the active centres' first unit of the resource with room (from the last
-- centre with backwards), explored, not by enemies or in a danger zone, not within 10 tiles of another player's land
-- (DEVIATION: the port skips the other players' area hull test; its enemy test is fog-honest), on the unit's land;
-- with the claim range, a first pass inside it
function M.find_resource_target(view, memory, r, unit, backwards, claim_pass)
    local rm = M.state(memory)
    local dispatch = require("classic_lua.dispatch")
    if unit and backwards and not claim_pass and r == "gold" and view.era == ERA.stone
            and memory.spears and require("classic_lua.units").hire_for_jobs(memory) then
        -- The foundation commits us to the site. It does not count as
        -- cover for a dangerous trip. Use the ordinary dispatch checks.
        local build = require("classic_lua.build")
        local forward = M.forward_gold(view, memory, function(u)
            return build.tower_near(view, u.x, u.y, 4^2)
                and available_job(dispatch, memory, u, unit) and ai.reach(unit.x, unit.y, u.x, u.y)
        end)
        if forward then return forward end
    end
    if not claim_pass and memory.t.personality.claim_range then
        local near = M.find_resource_target(view, memory, r, unit, backwards, true)
        if near ~= nil then
            return near
        end
    end
    -- During the spear opening keep the first miners near a working drop
    -- site. Prefer the shortest delivery trip among safe, claimed mines.
    local prefer_drop = memory.spears and view.era <= ERA.stone and r == "iron" and unit and claim_pass
    local closest, distance
    local n = #rm.centres
    for k = 1, n do
        local c = rm.centres[backwards and n - k + 1 or k]
        -- A mine found by the home scout may still be inactive. Only
        -- relax that requirement inside the claim, before Stone.
        if c.active or (prefer_drop and view.era == ERA.prehistoric) then
            -- Neighboring deposits can sit on different sides of a
            -- claim or danger zone. Test each job before choosing it.
            for _, id in ipairs(c.u) do
                local u = M.unit(id)
                if u and u.kind == r and (u.amount or 0) > 0 and available_job(dispatch, memory, u, unit)
                        and (not claim_pass or M.in_claim(view, memory, u.x, u.y))
                        and (not unit or ai.reach(unit.x, unit.y, u.x, u.y)) then
                    if not prefer_drop then return u end
                    for _, d in ipairs(M.drops(false)) do
                        local dd = d2(d.x, d.y, u.x, u.y)
                        if d.built and (not distance or dd < distance) then
                            closest, distance = u, dd
                        end
                    end
                end
            end
        end
    end
    return closest
end

-- Use the same gap as the citizen death log. A worker ordered to repair
-- while under fire can still die from the attack on the way to the tree.
local CUTTER_HIT_MS = 30000
function M.cutter_hit(rm, id, now)
    local trip = rm.cutting[id]
    if not trip then return end
    if trip.reassigned and now - trip.hit > CUTTER_HIT_MS then
        rm.cutting[id] = nil
    else
        trip.hit = now
    end
end

-- A worker walking to a foundation can report "move" without a target.
-- Retain the field_trips save key for older games. Wall repairs and
-- outlying drop sites use the same receipt, sample and handoff rules.
local FIELD_NEAR, FIELD_DETOUR, FIELD_RADIUS = 8, 6, 4
local FIELD_TRIP_MS, FIELD_REST_MS = 120000, 900000
local LONG_TRIP_MS = 180000
-- Leave time for the two-minute builder check and a replacement trip.
local REPEAT_MS = 120000 + LONG_TRIP_MS

local function untouched_field(b)
    return b and not b.built and b.hp == 1
        and (b.type == C.granary or b.type == C.farm or b.type == C.robotic_farm)
end

local function unstarted(b)
    return b and b.id and not b.built and b.hp == 1
end

local function remote_site(memory, b)
    -- A training site has no ID until we pay for it. The first
    -- builder faces the same approach as a replacement builder.
    return (unstarted(b) or b and b.planned_trainer) and memory.town_x and memory.town_x >= 0
        and not require("classic_lua.dispatch").in_core(memory, b.x, b.y)
end

function M.builder_kind(memory, class, site)
    if not class or not memory.cp or (memory.cp.era or 0) < ERA.copper then return end
    if class == "wall" or class:find("^b_wall_") or class:find("^b_gate_") then return "wall" end
    if memory.t.deathmatch then return end
    if class == C.granary or class == C.farm or class == C.robotic_farm then return "field" end
    if class == C.settlement or class == C.town_center then return "drop" end
    -- A remote foundation that nobody has reached can draw an
    -- unlimited stream of replacement builders from home. Use the
    -- same trip and repeat-loss checks as a distant drop site.
    if remote_site(memory, site) then return "foundation" end
end

-- Farm plots come with their Granary. A wall order covers a run of
-- pieces. Only release a separately ordered, untouched foundation.
function M.withdrawable(memory, b)
    if not remote_site(memory, b) or b.pending or b.player ~= memory.me then return false end
    local kind = M.builder_kind(memory, b.type, b)
    return kind == "foundation" or kind == "drop" or (kind == "field" and b.type == C.granary)
end

function M.remember_builder(memory, id, b)
    local kind = b and M.builder_kind(memory, b.type, b)
    if not kind or b.pending or (kind == "field" and not untouched_field(b)) then return end
    local w = M.unit(id)
    if not w then return end
    local distance = d2(w.x, w.y, b.x, b.y)
    if distance <= FIELD_NEAR ^ 2 and kind ~= "wall" then return end
    local trip = {site=b.id, kind=kind, start=sStep.time, x=b.x, y=b.y}
    if kind == "field" then
        trip.limit = math.floor((math.sqrt(distance) + FIELD_DETOUR) ^ 2)
    end
    memory.field_trips = memory.field_trips or {}
    memory.field_trips[id] = trip
end

local function duration(trip)
    return trip.limit and FIELD_TRIP_MS or LONG_TRIP_MS
end

-- An epoch upgrade replaces wall IDs and a Granary plants a whole ring
-- of separate foundations. Associate a warning with a short stretch of
-- wall (one builder per ten tiles) or the full ring of fields.
local function same_work(kind, x, y, trip)
    return (trip.kind or "field") == kind and d2(x, y, trip.x, trip.y) <= (kind == "wall" and 10 or 6) ^ 2
end

function M.builder_wait(memory, b, kind, active)
    -- Keep normal crews for production buildings and towers until
    -- a builder has actually had to turn back or died on approach.
    local single = kind ~= "foundation"
    if memory.builder_losses then
        for _, hit in ipairs(memory.builder_losses) do
            if same_work(kind, b.x, b.y, hit.site) and loss_active(hit, sStep.time) then
                if hit.hold then return true end
                single = true
            end
        end
    end
    if single and not active and memory.field_trips then
        for _, id in ipairs(ai.keys(memory.field_trips)) do
            if same_work(kind, b.x, b.y, memory.field_trips[id]) then return true end
        end
    end
    return false
end

local function prune_losses(memory, now)
    local losses = memory.builder_losses
    if not losses then return end
    for i = #losses, 1, -1 do
        if not loss_active(losses[i], now) then table.remove(losses, i) end
    end
    if #losses == 0 then memory.builder_losses = nil end
end

local function failed_approach(memory, trip, now, site, recalled)
    local losses = memory.builder_losses or {}
    memory.builder_losses = losses
    local kind = trip.kind or "field"
    -- A first field detour already pauses that job. Preserve its evidence
    -- through the first retry after the pause.
    local first_retry = now + (trip.detour and FIELD_REST_MS or 0)
    local hit = {site={kind=kind, x=trip.x, y=trip.y}, x=trip.px, y=trip.py, expires=first_retry + REPEAT_MS}
    if M.withdrawable(memory, site) then
        hit.site.id = trip.site
        -- A successful recall counts against this site only. It
        -- gives no evidence that other jobs use a dangerous road.
        if recalled then hit.x, hit.y = nil, nil end
    end
    for i = #losses, 1, -1 do
        local prev = losses[i]
        local same = same_work(kind, trip.x, trip.y, prev.site)
        local road = hit.x and prev.x and d2(hit.x, hit.y, prev.x, prev.y) <= 6 ^ 2
        if now < prev.expires and (same or road) then
            if same and hit.site.id and prev.site.id == trip.site then
                hit.abandon = trip.site
            end
            hit.hold, prev.hold = true, true
            hit.expires, prev.expires = now + FIELD_REST_MS, now + FIELD_REST_MS
            if road then hit.road, prev.road = now + 120000, now + 120000 end
            -- Preserve the evidence for a different foundation on the
            -- same road until we know whether its own crew succeeded.
            if same and road and (not prev.site.id or prev.site.id == hit.site.id) then
                table.remove(losses, i)
            end
        end
    end
    if hit.hold then
        print(string.format("classic_lua builder.pause kind=%s at=%d,%d near=%d,%d until=%d",
            kind, trip.x, trip.y, hit.x or -1, hit.y or -1, hit.expires))
    end
    if #losses >= 32 then table.remove(losses, 1) end
    losses[#losses + 1] = hit
end

local function active_site(memory, trip, w)
    if not w or (w.action ~= "move" and w.action ~= "build") then return end
    -- A wall crew walks the line, moving to the next piece as each
    -- finishes. Follow that target even after the first piece upgrades.
    if trip.kind == "wall" and w.target then
        local piece = M.unit(w.target)
        if not piece or M.builder_kind(memory, piece.type) ~= "wall" then return end
        trip.site, trip.x, trip.y = w.target, piece.x, piece.y
    elseif w.target and w.target ~= trip.site then
        return
    end
    local b = trip.site and M.unit(trip.site)
    if trip.kind == "wall" and not trip.site then
        return {x=trip.x, y=trip.y, type="wall"}
    end
    if not b or (b.built and b.hp == b.hp_max) or (b.player and b.player ~= memory.me) then return end
    if trip.kind == "foundation" and not unstarted(b) then return end
    if trip.limit and not untouched_field(b) then return end
    return b
end

-- Leave the only worker cutting a way out of a blocked town exit
-- in place until the tree comes down or the trip is interrupted.
function M.clearing_exit(rm, worker)
    local trip = worker and rm and rm.cutting and rm.cutting[worker.id]
    return trip and trip.exit and worker.action == "gather" and worker.target == trip.tree
end

function M.builder_busy(memory, worker)
    if M.clearing_exit(memory.rm, worker) then return true end
    local trip = memory.field_trips and memory.field_trips[worker.id]
    if not trip then return false end
    -- A helper can finish a short visit between two construction
    -- surveys. Do not keep an idle citizen out of the next repair.
    if trip.kind == "foundation" and trip.start < sStep.time then
        return active_site(memory, trip, worker) ~= nil
    end
    return true
end

function M.check_field_trips(memory, now, check)
    prune_losses(memory, now)
    local trips = memory.field_trips
    if trips then
        for _, id in ipairs(ai.keys(trips)) do
            local trip = trips[id]
            if now > trip.start then
                local w = M.unit(id)
                local b = active_site(memory, trip, w)
                if not b or now - trip.start > duration(trip) then
                    trips[id] = nil
                else
                    -- A first shot can kill the worker between samples.
                    trip.px, trip.py = w.x, w.y
                    if trip.limit then trip.detour = d2(w.x, w.y, trip.x, trip.y) > trip.limit end
                    if check and check(memory, w, b) and M.withdrawable(memory, b) then
                        failed_approach(memory, trip, now, b, true)
                    end
                end
            end
        end
        if not next(trips) then memory.field_trips = nil end
    end
    local delays = memory.field_delays
    if delays then
        for i = #delays, 1, -1 do
            if now >= delays[i].expires then table.remove(delays, i) end
        end
        if #delays == 0 then memory.field_delays = nil end
    end
end

function M.end_field_trip(memory, e, now)
    local trip = memory.field_trips[e.unit]
    memory.field_trips[e.unit] = nil
    if not trip or not e.killer or e.kind ~= "died" or now - trip.start > duration(trip) then return end
    local b = trip.site and trip.kind ~= "wall" and ai.unit(trip.site)
    if trip.limit and not untouched_field(b) then return end
    if trip.kind == "foundation" and not unstarted(b) then return end
    failed_approach(memory, trip, now, b)
    if not trip.detour then return end
    local delays = memory.field_delays or {}
    memory.field_delays = delays
    delays[#delays + 1] = {x=trip.x, y=trip.y, expires=now + FIELD_REST_MS, lost=e.unit}
end

function M.field_trip_clear(memory, w, b)
    if not memory.field_delays or not untouched_field(b)
        or d2(w.x, w.y, b.x, b.y) <= FIELD_NEAR * FIELD_NEAR then
        return true
    end
    for _, delay in ipairs(memory.field_delays) do
        if sStep.time < delay.expires and d2(b.x, b.y, delay.x, delay.y) <= FIELD_RADIUS * FIELD_RADIUS then
            if not delay.reported then
                print(string.format("classic_lua builder.wait worker=%d target=%d kind=%s from=%d,%d to=%d,%d lost=%d until=%d",
                    w.id, b.id, b.type, w.x, w.y, b.x, b.y, delay.lost, delay.expires))
                delay.reported = true
            end
            return false
        end
    end
    return true
end

-- A partial receipt only reports the count. Keep the trips when we
-- cannot identify which workers changed assignments. Entering a town
-- can remove citizens for promotion, so always retire those trips.
function M.crew_clear(memory, ids, kind, site, other)
    if not memory.dispatch or kind == "stop" then return true end
    if not site then return false end
    for _, id in ipairs(ids) do
        local w = M.unit(id)
        if not w or not M.travel_clear(memory, w, site, kind, true) then return false end
        if other and not M.travel_clear(memory, w, other, kind, true) then return false end
    end
    return true
end

function M.crew_assigned(memory, ids, garrison)
    local scouts = memory.dispatch and memory.dispatch.scouts
    for _, id in ipairs(ids) do
        assign(id, nil)
        if scouts then scouts[id] = nil end
    end
    -- A citizen walking to a building can still look like a miner on
    -- the approach. The previous assignment ended with this order.
    local mines = memory.rm and memory.rm.mine_orders
    if mines then
        for _, id in ipairs(ids) do mines[id] = nil end
    end
    if memory.field_trips then
        for _, id in ipairs(ids) do memory.field_trips[id] = nil end
    end
    local cutting = memory.rm and memory.rm.cutting
    if cutting then
        for _, id in ipairs(ids) do
            local trip = cutting[id]
            if trip and trip.hit and not garrison then
                trip.reassigned = true
            else
                cutting[id] = nil
            end
        end
    end
end

function M.return_crew(memory, ids, x, y)
    local status, reason, sent
    if x then
        if not M.crew_clear(memory, ids, "return", {x=x, y=y}) then return "failed", "unsafe_dispatch", 0 end
        status, reason, sent = ai.move(ids, x, y, {forced=true})
    else
        status, reason, sent = ai.stop(ids)
    end
    if status == "ok" and sent == #ids then M.crew_assigned(memory, ids, false) end
    return status, reason, sent
end

-- Include travel to the tree so a death can warn about the approach
-- as well as the tree itself. A single loss does not change assignments.
local CUTTER_WINDOW_MS, TREE_REST_MS = 90000, 120000
function M.cutter_lost(rm, id, killer, now)
    local trip = rm.cutting[id]
    if not trip then return end
    rm.cutting[id] = nil
    if not killer or now - trip.time > CUTTER_WINDOW_MS
        or (trip.reassigned and now - trip.hit > CUTTER_HIT_MS) then return end
    local danger = rm.tree_losses or {}
    rm.tree_losses = danger
    for _, tree in ipairs(ai.keys(danger)) do
        local risk = danger[tree]
        -- Keep the warning while the first cutter is on the way.
        -- This death removed its own trip above.
        local check = risk.trial == id and trip or rm.cutting[risk.trial]
        if now - risk.last > TREE_REST_MS and now >= risk.avoid and not (check and check.tree == tree) then
            danger[tree] = nil
        end
    end
    local old = danger[trip.tree]
    local repeated = old and (now - old.last <= CUTTER_WINDOW_MS or old.trial == id)
    local avoid = old and old.avoid or 0
    if repeated then avoid = math.max(avoid, now + TREE_REST_MS) end
    danger[trip.tree] = {last = now, avoid = avoid,
        ship = old and now < old.avoid and old.ship or nil}
    print(string.format("classic_lua cutters.loss worker=%d tree=%d order=%d until_ms=%d",
        id, trip.tree, trip.time, danger[trip.tree].avoid))
end

local function nearby_trees(memory, tx, ty, losses, now, first, max_haul)
    -- Normally use a stand close to a drop site. When a ship has
    -- closed the only nearby stand, allow the longer inland walk.
    local radius, count, haul, clear = 30, 60, max_haul or 8, 8
    if first then radius, count, haul, clear = 60, 100, 18, 16 end
    local sites, drops = {}, {}
    for _, d in ipairs(M.drops(false)) do
        if d.built and not M.danger_at(memory, d.x, d.y) then drops[#drops + 1] = d end
    end
    if #drops == 0 then return sites end
    for _, id in ipairs(ai.resources{kind = "wood", near = {tx, ty, radius}, limit = count}) do
        local t = M.unit(id)
        if t and (not losses[id] or now >= losses[id].avoid)
                and (not first or d2(t.x, t.y, first.x, first.y) > clear^2)
                and not M.danger_at(memory, t.x, t.y) then
            for _, d in ipairs(drops) do
                if d2(t.x, t.y, d.x, d.y) <= haul^2 then
                    if #ai.seen{enemy = true, armed = true, near = {t.x, t.y, clear}, limit = 1} == 0 then
                        sites[#sites + 1] = t
                    end
                    break
                end
            end
        end
        if first and #sites == 6 then break end
    end
    return sites
end

-- Two recent deaths can mark the last stand of timber near a town.
-- A ship can keep covering it after the survivors lose sight of it.
local function under_fire(first, risk, now)
    return M.memo("bombarded_" .. first.id, function()
        for _, id in ipairs(ai.seen{enemy = true, armed = true, category = "ship", near = {first.x, first.y, 30}}) do
            local ship = M.unit(id)
            if ship and (ship.range or 0) > 0
                    and d2(ship.x, ship.y, first.x, first.y) * 10000 <= (ship.range + 100)^2 then
                risk.ship, risk.avoid = id, math.max(risk.avoid, now + 180000)
                break
            end
        end
        return risk.ship or false
    end)
end

local function inland_tree(memory, unit, first, tx, ty, losses, now)
    local choices = M.memo("inland_" .. first.id, function()
        if require("lib.groups").over_share(650) then return {} end
        return nearby_trees(memory, tx, ty, losses, now, first)
    end)
    for _, t in ipairs(choices) do
        if ai.reach(unit.x, unit.y, t.x, t.y) and M.travel_clear(memory, unit, t, "gather", true) then return t end
    end
end

-- Look for two extra tiles of clearance from the nearest explored
-- shore, or get beyond coastal range. Keep a short walk to a drop.
local function sheltered_tree(view, memory, worker, exposed, ship)
    local x, y = view.town_x, view.town_y
    local choices = M.memo("sheltered_" .. exposed.id, function()
        if require("lib.groups").over_share(650) then return {} end
        -- Check all coasts. A different fleet could face the other side.
        local coast = {max=(ship.range + 99) // 100}
        local sx, sy = ai.shore(exposed.x, exposed.y, coast)
        if sx then
            local shore = math.max(math.abs(sx - exposed.x), math.abs(sy - exposed.y))
            coast.max = math.min(coast.max, shore + 1)
        end
        local safe, dispatch = {}, require("classic_lua.dispatch")
        for _, tree in ipairs(nearby_trees(memory, x, y, memory.rm.tree_losses or {}, view.time, nil, 13)) do
            if dispatch.in_core(memory, tree.x, tree.y)
                    and d2(tree.x, tree.y, ship.x, ship.y) * 10000 > (ship.range + 350)^2
                    and not ai.shore(tree.x, tree.y, coast) then safe[#safe + 1] = tree end
        end
        return safe
    end)
    local best, score
    for _, t in ipairs(choices) do
        local home = d2(t.x, t.y, x, y)
        local walk = d2(worker.x, worker.y, t.x, t.y)
        -- An active order already uses its slot. Prefer to finish that
        -- walk, provided the same safety checks still pass.
        local current = worker.target == t.id
        local rank = current and -1 or home + walk
        -- Avoid sending a worker sideways along the shoreline. Keep the
        -- new heading within 60 degrees of directly away from the gun.
        local dx, dy = worker.x - ship.x, worker.y - ship.y
        local away = (t.x - worker.x)*dx + (t.y - worker.y)*dy
        if walk <= 24^2 and (not score or rank < score)
                and (current or (away > 0 and 4 * away^2 >= (dx^2 + dy^2) * walk))
                and (current or has_room(memory, t))
                and ai.reach(worker.x, worker.y, t.x, t.y)
                and M.travel_clear(memory, worker, t, "gather", true) then
            best, score = t, rank
        end
    end
    return best
end

-- Inspect only a repeatedly idle worker's immediate surroundings.
-- Stop at the first open side. Some town exits are a single square
-- between trees, others a strip of land between a mine and a dock.
local STEPS = {{1,0}, {0,1}, {-1,0}, {0,-1}}
local function dry_ground(x, y)
    local tile = ai.tile(x, y)
    return tile and (tile.continent or 0) > 0 and (tile.sea or 0) == 0
end

-- The search visits cells up to three tiles from the worker and
-- looks one step beyond them. A town more than four tiles away
-- cannot be an edge of the pocket. Share these bounds across the
-- idle workers released when farms automate.
local function exit_bounds()
    local boxes = {}
    for _, name in ipairs({C.town_center, C.capitol}) do
        for _, id in ipairs(M.of_type(name)) do
            local u = M.unit(id)
            if u and u.built then
                local far = (class_of(name).size or 1) + 3
                boxes[#boxes+1] = {u.x-4, u.x+far, u.y-4, u.y+far}
            end
        end
    end
    return boxes
end

local function possible_exit(x, y)
    for _, b in ipairs(M.memo("exit_bounds", exit_bounds)) do
        if x >= b[1] and x <= b[2] and y >= b[3] and y <= b[4] then return true end
    end
    return false
end

local function town_exit(x, y)
    if not possible_exit(x, y) then return false end
    local function key(i, j) return i .. "," .. j end
    local blocked, town = {}, false
    for _, id in ipairs(ai.units{category="building", near={x,y,8}}) do
        local b = M.unit(id)
        if b then
            local n = class_of(b.type).size or 1
            local producer = b.built and (b.type == C.town_center or b.type == C.capitol)
            if producer then town = true end
            for i = b.x, b.x+n-1 do
                for j = b.y, b.y+n-1 do blocked[key(i,j)] = producer and b or true end
            end
        end
    end
    if not town then return false end
    -- Each resource query scans the map. All four blocking kinds
    -- use the same radius, so read the kind from each result.
    for _, id in ipairs(ai.resources{near={x,y,6}}) do
        local t = M.unit(id)
        local kind = t and t.kind
        if (kind == "wood" or kind == "iron" or kind == "gold" or kind == "stone")
                and (t.amount or 0) > 0 then
            blocked[key(t.x,t.y)] = {id=id, x=t.x, y=t.y, kind=kind}
        end
    end
    local function open(i, j)
        return not blocked[key(i,j)] and dry_ground(i,j)
    end
    local seen = {[key(x,y)]=true}
    local cells = {{x,y}}
    local edge, mine
    local trees = {}
    -- Stop as soon as we could be in open country. At most nine
    -- cells, all within three squares of the worker.
    for k = 1, 9 do
        local cell = cells[k]
        if not cell then break end
        for _, step in ipairs(STEPS) do
            local i, j = cell[1]+step[1], cell[2]+step[2]
            local at = key(i,j)
            local item = blocked[at]
            if item and item ~= true then
                if item.kind == "wood" then
                    trees[#trees+1] = {site=item, clear=open(i+step[1],j+step[2])}
                elseif item.kind then
                    mine = mine or item
                elseif not edge then
                    edge = {town=item, x=cell[1], y=cell[2]}
                end
            elseif not seen[at] and open(i,j) then
                if #cells == 9 or math.abs(i-x) >= 4 or math.abs(j-y) >= 4 then return false end
                seen[at] = true
                cells[#cells+1] = {i,j}
            end
        end
    end
    if not edge then return false end
    edge.trees, edge.mine = trees, mine
    return edge
end

-- New citizens appear on the side closest to the producer's rally
-- point. Move it one tile outside the opposite face when clear.
local function open_rally(memory, worker, edge)
    local rm = M.state(memory)
    local b = edge.town
    if rm.exits and rm.exits[b.id] then return end
    local span = (class_of(b.type).size or 1)-1
    local x, y = edge.x, edge.y
    local dx = x < b.x and 1 or x > b.x + span and -1 or 0
    local dy = y < b.y and 1 or y > b.y + span and -1 or 0
    x, y = x + dx*(span+2), y + dy*(span+2)
    if not dry_ground(x, y) or not dry_ground(x+dx, y+dy) then return end
    if not ai.reach(x, y, x+dx, y+dy) or not M.travel_clear(memory, worker, {x=x,y=y}, "gather", true) then return end
    local ok, _, n = ai.rally({b.id}, x, y)
    if ok == "ok" and n == 1 then
        rm.exits = rm.exits or {}
        rm.exits[b.id] = true
        print(string.format("classic_lua cutters.rally town=%d at=%d,%d to=%d,%d", b.id, worker.x, worker.y, x, y))
    end
end

function M.clear_exit(memory, worker)
    if worker.action ~= "idle" or worker.inside or worker.category ~= "citizen" then return end
    local x, y = worker.x, worker.y
    local edge = M.memo("exit:" .. x .. "," .. y, function() return town_exit(x,y) end)
    if not edge then return end
    open_rally(memory, worker, edge)
    local best, site
    -- Up to three can open a path together. Prefer a tree with
    -- land behind it, then share work across other boundary trees.
    for _, item in ipairs(edge.trees) do
        local t = item.site
        local n = M.gatherers(t.id)
        local rank = n + (item.clear and 0 or 3)
        if n < 3 and (not best or rank < best or (rank == best and t.id < site.id)) then
            site, best = t, rank
        end
    end
    local mine = edge.mine
    if not site and mine and M.gatherers(mine.id) < T.b(memory,"mining_limit") then site = mine end
    if site and M.send_to_gather(memory, worker.id, site) then
        local trip = memory.rm.cutting and memory.rm.cutting[worker.id]
        if trip then trip.exit = true end
        print(string.format("classic_lua cutters.exit worker=%d at=%d,%d site=%d kind=%s to=%d,%d",
            worker.id, worker.x, worker.y, site.id, site.kind, site.x, site.y))
        return site.id
    end
end

function M.redirect_cutter(view, memory, worker, exposed, ship)
    local tree = sheltered_tree(view, memory, worker, exposed, ship)
    if tree and tree.id == worker.target then
        print(string.format("classic_lua cutters.keep worker=%d tree=%d foe=%d from=%d,%d dest=%d,%d",
            worker.id, tree.id, ship.id, worker.x, worker.y, tree.x, tree.y))
        return true
    end
    if tree and M.send_to_gather(memory, worker.id, tree) then
        print(string.format("classic_lua cutters.inland worker=%d tree=%d foe=%d from=%d,%d dest=%d,%d",
            worker.id, tree.id, ship.id, worker.x, worker.y, tree.x, tree.y))
        return true
    end
end

-- An idle or reassigned cutter is no longer testing the approach.
-- An accepted order, even a gather action, is not proof of arrival.
local function reopen_tree(rm, first, risk, now)
    local trial = risk.trial
    local trip = trial and rm.cutting and rm.cutting[trial]
    if trip and trip.tree == first.id and not trip.reassigned then
        if trip.time == now then return nil, true end
        local w = M.unit(trial)
        if w and (w.action == "gather" or w.action == "move") and (not w.target or w.target == first.id) then
            if trip.hit or w.action ~= "gather" or d2(w.x, w.y, first.x, first.y) > 2^2 then
                return nil, true
            end
            rm.tree_losses[first.id] = nil
            print(string.format("classic_lua cutters.open worker=%d tree=%d", trial, first.id))
            return first
        end
    end
    -- Record a worker only after the engine accepts a trip to this tree.
    sStep.reopen = sStep.reopen or {}
    sStep.reopen[first.id] = risk
    return first
end

-- Try another stand with a working drop point. Leave current crews
-- at work. Decline an exposed trip only if the town has spare wood.
local function safer_tree(view, memory, unit, first, tx, ty)
    local losses = memory.rm and memory.rm.tree_losses
    if not losses or not unit or view.era < ERA.copper or memory.t.deathmatch then return first end
    local now = view.time
    local risk = losses[first.id]
    if not risk or risk.avoid == 0 then return first end
    local spare = view.era >= ERA.bronze and view.stock.wood > memory.t.personality.surplus
            and not require("classic_lua.dispatch").in_core(memory, first.x, first.y)
    if now >= risk.avoid then
        if not spare then return first end
        -- The warning expired, but the approach might still be exposed.
        -- Let one cutter reach the tree before reopening it to a group.
        return reopen_tree(memory.rm, first, risk, now)
    end
    local choices = M.memo("quiet_trees", function()
        return nearby_trees(memory, tx, ty, losses, now)
    end)
    local best, distance
    for _, t in ipairs(choices) do
        local dist = d2(unit.x, unit.y, t.x, t.y)
        if (not distance or dist < distance) and d2(t.x, t.y, first.x, first.y) > 8^2
                and ai.reach(unit.x, unit.y, t.x, t.y) and M.travel_clear(memory, unit, t, "gather", true) then
            best, distance = t, dist
        end
    end
    if not best and view.stock.wood > memory.t.personality.surplus and under_fire(first, risk, now) then
        local inland = inland_tree(memory, unit, first, tx, ty, losses, now)
        M.memo("cutters_report_" .. first.id, function()
            print(string.format("classic_lua cutters.coast worker=%d tree=%d dest=%d until_ms=%d ship=%d",
                unit.id, first.id, inland and inland.id or 0, risk.avoid, risk.ship))
            return true
        end)
        return inland, not inland
    end
    -- A detour can repeatedly take workers under fire while the
    -- destination and the straight line to it both appear safe.
    if not best and spare then
        M.memo("cutters_wait_" .. first.id, function()
            print(string.format("classic_lua cutters.wait worker=%d tree=%d stock=%d until_ms=%d",
                unit.id, first.id, view.stock.wood, risk.avoid))
            return true
        end)
        return nil, true
    end
    print(string.format("classic_lua cutters.offer worker=%d tree=%d dest=%d start=%d,%d site=%d,%d",
        unit.id, first.id, best and best.id or 0, unit.x, unit.y, first.x, first.y))
    return best or first
end

-- A cutter has accepted a job beside this tree and is back idle on
-- the same tile at the next employment scan. A crowded or interrupted
-- job is not enough evidence to divert the rest of the crew.
function M.check_cutter(rm, worker, since)
    local trip = rm.cutting and rm.cutting[worker.id]
    if not trip or not trip.amount or trip.time ~= since or trip.exit or trip.reassigned
            or (trip.hit and trip.hit >= trip.time) then return end
    local tree = M.unit(trip.tree)
    if not tree or tree.amount ~= trip.amount or d2(worker.x, worker.y, tree.x, tree.y) > 2
            or M.gatherers(tree.id) > 0 then return end
    rm.stalled_trees = rm.stalled_trees or {}
    if rm.stalled_trees[tree.id] == tree.amount then return end
    rm.stalled_trees[tree.id] = tree.amount
    print(string.format("classic_lua cutters.stall worker=%d at=%d,%d tree=%d site=%d,%d left=%d",
        worker.id, worker.x, worker.y, tree.id, tree.x, tree.y, tree.amount))
end

-- FindForestTarget: a tree of the forest nearest the town centre on the unit's land. DEVIATION: the port takes the
-- explored tree nearest the town (the original walks the continent manager's forests nearest first, single trees
-- only for fewer than 8 gatherers)
function M.find_forest_target(view, memory, count, unit, inspect)
    local tx, ty = town(view)
    if tx == nil then
        return nil
    end
    local stalled = memory.rm and memory.rm.stalled_trees
    local retry
    for _, id in ipairs(ai.resources{kind = "wood", near = {tx, ty, 60}, limit = 12}) do
        local u = M.unit(id)
        if u ~= nil and (unit == nil or ai.reach(unit.x, unit.y, u.x, u.y)) and M.travel_clear(memory, unit, u, "gather", inspect) then
            if inspect then return u end
            if not stalled or not stalled[id] or stalled[id] ~= u.amount then
                if stalled then stalled[id] = nil end
                return safer_tree(view, memory, unit, u, tx, ty)
            end
            -- Try this tree again if all alternatives fail, or when
            -- another worker has actually taken wood from it.
            retry = retry or u
        end
    end
    if retry then return safer_tree(view, memory, unit, retry, tx, ty) end
    return nil
end

-- the own docks
local function docks()
    local out = {}
    for _, id in ipairs(ai.units{type = C.dock, built = true}) do
        local u = M.unit(id)
        if u ~= nil then
            out[#out + 1] = u
        end
    end
    return out
end

-- A clear school can still require sailing past a shore gun. Test
-- both endpoints separately from the closest point inside the leg.
local function crosses_fire(a, b, gun)
    local dx, dy = b.x - a.x, b.y - a.y
    local tx, ty = gun.x - a.x, gun.y - a.y
    local along = dx * tx + dy * ty
    local length = dx * dx + dy * dy
    if along <= 0 or along >= length then return false end
    local cross = dx * ty - dy * tx
    return cross * cross <= gun.r2 * length
end

-- A remembered battery covers its route until the site clears.
-- Mobile threats can break a trip only while they remain in sight.
-- The wider buffer for choosing new schools stays in exposed_fish.
local function fishing_guns(boat, hull)
    local u = boat and M.unit(boat.id)
    local name = u and u.type or hull or T.fishing_boat_class(ERA.stone)
    return M.memo("fishing_guns:" .. name, function()
        local guns = require("classic_lua.coast").batteries(name, 2)
        for _, id in ipairs(ai.seen{enemy=true, armed=true, category="ship"}) do
            local ship = ai.unit(id)
            if ship and ship.category == "ship" and (ship.range or 0) > 0 and ai.can_hurt(ship.type, name) then
                local r = (ship.range + 99) // 100 + 1
                guns[#guns+1] = {x=ship.x, y=ship.y, r=r, r2=r*r, id=id, type=ship.type}
            end
        end
        return guns
    end)
end

local function in_range(boat, guns)
    -- Escape the deeper firing arc first if two guns overlap.
    local danger, exposure
    for _, gun in ipairs(guns) do
        local here = gun.r2 - d2(boat.x, boat.y, gun.x, gun.y)
        if here >= 0 and (not exposure or here > exposure) then
            exposure, danger = here, gun
        end
    end
    return danger
end

local function crossing(a, b, guns)
    for _, gun in ipairs(guns) do
        if d2(b.x, b.y, gun.x, gun.y) <= gun.r2 or crosses_fire(a, b, gun) then return gun end
    end
end

-- Several crews can share a dock. Check its return routes once per
-- step. The leg from the boat itself always uses its current position.
local function fishing_risk(boat, dock, school, guns)
    if #guns == 0 then return end
    guns.routes = guns.routes or {}
    local routes = guns.routes[dock.id]
    if not routes then
        routes = {}
        guns.routes[dock.id] = routes
    end
    if routes[school.id] == nil then
        routes[school.id] = crossing(dock, school, guns) or false
    end
    return routes[school.id] or crossing(boat, school, guns)
end

local function exposed_fish(u)
    local ships = M.memo("fishing_threats", function()
        local result = {}
        for _, m in ipairs(ai.memory{enemy = true, armed = true}) do
            if class_of(m.type).category == "ship" then result[#result + 1] = m end
        end
        return result
    end)
    for _, m in ipairs(ships) do
        if d2(u.x, u.y, m.x, m.y) <= 100 then return true end
    end
    return false
end

-- A gather order can be accepted even when a coast separates
-- the boat from the fish. Keep unknown water open to exploration.
local function fishing_sea(u)
    local seas = M.memo("fishing_seas", function() return {} end)
    if seas[u.id] == nil then
        local tile = ai.tile(u.x, u.y)
        seas[u.id] = (tile and tile.sea) or 0
    end
    return seas[u.id]
end

local function same_sea(sea, u)
    if sea == 0 then return true end
    local other = fishing_sea(u)
    return other == 0 or sea == other
end

-- Use the same local waters as the estimate of demand in econ.lua.
-- A dock might be on shore, with an unknown sea until a hull sails.
M.FISHING_RADIUS2 = 30^2

function M.fishing_job(memory, dock, name, scout)
    local guns = fishing_guns(nil, name)
    local sea = fishing_sea(dock)
    if in_range(dock, guns) or exposed_fish(dock) then return false end
    if scout then return true end
    for _, id in ipairs(M.state(memory).fish) do
        local u = M.unit(id)
        if u and (u.amount or 0) > 0 and d2(dock.x, dock.y, u.x, u.y) <= M.FISHING_RADIUS2
                and same_sea(sea, u) and has_room(memory, u)
                and not crossing(dock, u, guns) and not exposed_fish(u) then
            return true
        end
    end
    return false
end

-- A sailing boat can report move with no target. Changing schools
-- whenever one slot opens can turn it around every employment scan.
-- Keep the last accepted job only while the boat is closing on it.
function M.continue_fishing(boat, trip)
    if boat.action ~= "move" or not trip.site or not trip.x or not trip.y then return false end
    -- The active gather goal also reserves the boat's place at the
    -- school. Preserve that assignment even when the school is full.
    assignments()
    if sStep.jobs[boat.id] ~= trip.site then return false end
    local u = M.unit(trip.site)
    if not u or (u.amount or 0) <= 0 or not same_sea(fishing_sea(boat), u)
            or exposed_fish(u) or d2(boat.x, boat.y, u.x, u.y) >= d2(trip.x, trip.y, u.x, u.y) then
        return false
    end
    if not trip.sailing then
        print(string.format("classic_lua fishing.keep boat=%d at=%d,%d site=%d to=%d,%d",
            boat.id, boat.x, boat.y, u.id, u.x, u.y))
        trip.sailing = true
    end
    trip.x, trip.y, trip.left = boat.x, boat.y, u.amount
    return true
end

-- Fish can be reassigned by the native gather goal. Check the live
-- job, including a sail under a Move, instead of the last Lua order.
function M.fishing_threat(boat)
    assignments()
    local id = sStep.jobs[boat.id]
    local site = id and M.unit(id)
    if not id and boat.action ~= "idle" and boat.action ~= "explore" then return end
    local guns = fishing_guns(boat)
    return in_range(boat, guns) or (site and crossing(boat, site, guns))
end

-- With no alternative job, stop short of the gun. A boat already
-- within reach needs a clear way out. Gain as much distance as possible
-- along a short stretch of open water.
local function escape_fishery(boat, gun)
    local start = d2(boat.x, boat.y, gun.x, gun.y)
    if start > gun.r2 then return end
    local sea = fishing_sea(boat)
    if sea == 0 then return end
    -- Leave the worst firing arc without trading it for another.
    -- Only guns within a six-tile diagonal can cover the escape.
    local nearby = {}
    for _, other in ipairs(fishing_guns(boat)) do
        if other.id ~= gun.id and d2(boat.x, boat.y, other.x, other.y) <= (other.r + 9)^2 then
            nearby[#nearby + 1] = other
        end
    end
    local best, bx, by = start - gun.r2
    for dx = -1, 1 do
        for dy = -1, 1 do
            if dx ~= 0 or dy ~= 0 then
                for i = 1, 6 do
                    local x, y = boat.x + i * dx, boat.y + i * dy
                    local gap = d2(x, y, gun.x, gun.y)
                    if gap <= start then break end
                    local tile = ai.tile(x, y)
                    -- Shallows can have both a continent and a sea.
                    if not tile or tile.sea ~= sea then break end
                    local clearance = gap - gun.r2
                    for _, other in ipairs(nearby) do
                        clearance = math.min(clearance, d2(x, y, other.x, other.y) - other.r2)
                    end
                    if clearance > best then best, bx, by = clearance, x, y end
                end
            end
        end
    end
    return bx, by
end

function M.break_trip(boat, gun)
    local x, y = escape_fishery(boat, gun)
    local code
    if x then code = ai.move({boat.id}, x, y, {forced=true})
    elseif boat.action ~= "idle" then code = ai.stop({boat.id}) end
    if code == "ok" then
        assign(boat.id, nil)
        M.touch(boat.id)
        print(string.format("classic_lua fishing.peel boat=%d at=%d,%d threat=%d to=%d,%d",
            boat.id, boat.x, boat.y, gun.id, x or boat.x, y or boat.y))
    end
end

-- The spear opening minimizes the return trip. Other openings prefer
-- fish outside the eight-tile radius of all docks, then any with room.
function M.find_fish(memory, dock, boat, previous)
    local sea = boat and fishing_sea(boat) or 0
    local rm = M.state(memory)
    local list, danger = {}, false
    local guns = memory.spears and boat and fishing_guns(boat)
    if guns and in_range(boat, guns) then return nil, true end
    for _, id in ipairs(rm.fish) do
        local u = M.unit(id)
        if u and (u.amount or 0) > 0 and same_sea(sea, u) then
            local gun = guns and fishing_risk(boat, dock, u, guns)
            if gun then
                danger = true
                if boat and sStep.time >= (rm.next_fish_log or 0) then
                    rm.next_fish_log = sStep.time + 60000
                    print(string.format("classic_lua fishing.skip boat=%d at=%d,%d fish=%d to=%d,%d threat=%d at_gun=%d,%d",
                        boat.id, boat.x, boat.y, id, u.x, u.y, gun.id, gun.x, gun.y))
                end
            elseif not (memory.spears and exposed_fish(u)) then
                list[#list + 1] = u
            end
        end
    end
    table.sort(list, function(a, b)
        local da, db = d2(a.x, a.y, dock.x, dock.y), d2(b.x, b.y, dock.x, dock.y)
        if da ~= db then
            return da < db
        end
        return a.id < b.id
    end)
    local ds = not memory.spears and docks()
    for _, u in ipairs(list) do
        if has_room(memory, u) then
            -- A school near the dock may be a long sail around a
            -- headland. An idle boat with an unchanged order gets a
            -- closer option from the same safe list, if one exists.
            if previous and boat and boat.action == "idle"
                    and previous.site == u.id and previous.left == u.amount then
                local best, dist = u, d2(boat.x, boat.y, u.x, u.y)
                for _, other in ipairs(list) do
                    local gap = d2(boat.x, boat.y, other.x, other.y)
                    if gap < dist and has_room(memory, other) then
                        best, dist = other, gap
                    end
                end
                if best ~= u then
                    print(string.format("classic_lua fishing.retry boat=%d at=%d,%d from=%d to=%d left=%d", boat.id,
                        boat.x, boat.y, u.id, best.id, u.amount))
                    return best
                end
            end
            if memory.spears then return u end
            local free = true
            for _, d in ipairs(ds) do
                if d2(d.x, d.y, u.x, u.y) <= 64 then
                    free = false
                end
            end
            if free then
                return u
            end
        end
    end
    for _, u in ipairs(list) do
        if has_room(memory, u) then
            return u
        end
    end
    return nil, danger
end

-- One spare fishing boat scouts each sea. The previous scout can be
-- working again or gone. Accepted orders take effect on the next tick.
function M.look_for_fish(rm, boat)
    local sea = fishing_sea(boat)
    sStep.scouted = sStep.scouted or {}
    if sStep.scouted[sea] then return end
    local scouts = rm.sea_scouts or {}
    local last = scouts[sea]
    if last and last ~= boat.id then
        local active = M.unit(last)
        if active and not active.gathers and active.action ~= "gather" and active.action ~= "idle" then
            return
        end
    end
    if ai.explore({boat.id}) == "ok" then
        scouts[sea] = boat.id
        rm.sea_scouts = scouts
        sStep.scouted[sea] = true
        M.touch(boat.id)
    end
end

function M.nearest_dock(unit)
    local best, bd
    for _, d in ipairs(docks()) do
        local dd = d2(d.x, d.y, unit.x, unit.y)
        if bd == nil or dd < bd then
            best, bd = d, dd
        end
    end
    return best
end

local function field_status(memory, u, assigned)
    if u.built and (assigned or M.gatherers(u.id)) > 0 then return "staffed" end
    if M.danger_at(memory, u.x, u.y) then return "recent" end
    if M.enemy_near(u.x, u.y) then return "enemy" end
    return "free"
end

-- Count only fields that workers can return to safely. Use this same
-- list to assign gatherers and builders when the raid has passed.
function M.farms(memory, built, max, trace)
    local out = {}
    local sites = trace and built and {}
    local omitted, partial = 0, 0
    local farm = memory.civ ~= nil and memory.civ.farm_type or C.farm
    for _, id in ipairs(ai.units{type = farm}) do
        if #out >= max then
            partial = 1
            break
        end
        local u = M.unit(id)
        if u ~= nil and u.built == built then
            local status = field_status(memory, u)
            if status == "free" then out[#out + 1] = u end
            -- Capture the actual vacancy decision, before orders change
            -- the crew counts. Never extend the search for the trace.
            if sites and status ~= "staffed" then
                if #sites < 8 then
                    sites[#sites + 1] = string.format("%d:%d,%d:%s", id, u.x, u.y, status)
                else
                    omitted = omitted + 1
                end
            end
        end
    end
    if sites and #sites > 0 then
        print(string.format("classic_lua supply.plots vacant=%d partial=%d omitted=%d sites=%s",
            #out, partial, omitted, table.concat(sites, "/")))
    end
    return out
end

-- ---------------------------------------------------------------------------------------------------------------
-- the danger zones (EECPRMNoteDanger / EECPRMResourceInDanger; the personality's militia or a human's hits): the
-- port reads them from its own hits (main.lua notes them): a tile within kDangerRange 10 of a hit in the last 30 s

function M.danger_at(memory, x, y)
    local zones = memory.rm ~= nil and memory.rm.danger or nil
    if zones == nil then
        return false
    end
    for _, z in ipairs(zones) do
        if d2(z.x, z.y, x, y) <= 100 then
            return true
        end
    end
    return false
end

-- the herds given up (DEVIATION, fog: the port sees fewer herds near home and hunts far ones under the enemy's towers,
-- where the engine carries its hunters on from animal to animal; 145 citizens killed by towers in 32 games against
-- the C++'s 40): where an enemy tower killed a hunter, no game within 12 tiles is hunted for 10 minutes, and the
-- hunters there leave it (AI_RESEARCH 8.61)
-- A soldier killing an outlying hunter also closes that ground to the
-- crew and its replacements. Keep hunting inside the defended core.
-- Old records have no mobile flag and retain the original tower rule.
M.HERD_BAN_RANGE, M.HERD_BAN_MS = 12, 600000

function M.herd_banned(memory, x, y)
    local bans = memory.rm ~= nil and memory.rm.herd_bans or nil
    if bans == nil then
        return false
    end
    for _, b in ipairs(bans) do
        if d2(b.x, b.y, x, y) <= M.HERD_BAN_RANGE * M.HERD_BAN_RANGE
                and (not b.mobile or not require("classic_lua.dispatch").in_core(memory, x, y)) then
            return true
        end
    end
    return false
end

function M.is_animal(id)
    local u = id ~= nil and M.unit(id) or nil
    return u ~= nil and class_of(u.type).family == FAMILY_ANIMAL
end

-- ---------------------------------------------------------------------------------------------------------------
-- SendToGather: an idle citizen (or one already gathering) to a resource; on the lists under its resource

function M.send_to_gather(memory, id, res)
    if memory.dispatch then
        local w = M.unit(id)
        local site = res.x and res or M.unit(res.id)
        if not w or not site or not M.travel_clear(memory, w, site, "gather", true) then return false end
    end
    local rm = M.state(memory)
    assignments()
    local code = ai.gather({id}, res.id)
    M.touch(id)
    if code ~= "ok" then
        return false
    end
    if memory.field_trips then memory.field_trips[id] = nil end
    local scouts = memory.dispatch and memory.dispatch.scouts
    if scouts then scouts[id] = nil end
    if res.kind == "wood" and memory.t and not memory.t.deathmatch then
        rm.cutting = rm.cutting or {}
        local trip = rm.cutting[id]
        -- Refreshing the same order during an attack preserves the hit.
        -- Never transfer it to another tree or across a change of jobs.
        local hit = trip and trip.tree == res.id and not trip.reassigned and trip.hit or nil
        rm.cutting[id] = {tree = res.id, time = sStep.time, hit = hit, amount = res.amount}
        local risk = sStep.reopen and sStep.reopen[res.id]
        if risk then
            risk.trial = id
            sStep.reopen[res.id] = nil
            print(string.format("classic_lua cutters.try worker=%d tree=%d", id, res.id))
        end
    elseif rm.cutting then
        rm.cutting[id] = nil
    end
    assign(id, res.id)
    M.remove_gatherer(rm, id)
    M.add_gatherer(rm, id, res.kind)
    -- On the approach the citizen can report move with no target. Keep
    -- the accepted assignment until another job or a recall replaces it.
    if MINERALS[res.kind] then
        rm.mine_orders = rm.mine_orders or {}
        rm.mine_orders[id] = res.id
        require("classic_lua.dispatch").miner_sent(id, res)
        for _, t in ipairs(memory.worker_towers or {}) do
            if mine_blocked(t, res.id) then
                print(string.format("classic_lua tower.local worker=%d patch=%d kind=%s tower=%d,%d",
                    id, res.id, res.kind, t.x, t.y))
                break
            end
        end
    end
    return true
end

local function patch_status(memory, origin, c, u, n, limit)
    if (u.amount or 0) <= 0 then return "empty" end
    if not c.active then return "inactive" end
    if n >= limit then return "full" end
    local blocked, why = M.tower_risk(memory, origin, u, true)
    if blocked then return why end
    if M.danger_at(memory, u.x, u.y) then return "recent" end
    if require("classic_lua.dispatch").mining_risk(memory, u) then return "enemy" end
    if not ai.reach(origin.x, origin.y, u.x, u.y) then return "disconnected" end
    if not require("classic_lua.dispatch").mine_ready(memory, u) then return "unguarded" end
    return "open"
end

-- Count land jobs separately from fishing boats. An occupied job still
-- counts during an alarm, but a lost worker leaves no opening at a
-- dangerous site until it is safe to send a replacement.
function M.land_jobs(view, memory)
    local rm = M.state(memory)
    local tx, ty = town(view)
    if not tx then return 0, 0, 0, 0 end
    local origin = {x = tx, y = ty}
    local limit = T.b(memory, "mining_limit")
    -- Take a private count. Rebalancing may free jobs later in this
    -- step, before the assignment pass takes its own snapshot.
    local assigned = ai.gatherers()
    local patches, fields, hunt, wood = 0, 0, 0, 0
    local unguarded, worked
    local manual = not M.automatic_fields(memory)
    for _, c in ipairs(rm.centres) do
        if c.active then
            for _, id in ipairs(c.u) do
                local u = M.unit(id)
                if u and (u.amount or 0) > 0 and (u.kind ~= "food" or manual) then
                    local n = assigned[id] or 0
                    local state = patch_status(memory, origin, c, u, n, limit)
                    patches = patches + (state == "open" and limit or math.min(n, limit))
                    -- Report empty metal patches separately. Their jobs
                    -- stay closed until the site actually has cover.
                    if state == "unguarded" and n == 0 and (u.kind == "gold" or u.kind == "iron") then
                        unguarded = unguarded or {}
                        unguarded[#unguarded+1] = u
                    elseif n >= 3 and (u.kind == "gold" or u.kind == "iron") and d2(tx, ty, u.x, u.y) >= 10^2 then
                        worked = true
                    end
                end
            end
        end
    end
    if manual then
        local farm = memory.civ and memory.civ.farm_type or C.farm
        for _, id in ipairs(M.of_type(farm)) do
            local u = M.unit(id)
            if u and u.built then
                local status = field_status(memory, u, assigned[id] or 0)
                if status == "staffed" or (status == "free" and ai.reach(tx, ty, u.x, u.y)) then
                    fields = fields + 1
                end
            end
        end
        -- Same local hunting allowance as the food planner.
        for _, id in ipairs(rm.mines) do
            local u = M.unit(id)
            if u and (u.amount or 0) > 0 and d2(tx, ty, u.x, u.y) <= M.HUNT_RANGE * M.HUNT_RANGE
                and M.hunt_allowed(memory, u) and not M.herd_banned(memory, u.x, u.y) and not M.danger_at(memory, u.x, u.y)
                and not M.enemy_near(u.x, u.y) and ai.reach(tx, ty, u.x, u.y) then
                hunt = hunt + 1
                if hunt == M.HUNT_SLOTS then break end
            end
        end
    end
    -- Allow for the forest before the opening scout finds it. Until
    -- the stock recovers count active cutters up to four crews. Idle
    -- workers sent to trees must not create unbounded hiring demand.
    local p = memory.t.personality
    if view.era == ERA.prehistoric or #rm.lists.wood > 0 or M.find_forest_target(view, memory, 0, origin, true) then
        wood = p.wood_slots
        if view.stock.wood < p.surplus then
            wood = math.max(wood, math.min(#rm.lists.wood, 4 * p.wood_slots))
        end
    end
    return patches, fields, hunt, wood, unguarded, worked
end

-- Capture the live ranges once for all three mineral surveys. A
-- foundation and an armed tower have different jobs in the report.
-- Avoid the planning cache here. This pass may have just placed one.
local function report_guards(view, memory, over)
    if over(850) then return end
    local class = T.guard(view)
    local info = class and ai.class(class)
    if not info then return end
    -- The planned class can lag a conversion until the next tree
    -- refresh. Count the actual buildings, including replacements.
    local ids, entries, queued = {}, {}, 0
    local buildings = ai.units{category="building"}
    if #buildings > 0 then
        local types = ai.get(buildings, {"type"}).type
        for i, id in ipairs(buildings) do
            local name = types[i]
            if name == class or (name and name:find("^b_guard_tower_")) then
                ids[#ids+1] = id
            end
        end
        if over(875) then return end
    end
    for _, list in ipairs(memory.bm and memory.bm.q or {}) do
        for _, req in ipairs(list) do
            if req.class == class then queued = queued + 1 end
        end
    end
    if #ids > 0 then
        local towers = ai.get(ids, {"x", "y", "built", "range", "attack"})
        for i, id in ipairs(ids) do
            if i % 8 == 0 and over(900) then return end
            if towers.x[i] then
                local status = not towers.built[i] and "pending" or (towers.attack[i] or 0) > 0 and "armed" or "idle"
                entries[#entries+1] = string.format("%d:%d,%d:%d:%s",
                    id, towers.x[i], towers.y[i], towers.range[i] or 0, status)
            end
        end
    end
    -- The trace keeps 400 bytes of each line. Split the list even
    -- when the current IDs and positions would fit a longer batch.
    local size = 6
    local parts = math.max(1, (#entries + size - 1) // size)
    local stone = ai.stock().stone
    for i = 1, parts do
        local list = table.concat(entries, "/", (i-1)*size+1, math.min(i*size, #entries))
        print(string.format("classic_lua supply.guards class=%s price=%d stone=%d queued=%d count=%d part=%d/%d towers=%s",
            class, info.cost.stone or 0, stone, queued, #entries, i, parts, list ~= "" and list or "-"))
    end
end

-- End-of-step snapshot. Read the same field exclusions and tower
-- warnings the job search uses, without queuing work or consuming its
-- rate-limited tower log. A route from town is a reference point only.
function M.supply(view, memory)
    if view.era < ERA.copper or M.automatic_fields(memory) or memory.t.deathmatch or view.town_x < 0 then return end
    local over = require("lib.groups").over_share
    if over(750) then return end
    local rm = memory.rm
    local spare = M.total_gatherers(rm)
    for _, r in ipairs(RES) do spare = spare - rm.wanted[r] end
    local farm = memory.civ and memory.civ.farm_type or C.farm
    -- A stop or promotion can interrupt a gatherer after the planner
    -- counted it. Sample live orders without changing the planning cache.
    local live = ai.gatherers()
    local finished = {staffed = 0, free = 0, recent = 0, enemy = 0}
    local plots = {free = 0, recent = 0, enemy = 0}
    for i, id in ipairs(ai.units{type = farm}) do
        if i % 8 == 0 and over(850) then return end
        local u = M.unit(id)
        if u then
            local counts = u.built and finished or plots
            local status = field_status(memory, u, live[id] or 0)
            counts[status] = counts[status] + 1
        end
    end
    print(string.format("classic_lua supply.fields staffed=%d free=%d recent=%d enemy=%d unfinished=%d open=%d hit=%d unsafe=%d spare=%d",
        finished.staffed, finished.free, finished.recent, finished.enemy,
        plots.free + plots.recent + plots.enemy, plots.free, plots.recent, plots.enemy, spare))

    local origin = {x = view.town_x, y = view.town_y}
    local limit = T.b(memory, "mining_limit")
    -- Centres are ordered by distance to town. Limit each line to
    -- eight sites and indicate when there are more beyond the sample.
    local sites = {gold = {}, iron = {}, stone = {}}
    local omitted = {gold = 0, iron = 0, stone = 0}
    local orders = {gold = 0, iron = 0, stone = 0}
    for _, c in ipairs(rm.centres) do
        if over(850) then return end
        for _, id in ipairs(c.u) do
            local u = M.unit(id)
            local out = u and sites[u.kind]
            if out then
                local n = live[id] or 0
                orders[u.kind] = orders[u.kind] + n
                if #out >= 8 then
                    omitted[u.kind] = omitted[u.kind] + 1
                else
                    out[#out + 1] = string.format("%d:%d,%d:%d:%s", id, u.x, u.y, n,
                        patch_status(memory, origin, c, u, n, limit))
                end
            end
        end
    end
    for _, r in ipairs({"gold", "iron", "stone"}) do
        print(string.format("classic_lua supply.mines kind=%s want=%d assigned=%d limit=%d from=%d,%d orders=%d omitted=%d sites=%s",
            r, rm.wanted[r], #rm.lists[r], limit, origin.x, origin.y, orders[r], omitted[r], table.concat(sites[r], "/")))
    end
    report_guards(view, memory, over)
end

return M
