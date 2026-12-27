-- EECPUnitManager in Lua (the classic port; ORIGIN in this folder): the unit requests in per-epoch FIFOs, the citizens
-- wanted, the production started at the least busy producers (ai.train), and EEComputerPlayer::CanAfford (the epoch
-- reserve and the personality's rules the classic checks before it pays). require("classic_lua.units").
--
-- Memory (memory.um): req[epoch + 1] = {{class = name, n = count}, ...}; waiting[class] = count.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C

local M = {}

local RES = R.RES

function M.state(memory)
    local um = memory.um
    if um == nil then
        um = {req = {}, waiting = {}, enabled = false}
        for e = 1, memory.t.epoch_count do
            um.req[e] = {}
        end
        memory.um = um
    end
    return um
end

-- ---------------------------------------------------------------------------------------------------------------
-- the tech tree as the classic reads it (EETechTreeNode): a class -> its tech's epoch, producers and cost; a tech id ->
-- its record. Rebuilt every epoch and every 30 s (ai.techs; the availability changes). The scripts decide on this copy,
-- so memory.tree keeps what can change in it (the flags and the price): a reload reads the same copy until its turn to
-- be rebuilt, not a newer one.

local TREE_MS = 30000
local FLAGS = {"researched", "available", "obsolete", "producible", "affordable"}
local sTree = {epoch = -1, list = {}}
local sMemory = nil

function M.bind_tree(memory)
    sMemory = memory
end

-- (the copy as ai.techs packs it; false when it is not of this list of techs: the tables changed since the save)
local function unpack_techs(list, saved)
    local rows = {}
    for row in saved:gmatch("[^;]+") do
        local v = {}
        for n in row:gmatch("[^,]+") do v[#v + 1] = math.tointeger(tonumber(n)) end
        rows[#rows + 1] = v
    end
    if #rows ~= #list then return false end
    for i, t in ipairs(list) do
        if rows[i][1] ~= t.id then return false end
    end
    for i, t in ipairs(list) do
        local v = rows[i]
        for k, name in ipairs(FLAGS) do t[name] = v[2] & 1 << (k - 1) ~= 0 end
        t.obsolete_epoch = v[3]
        for k, r in ipairs(RES) do t.cost[r] = v[3 + k] end
    end
    return true
end

function M.tree(view)
    if sTree.epoch ~= view.epoch or sTree.time == nil or view.time - sTree.time >= TREE_MS then
        local before = ai.used()
        -- (the records are kept and brought up to date in place: nothing may hold one past its step)
        local list, packed, same = ai.techs{epoch = view.epoch_count - 1, into = sTree.list}
        local byClass, byId, time = sTree.byClass, sTree.byId, view.time
        local saved = sMemory and sMemory.tree
        if sTree.time == nil and saved and saved.epoch == view.epoch and view.time - saved.time < TREE_MS
                and unpack_techs(list, saved.techs) then
            time = saved.time
        elseif sMemory then
            sMemory.tree = {epoch = view.epoch, time = time, techs = packed}
        end
        if not same or byId == nil then
            byClass, byId = {}, {}
            for _, t in ipairs(list) do
                byId[t.id] = t
                if t.makes ~= nil and byClass[t.makes] == nil then
                    byClass[t.makes] = t
                end
            end
        end
        sTree = {epoch = view.epoch, time = time, built = view.time, byClass = byClass, byId = byId, list = list,
                 work = ai.used() - before}
    end
    return sTree
end

-- A reload rebuilds the tree in a different step. Charging those reads to
-- the group scheduler can drop an order and change the next group cursor.
function M.tree_work(view)
    return sTree.built == view.time and sTree.work or 0
end

function M.class_tech(view, class)
    local tree = M.tree(view)
    local own = R.class_of(class).tech
    if own ~= nil and tree.byId[own] ~= nil then
        return tree.byId[own]
    end
    return tree.byClass[class]
end

-- Expansionism replaces the settlement with a directly buildable Town
-- Center. Only switch when the replacement really is available.
function M.drop_class(view)
    local settlement = M.class_tech(view, C.settlement)
    if not settlement or not settlement.producible then
        local center = M.class_tech(view, C.town_center)
        if center and center.producible then return C.town_center, center end
    end
    return C.settlement, settlement
end

-- the scaled cost of a class (as the player pays it now)
function M.cost(class)
    local c = R.class_of(class)
    return ai.class(class) ~= nil and ai.class(class).cost or (c.cost or {})
end

-- the cost the needs ledger counts (EECPResourceManager::AddCosts: the tech's listed cost, ScaleCost'ed; GetCost's
-- epoch and upgrade factors left out - the future research sentinel's listed cost is what pulls the classic's
-- first gatherers to stone and iron)
function M.ledger_cost(class)
    local c = R.class_of(class)
    return c.data_cost or c.cost or {}
end

local function sum_cost(cost)
    local s = 0
    for _, r in ipairs(RES) do
        s = s + (cost[r] or 0)
    end
    return s
end

-- ---------------------------------------------------------------------------------------------------------------
-- counts (GetCount, the own units of a class; GetNumWorkers; CountMilitaryUnits)

function M.count(class)
    return #R.of_type(class)
end

function M.workers(view, memory)
    -- The army counts every fishing boat against the worker limit.
    -- Missing a class here makes us train citizens just to delete them.
    return #R.of_type(C.citizen) + #R.of_type(C.female_citizen) + view.boats
end

function M.is_military_class(class)
    local c = R.class_of(class)
    local k = c.category
    return k ~= nil and k ~= "citizen" and k ~= "boat" and k ~= "building" and (c.attack or 0) > 0
end

-- the military units and the military requests (CountMilitaryUnits(false, inRequests))
function M.military(view, memory, requests)
    local n = #ai.units{category = "soldier"} + #ai.units{category = "siege"} + #ai.units{category = "ship"}
        + #ai.units{category = "air"}
    if requests then
        local um = M.state(memory)
        for e = 1, #um.req do
            for _, q in ipairs(um.req[e]) do
                if M.is_military_class(q.class) then
                    n = n + q.n
                end
            end
        end
    end
    return n
end

-- the military being made at the own buildings: the item in production and the queue behind it (GatherUnits' last
-- loop, CountRequest per queued military class)
function M.military_in_production(view)
    -- (once a step: a late game's 300 buildings read for every request and the standing army's count passed the
    -- step's instruction budget at 83 minutes)
    return R.memo("military_in_production", function()
        return M.military_in_production_now(view)
    end)
end

function M.military_in_production_now(view)
    local n = 0
    local ids = ai.units{category = "building", built = true}
    if #ids == 0 then
        return 0
    end
    local cols = ai.get(ids, {"producing", "queued"})
    local tree = M.tree(view)
    local function count(tid)
        local t = tid ~= nil and tree.byId ~= nil and tree.byId[tid] or nil
        if t ~= nil and t.makes ~= nil and M.is_military_class(t.makes) then
            n = n + 1
        end
    end
    for k = 1, #ids do
        count(cols.producing[k])
        for _, q in ipairs(cols.queued[k] or {}) do
            count(q)
        end
    end
    return n
end

-- IsRequested: any epoch's list holds the class
function M.is_requested(memory, class)
    local um = M.state(memory)
    for e = 1, #um.req do
        for _, q in ipairs(um.req[e]) do
            if q.class == class then
                return true
            end
        end
    end
    return false
end

-- the producers of a class (its tech's producer classes) that are built and own: {records}
function M.producers(view, class, built_only)
    local t = M.class_tech(view, class)
    local out = {}
    if t == nil then
        return out
    end
    for _, p in ipairs(t.producers or {}) do
        for _, id in ipairs(R.of_type(p)) do
            local u = R.unit(id)
            if u ~= nil and (not built_only or u.built) then
                out[#out + 1] = u
            end
        end
    end
    return out
end

-- Count paid training, both the current item and the queue behind it.
local function production(view, class)
    local t = M.class_tech(view, class)
    if not t then return 0 end
    local count = 0
    for _, u in ipairs(M.producers(view, class, true)) do
        if u.producing == t.id then
            count = count + 1
        end
        for _, q in ipairs(u.queued or {}) do
            if q == t.id then
                count = count + 1
            end
        end
    end
    return count
end

function M.in_production(view, class)
    return production(view, class) > 0
end

-- HasUnfinished: a building of the class not yet finished
function M.has_unfinished(class)
    for _, id in ipairs(ai.units{type = class}) do
        local u = R.unit(id)
        if u ~= nil and not u.built then
            return true
        end
    end
    return false
end

-- ---------------------------------------------------------------------------------------------------------------
-- EEComputerPlayer::CanAfford (the classic engine's override; a Lua seat's engine check is the plain one, so the port
-- makes the classic's checks before it orders: docs/Ai/AI_LUA_UNITS.md decision 1)

local RECOVERY = 12   -- kCPRecoveryCitizens
-- New (AI_RESEARCH 8.85): citizens are trained past the epoch reserve while the player has fewer workers than this
-- (the C++: below RECOVERY only). The reserve had held the food for the next epoch while the economy was too small to
-- fill it, and the port's citizens stalled for 15-20 minutes; the advance now waits for an economy that carries it
-- (32 seeds: Prehistoric land 22-3 against 13-13, a Stone Age start on land 14-9 against 2-21, a Copper Age start on
-- the islands 19-0 against 3-18)
local RESERVE_FREE_WORKERS = 50
local FULL_ONCE_ORDERED = true

-- EECPArmyThreat: enemy soldiers within 40 tiles of the town centre stronger (hit points x attack) than the own army;
-- for 4 minutes. DEVIATION (fog): the soldiers seen (the original reads every player's units)
function M.army_threat(view, memory)
    local cp = memory.cp
    if cp.threat_checked ~= nil and view.time - cp.threat_checked < 5000 then
        return view.time < (cp.threat_until or 0)
    end
    cp.threat_checked = view.time
    local tx, ty = R.town(view)
    if tx == nil then
        return view.time < (cp.threat_until or 0)
    end
    local ehp, eat = 0, 0
    for _, id in ipairs(ai.seen{enemy = true, category = "soldier", near = {tx, ty, 40}}) do
        local u = R.unit(id)
        if u ~= nil then
            ehp, eat = ehp + (u.hp or 0), eat + (u.attack or 0)
        end
    end
    local ohp, oat = 0, 0
    for _, id in ipairs(ai.units{category = "soldier"}) do
        local u = R.unit(id)
        if u ~= nil then
            ohp, oat = ohp + (u.hp or 0), oat + (u.attack or 0)
        end
    end
    if ehp > 0 and ehp * eat > ohp * oat then
        cp.threat_until = view.time + 240000
    end
    return view.time < (cp.threat_until or 0)
end

-- the soldiers and the soldiers in training (EECPCountSoldiers)
local function count_soldiers(view)
    local n = #ai.units{category = "soldier"}
    local tree = M.tree(view)
    for _, id in ipairs(ai.units{category = "building", built = true}) do
        local u = R.unit(id)
        if u ~= nil and u.producing ~= nil then
            local t = tree.byId[u.producing]
            if t ~= nil and t.makes ~= nil and M.is_military_class(t.makes) then
                n = n + 1
            end
        end
    end
    return n
end

-- the epoch pressure share of the pending advance's reserve (0..1000), and the pending epoch's cost (nil: none)
function M.reserve_share(view, memory)
    local C2 = require("classic_lua.civ")
    if memory.rs == nil or memory.rs.pending == nil or T.cheat(memory, "epochs") then
        return 0, nil
    end
    local p = memory.t.personality
    local pressure = C2.epoch_pressure_k(view, memory)
    local span = p.epoch_pressure_full_k - p.epoch_pressure_start_k
    if span <= 0 then
        return 0, nil
    end
    local share = (pressure - p.epoch_pressure_start_k) * 1000 // span
    if share > 1000 then
        share = 1000
    end
    -- New (AI_RESEARCH 8.88): the whole cost kept once the advance is ordered (the classic ramps the share up with
    -- the epoch pressure, and the research, the army and the citizens spent the food and gold meanwhile: the port
    -- ordered the Bronze Age at 90 minutes against the owner, who was in it, and had not paid it at 140). Always, by
    -- the owner's choice (2026-11-15, to reopen later): in the Copper repro it reaches Bronze in 26 of 32 games
    -- against 13 when kept only while an enemy is a whole epoch ahead, but the standard bench against the C++
    -- classic (32 seeds, 90 minutes) falls to 18-6-8 from 22-6-4
    if FULL_ONCE_ORDERED and C2.state(memory).advancing then
        share = 1000
    end
    local e = ai.epoch(memory.rs.pending)
    return share, e ~= nil and e.cost or nil
end

-- Which part of the reserve would this purchase spend?
local function draws_on(stock, cost, n, reserved, share)
    for _, r in ipairs(RES) do
        local c = (cost[r] or 0) * n
        local keep = (reserved[r] or 0) * share // 1000
        if c > 0 and keep > 0 and stock[r] - c < keep then return r end
    end
end

-- CanAfford(class or tech cost, n): the stock covers it, and the classic's rules hold
function M.can_afford(view, memory, cost, n, class, is_epoch)
    if is_epoch and T.cheat(memory, "epochs") then
        return true
    end
    for _, r in ipairs(RES) do
        if (cost[r] or 0) * n > view.stock[r] then
            return false
        end
    end
    if is_epoch or T.cheat(memory, "epochs") then
        return true
    end
    local threshold = RESERVE_FREE_WORKERS
    if memory.spears then
        -- Bank food for Stone earlier, then grow while saving for Copper.
        local opening = require("classic_lua.spears")
        if view.era == ERA.prehistoric then
            threshold = opening.free_workers(view, memory)
        elseif view.era == ERA.stone then
            if opening.save_wood(view, memory, class) then return false end
            if opening.first_boats(view, class) then return true end
            threshold = 75
        elseif view.era == ERA.copper and opening.save_materials(view, memory, class, cost, n) then
            return false
        end
    end
    local citizen = class == C.citizen or class == C.female_citizen
    local few = M.workers(view, memory) < RECOVERY
    if citizen and (few or M.workers(view, memory) < threshold) then
        return true
    end
    -- New (AI_RESEARCH 8.97): on island and planets maps the fishing boats, then the granary and its farms, are the
    -- food: the stock pays them whatever the epoch's reserve holds (with the whole advance kept once it is ordered, a
    -- Large Islands town with a dock had no boat all game)
    if (memory.t.island or memory.t.planets)
        and (class == C.granary or class == C.farm or class == T.fishing_boat_class(view.era)) then
        return true
    end
    -- military.prehistoric_army: the Prehistoric army cap unless a stronger enemy army is near
    local cap = view.era <= ERA.prehistoric and (memory.t.personality.prehistoric_army or 0) or 0
    if cap > 0 and class ~= nil and M.is_military_class(class) and count_soldiers(view) >= cap
        and not M.army_threat(view, memory) then
        return false
    end
    if not citizen and few then
        local cc = M.cost(C.citizen)
        for _, r in ipairs(RES) do
            local c = (cost[r] or 0) * n
            if c > 0 and (cc[r] or 0) > 0 and view.stock[r] - c < cc[r] then
                return false
            end
        end
    end
    local share, reserved = M.reserve_share(view, memory)
    if reserved == nil or share <= 0 then
        return true
    end
    -- economy.claim_needed: an advance that cannot be reached reserves nothing (a resource short with no gatherer)
    if memory.t.personality.claim_needed then
        local rm = R.state(memory)
        -- A lone miner under attack cannot finance the advance by itself.
        -- Keep the army rebuilding even if that worker resumed gathering.
        if n == 1 and view.era >= ERA.bronze and class and not citizen and M.hire_for_jobs(memory)
                and view.army_count < 16 and view.threat_strength > view.army_strength
                and R.class_of(class).category == "soldier" and R.class_of(class).domain == "land"
                and require("classic_lua.army").favorite_land_ok(class) then
            for _, kind in ipairs({"iron", "gold"}) do
                if #rm.lists[kind] == 1
                        and (reserved[kind] or 0) > view.stock[kind] + 3 * (view.income[kind] or 0)
                        and draws_on(view.stock, cost, n, reserved, share)
                        and view.army_count + M.military_in_production_now(view) + n <= 16 then
                    R.memo("metal_guard", function()
                        print(string.format("classic_lua defense.thin metal=%s army=%d class=%s n=%d",
                            kind, view.army_count, class, n))
                        return true
                    end)
                    return true
                end
            end
        end
        -- If the iron crew leaves while saving for Copper, keep paying
        -- for immediate defenders and workers. Only use the surplus to
        -- prepay a line of recruits. Spearmen need both food and iron.
        local hold = memory.spears and view.era == ERA.stone and share == 1000
            and (reserved.iron or 0) > view.stock.iron and #rm.lists.iron == 0
            and (citizen or class and R.class_of(class).category == "soldier")
        if hold then
            local free = 0
            for _, u in ipairs(M.producers(view, class, true)) do
                if u.queue == 0 then free = free + 1 end
            end
            if n <= free then return true end
        else
            for _, r in ipairs(RES) do
                if (reserved[r] or 0) > view.stock[r] and #rm.lists[r] == 0 then
                    -- Report the first check per step that can dip into Bronze
                    -- savings. Only the command receipt proves a purchase.
                    if view.era == ERA.copper and not citizen and share == 1000 and memory.civ and memory.civ.advancing
                        and (r == "iron" or r == "gold") then
                        R.memo("reserve_release", function()
                            local spent = draws_on(view.stock, cost, n, reserved, share)
                            if not spent then return end
                            print(string.format("classic_lua reserve.release kind=%s share=%d pending=1 gold=%d iron=%d"
                                .. " need=%d draw=%s class=%s n=%d", r, share, #rm.lists.gold, #rm.lists.iron,
                                reserved[r] - view.stock[r], spent, class or "tech", n))
                            return true
                        end)
                    end
                    return true
                end
            end
        end
    end
    return not draws_on(view.stock, cost, n, reserved, share)
end

-- ---------------------------------------------------------------------------------------------------------------
-- In the Low games eight workers covered nine out of ten construction
-- and repair samples. Keep four more available for immediate replacements.
local SPARE_CITIZENS = 12

function M.wanted_citizens(view, memory)
    return R.memo("wanted_citizens", function()
        return M.wanted_citizens_now(view, memory)
    end)
end

function M.hire_for_jobs(memory)
    local t = memory.t
    return t.personality.demand_split and not t.deathmatch and not t.island and not t.planets
end

function M.wanted_citizens_now(view, memory)
    local cap = view.population_cap
    local share_limit = cap * T.b(memory, "citizen_percentage_k") // 1000
    if M.hire_for_jobs(memory) then
        local patches, fields, hunt, wood = R.land_jobs(view, memory)
        local land = patches + fields + hunt + wood + SPARE_CITIZENS
        -- workers() includes fishing boats. Losing one must not open a land job.
        local target = math.min(share_limit, land + view.boats)
        if view.time % 60000 < 1000 then
            print(string.format("classic_lua labor.jobs patches=%d fields=%d hunt=%d wood=%d boats=%d"
                .. " spare=%d ceiling=%d land_target=%d", patches, fields, hunt, wood, view.boats,
                SPARE_CITIZENS, share_limit, math.max(0, target - view.boats)))
        end
        return target
    end
    -- Original planner and scenarios with different staffing rules.
    local wanted = share_limit
    local share = memory.t.personality.max_citizen_share_k or 0
    if share > 0 then
        local E = require("classic_lua.econ")
        local capacity = E.gather_capacity(view, memory, nil, true)
        local ceiling = cap * share // 1000
        if capacity > ceiling then
            capacity = ceiling
        end
        if capacity > wanted then
            wanted = capacity
        end
    end
    return wanted
end

-- ---------------------------------------------------------------------------------------------------------------
-- RequestUnits: a request in its class's epoch list (or more of an existing one), its cost into the needs; a new
-- request first needs a producer, else the cheapest available producer class is ordered

function M.request(view, memory, class, n)
    local um = M.state(memory)
    local t = M.class_tech(view, class)
    if t == nil or n <= 0 then
        return
    end
    local list = um.req[t.epoch + 1]
    if list == nil then
        return
    end
    local cost = M.ledger_cost(class)
    for _, q in ipairs(list) do
        if q.class == class then
            R.add_costs(memory, cost, n)
            q.n = q.n + n
            um.waiting[class] = (um.waiting[class] or 0) + n
            return
        end
    end
    local done = false
    local others = {}
    for _, p in ipairs(t.producers or {}) do
        if M.count(p) > 0 then
            done = true
            break
        end
        if p ~= C.citizen and p ~= C.town_center then
            others[#others + 1] = p
        end
    end
    if not done and #others > 0 then
        local B = require("classic_lua.build")
        table.sort(others, function(a, b)
            local ca, cb = sum_cost(M.cost(a)), sum_cost(M.cost(b))
            if ca ~= cb then
                return ca < cb
            end
            return a < b
        end)
        for _, p in ipairs(others) do
            local pt = M.class_tech(view, p)
            if pt ~= nil and pt.available then
                -- A space carrier is a mobile producer. The building flag
                -- also covers it, but citizens cannot construct one.
                if p == C.space_carrier then
                    if (um.waiting[p] or 0) == 0 and not M.in_production(view, p) then
                        M.request(view, memory, p, 1)
                    end
                elseif R.class_of(p).building then
                    B.queue(view, memory, p, false, false)
                else
                    M.request(view, memory, p, 1)
                end
                done = true
            end
        end
    end
    if done then
        R.add_costs(memory, cost, n)
        list[#list + 1] = {class = class, n = n}
        um.waiting[class] = (um.waiting[class] or 0) + n
    end
end

-- Release the unpaid portion exactly once. Started units are paid by
-- income and have already left the waiting count.
local function unrequest(memory, um, q, n)
    if n <= 0 then return end
    R.remove_costs(memory, M.ledger_cost(q.class), n)
    um.waiting[q.class] = math.max(0, (um.waiting[q.class] or 0) - n)
end

-- CancelRequest: up to n of a class's unstarted requests dropped (the earliest epochs' first); their costs leave the
-- needs. Returns how many
function M.cancel_request(memory, class, n)
    local um = M.state(memory)
    local left = n
    for e = 1, #um.req do
        local list = um.req[e]
        local k = 1
        while left > 0 and k <= #list do
            local q = list[k]
            if q.class == class then
                local take = math.min(left, q.n)
                q.n = q.n - take
                left = left - take
                unrequest(memory, um, q, take)
                if q.n <= 0 then
                    table.remove(list, k)
                    k = k - 1
                end
            end
            k = k + 1
        end
    end
    return n - left
end

-- DropObsoleteRequests: the requests filed before an epoch whose class went obsolete
function M.drop_obsolete(view, memory, epoch)
    local um = M.state(memory)
    for e = 1, epoch do
        local list = um.req[e]
        for k = #list, 1, -1 do
            local t = M.class_tech(view, list[k].class)
            if t ~= nil and t.obsolete_epoch < epoch then
                unrequest(memory, um, list[k], list[k].n)
                table.remove(list, k)
            end
        end
    end
end

function M.has_later_requests(view, memory)
    local um = M.state(memory)
    for e = view.epoch + 2, #um.req do
        if #um.req[e] > 0 then
            return true
        end
    end
    return false
end

-- Check again at payment, using the balance after other orders this
-- step. Keep the same food for two replacement citizens as the standing
-- army, and leave emergency spending to the ordinary defenders.
function M.can_train_priest(view, name)
    return view.army_strength > view.threat_strength
        and ai.stock().food - (M.cost(name).food or 0) >= 2 * (M.cost(C.citizen).food or 0)
        and M.count("priest") + M.count("emissary") == 0
        and not M.in_production(view, "priest") and not M.in_production(view, "emissary")
end

-- StartProduction: the request's units round robin at the least busy built producers (ai.train one at a time);
-- -> how many were started
local function start_production(view, memory, q, count, idle_only)
    if q.class == "priest" or q.class == "emissary" then
        if not M.can_train_priest(view, q.class) then return 0 end
        count = math.min(count, 1)
    end
    local units = M.producers(view, q.class, true)
    if #units == 0 then
        return 0
    end
    table.sort(units, function(a, b)
        if (a.queue or 0) ~= (b.queue or 0) then
            return (a.queue or 0) < (b.queue or 0)
        end
        return a.id < b.id
    end)
    if idle_only and units[1].queue ~= 0 then return 0 end
    -- For a partial round of hires among idle centers, avoid sending
    -- citizens out beside visible enemies. Keep the same number of hires.
    if q.class == C.citizen and view.era >= ERA.bronze and M.hire_for_jobs(memory)
        and count < #units and units[count+1].queue == 0 then
        local function exposed(u)
            local half = (R.class_of(u.type).size or 0) // 2
            return #ai.seen{enemy=true, armed=true, near={u.x+half,u.y+half,8}, limit=1} > 0
        end
        local j = count + 1
        for i = count, 1, -1 do
            if exposed(units[i]) then
                while j <= #units and units[j].queue == 0 and exposed(units[j]) do
                    j = j + 1
                end
                if j > #units or units[j].queue ~= 0 then break end
                units[i], units[j] = units[j], units[i]
                j = j + 1
            end
        end
    end
    local made, j = 0, 1
    for _ = 1, count do
        local code = ai.train(units[j].id, q.class, 1)
        if code ~= "ok" then
            break
        end
        -- The next request can use this same building in this step.
        R.touch(units[j].id)
        made = made + 1
        j = j + 1
        if j > #units then
            j = 1
        end
    end
    local um = M.state(memory)
    um.waiting[q.class] = math.max(0, (um.waiting[q.class] or 0) - made)
    return made
end

-- the units being made at the own buildings (mNumInProduction: the port counts the queues)
local function in_production_count()
    local n = 0
    local ids = ai.units{category = "building", built = true}
    local c = ai.get(ids, {"producing", "queue"})
    for k = 1, #ids do
        if (c.producing[k] or 0) >= 15 then
            n = n + (c.queue[k] or 0)
        end
    end
    return n
end

-- When one resource will take over three income periods to save,
-- protect it. Spare income elsewhere can pay for a single defender.
local function relief_price(view, goal, cost)
    if view.stock.food - (cost.food or 0) < 2 * (M.cost(C.citizen).food or 0) then return false end
    for _, r in ipairs(RES) do
        local price = cost[r] or 0
        local left = view.stock[r] - price
        if left < 0 then return false end
        local short = (goal[r] or 0) - left
        -- Refill the gap within one period, spending at most half
        -- the recent income of any resource below the reserve.
        if price > 0 and short > 0 and (view.income[r] or 0) < math.max(2 * price, short) then return false end
    end
    return true
end

local function try_defender(view, memory, q, goal, slow)
    -- A siege specialist such as a Samson is classified as a soldier.
    -- Keep the extra training slot for ordinary land combatants.
    if q.n <= 0 then return false end
    local c = R.class_of(q.class)
    if c.category ~= "soldier" or c.domain ~= "land"
        or not require("classic_lua.army").favorite_land_ok(q.class) then return false end
    local cost = M.cost(q.class)
    local spend = draws_on(view.stock, cost, 1, goal, 1000)
    if not spend or not relief_price(view, goal, cost) or M.can_afford(view, memory, cost, 1, q.class) then
        return false
    end
    local t = M.class_tech(view, q.class)
    local now = t and ai.techs{id = t.id}[1]
    if not now or not now.producible or not now.affordable then return false end
    if start_production(view, memory, q, 1, true) == 0 then return false end
    print(string.format("classic_lua relief.train class=%s tech=%d army=%d age=%d slow=%s draw=%s cost=%d income=%d",
        q.class, t.id, view.army_count, view.epoch, slow, spend, cost[spend], view.income[spend]))
    return true
end

local function relief(view, memory, um)
    if view.era < ERA.copper or not memory.civ or not memory.civ.advancing or not M.hire_for_jobs(memory)
        or view.army_count >= 8 or view.threat_strength <= view.army_strength
        or M.workers(view, memory) < RECOVERY then return end
    local share, goal = M.reserve_share(view, memory)
    if not goal or share ~= 1000 then return end
    local slow
    for _, r in ipairs(RES) do
        if (goal[r] or 0) > view.stock[r] + 3 * (view.income[r] or 0) then slow = r; break end
    end
    if not slow or M.military_in_production_now(view) > 0 then return end
    -- Only use an existing request at an idle producer. The ordinary
    -- pass has already tried the normal budget and citizen orders.
    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for k, q in ipairs(list) do
            if try_defender(view, memory, q, goal, slow) then
                q.n = q.n - 1
                if q.n == 0 then table.remove(list, k) end
                return
            end
        end
    end
end

-- A remembered wall or gate can justify one ranged weapon once the
-- army is large enough. Check idle factories after normal hiring and
-- requests. A distant advance can lend a limited share of its income.
local function wall_gun(view, memory, um, room)
    if view.era < ERA.bronze or view.time % 15000 >= 1050 or view.time < (um.gun_next or 0)
        or room < 3 or not M.hire_for_jobs(memory) or view.army_count < 32
        or M.workers(view, memory) < RECOVERY then return end
    if #ai.units{type = C.siege_factory, built = true, limit = 1} == 0 then return end
    local wall
    for _, m in ipairs(ai.memory{buildings = true}) do
        if m.type:find("^b_wall_") or m.type:find("^b_gate_") then wall = m; break end
    end
    if not wall then return end
    local guns = require("lib.tactics").SIEGE
    local best
    for _, class in ipairs(ai.keys(guns)) do
        if #ai.units{type = class, limit = 1} > 0 or M.in_production(view, class) then return end
        local t = M.class_tech(view, class)
        if t and t.producible and not t.obsolete and (not best or t.epoch > best.epoch) then best = t end
    end
    if not best then return end
    local class = best.makes
    local cost = M.cost(class)
    local stock = ai.stock()
    for _, res in ipairs(RES) do
        if (cost[res] or 0) > stock[res] then return end
    end
    local share, goal = M.reserve_share(view, memory)
    local delayed = goal and share > 0 and draws_on(stock, cost, 1, goal, share)
    -- One purchase per advance can touch the reserve while another
    -- two income windows are still needed. Only risk one window's
    -- receipts for each resource the weapon takes from the reserve.
    if delayed then
        local pending = memory.rs and memory.rs.pending
        if not pending or um.gun_age == pending or share ~= 1000 then return end
        local distant = false
        for _, res in ipairs(RES) do
            local rate = view.income[res] or 0
            local price = cost[res] or 0
            local target = goal[res] or 0
            if target > stock[res] + 2 * rate then distant = true end
            if price > 0 and stock[res]-price < target and price > rate then return end
        end
        if not distant then return end
    elseif not M.can_afford(view, memory, cost, 1, class) then
        return
    end
    local live = ai.techs{id = best.id}[1]
    if not live or not live.producible or not live.affordable then return end
    local queue, index
    for e = 1, view.epoch+1 do
        for i, q in ipairs(um.req[e]) do
            if q.class == class and q.n > 0 then queue, index = um.req[e], i; break end
        end
        if queue then break end
    end
    if start_production(view, memory, {class = class}, 1, true) == 0 then return end
    if queue then
        local q = queue[index]
        q.n = q.n - 1
        if q.n == 0 then table.remove(queue, index) end
    end
    if delayed then um.gun_age = memory.rs.pending end
    um.gun_next = view.time + 300000
    print(string.format("classic_lua fort.battery class=%s tech=%d army=%d wall=%d at=%d,%d"
        .. " stock=%d/%d/%d/%d/%d share=%d pending=%d req=%d rates=%d/%d/%d/%d/%d cost=%d/%d/%d/%d/%d goal=%d/%d/%d/%d/%d",
        class, live.id, view.army_count, wall.id, wall.x, wall.y, stock.food, stock.wood, stock.stone, stock.gold, stock.iron,
        share, delayed and um.gun_age or 0, queue and 1 or 0,
        view.income.food, view.income.wood, view.income.stone, view.income.gold, view.income.iron,
        cost.food or 0, cost.wood or 0, cost.stone or 0, cost.gold or 0, cost.iron or 0,
        goal and goal.food or 0, goal and goal.wood or 0, goal and goal.stone or 0, goal and goal.gold or 0,
        goal and goal.iron or 0))
end

-- A formed attack can be waiting for its first gun while other
-- groups hold the town's first two. Count each surviving unit once,
-- even while an upgraded ID still forwards to its replacement.
local function unarmed_column(view, memory, guns)
    if view.army_count < 32 or not memory.army or not memory.army.groups then return end
    for _, g in ipairs(require("lib.groups").all(memory.army)) do
        if g.role == "army" and g.phase == "wait" and g.mission == 2 and not g.sea and not g.air
                and not g.spaceship and #g.units >= 8 and g.slots then
            for _, sl in ipairs(g.slots) do
                if sl.asked and guns[sl.c] then
                    local cols = ai.get(g.units, {"id", "player", "type", "inside"})
                    local ready, seen = 0, {}
                    for i = 1, #g.units do
                        local id = cols.id[i]
                        if id and not seen[id] and cols.player[i] == memory.me and not cols.inside[i] then
                            if guns[cols.type[i]] then ready = 0; break end
                            seen[id], ready = true, ready + 1
                        end
                    end
                    if ready >= 8 then return g, sl.c, ready end
                    break
                end
            end
        end
    end
end

-- Let the first two requested engines compete with the age reserve.
-- Two more can serve another attack when the first two are in the field.
-- Pay from real stock at an idle factory, never from food. A rejected
-- order must keep its place in the queue and leave the allowance intact.
local function start_battery(view, memory, um, room, workers)
    if view.era < ERA.bronze or view.era > ERA.middle or view.army_count < 12 or room < 3
        or workers < RECOVERY or view.time < (um.prepay_at or 0) or not M.hire_for_jobs(memory) then return end
    local paid = um.prepay_epoch == view.epoch and um.prepaid or 0
    if paid >= 4 then return end

    local guns = require("lib.tactics").SIEGE
    local classes, pending = ai.keys(guns)
    for _, name in ipairs(classes) do
        if (um.waiting[name] or 0) > 0 then pending = true; break end
    end
    if not pending then return end
    local have = 0
    for _, name in ipairs(classes) do
        have = have + #ai.units{type = name, limit = 4}
        if have >= 4 or M.in_production(view, name) then return end
    end
    local group, requested, count
    if have >= 2 then
        group, requested, count = unarmed_column(view, memory, guns)
        if not group then return end
    elseif paid >= 2 then return end

    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for i, q in ipairs(list) do
            if guns[q.class] and q.n > 0 and (not requested or requested == q.class) then
                local t = M.class_tech(view, q.class)
                local live = t and ai.techs{id = t.id}[1]
                if live and live.producible and not live.obsolete and live.affordable
                    and (M.cost(q.class).food or 0) == 0 and start_production(view, memory, q, 1, true) == 1 then
                    q.n = q.n - 1
                    if q.n == 0 then table.remove(list, i) end
                    um.prepay_at, um.prepay_epoch, um.prepaid = view.time + 40000, view.epoch, paid + 1
                    um.gun_next = view.time + 180000
                    if group then
                        group.gun_collect_until = view.time + 60000
                        print(string.format("classic_lua fort.next id=%d n=%d name=%s have=%d paid=%d",
                            group.id, count, q.class, have, paid + 1))
                    end
                    print(string.format("classic_lua fort.prepaid name=%s age=%d paid=%d have=%d army=%d",
                        q.class, view.epoch, paid + 1, have, view.army_count))
                    return true
                end
            end
        end
    end
end

-- A field force is a standing order independent of group deadlines.
-- Allocate six income windows across the whole force, using each
-- resource only once. Allocate the line before supporting units.
local lines = {
    [ERA.bronze]      = {"inf04_phalanx", "cav04_bronze_spear_cavalry", "gun_siege04_catapult"},
    [ERA.dark]        = {"inf04_phalanx", "cav05_cataphract", "gun_siege04_catapult"},
    [ERA.middle]      = {"inf06_pikeman", "cav06_knight", "gun_siege06_trebuchet"},
    [ERA.renaissance] = {"inf07_arquebus", "cav07_royal_cuirassier_sword", "gun_siege07_basilisk_cannon"},
    [ERA.imperial]    = {"inf08_musketeer", "cav07_royal_cuirassier_sword", "gun_siege07_basilisk_cannon"},
    [ERA.industrial]  = {"inf09_grenadier", "cav09_imperial_cuirassier_sword", "gun_siege09_serpentine_cannon"},
}

function M.line_infantry(era)
    local names = lines[era]
    return names and names[1]
end

local function standing(view, memory, um, room, workers)
    local names = lines[view.era]
    if not names or room < 3 or workers < RECOVERY or not M.hire_for_jobs(memory)
        or view.time < (um.next_standing or 0) then return end
    um.next_standing = view.time + 5000
    local limit = math.min(view.population_cap // 4, 36 + 4 * (view.era - ERA.bronze))
    if view.army_count >= limit then return end
    local field = view.army_count + M.military_in_production_now(view)
    if field >= limit then return end
    local budget, options, total = {}, {}, 0
    for _, r in ipairs(RES) do budget[r] = 6 * (view.income[r] or 0) end
    for i, name in ipairs(names) do
        local t = M.class_tech(view, name)
        if t and t.producible and not t.obsolete and #M.producers(view, name, true) > 0 then
            options[i] = {name=name, tech=t.id, price=M.cost(name), have=M.count(name)+production(view, name), goal=0}
        end
    end
    for step = 1, 4 do
        for i, n in ipairs({(limit - 12) // 4, 2, 1}) do
            local o = options[i]
            if o and n > 0 then
                for _, r in ipairs(RES) do
                    local c = o.price[r] or 0
                    if c > 0 then n = math.min(n, budget[r] // c) end
                end
                for _, r in ipairs(RES) do budget[r] = budget[r] - n * (o.price[r] or 0) end
                total, o.goal = total + n, o.goal + n
            end
        end
    end
    if field >= total then return end
    local stock = ai.stock()
    for i=1, #names do
        local o = options[i]
        if o and o.have < o.goal and (i ~= 3 or view.army_count >= 12)
            and stock.food - (o.price.food or 0) >= 2 * (M.cost(C.citizen).food or 0) then
            local live = ai.techs{id=o.tech}[1]
            if live and live.producible and not live.obsolete and live.affordable
                and start_production(view, memory, {class=o.name}, 1, true) == 1 then
                local found = false
                for e = 1, view.epoch + 1 do
                    local list = um.req[e]
                    for j, q in ipairs(list) do
                        if q.class == o.name and q.n > 0 then
                            q.n = q.n - 1
                            if q.n == 0 then table.remove(list, j) end
                            found = true
                            break
                        end
                    end
                    if found then break end
                end
                if not found then R.add_costs(memory, M.ledger_cost(o.name), 1) end
                print(string.format("classic_lua army.refill name=%s tech=%d age=%d have=%d want=%d army=%d field=%d target=%d cap=%d requested=%d",
                    o.name, o.tech, view.epoch, o.have, o.goal, view.army_count, field, total, view.population_cap, found and 1 or 0))
                return true
            end
        end
    end
end

-- A soldier request can outlive its barracks. A pagoda can train
-- some of the same units, so check all producers before rebuilding.
local function restore_barracks(view, memory, t)
    local needed = false
    for _, producer in ipairs(t.producers or {}) do
        if M.count(producer) > 0 then return end
        if producer == C.barracks then needed = true end
    end
    if not needed then return end
    local tech = M.class_tech(view, C.barracks)
    if tech and tech.available and not tech.obsolete and tech.epoch <= view.epoch then
        -- The normal queue accounts for existing orders and foundations.
        require("classic_lua.build").queue(view, memory, C.barracks, false, false)
    end
end

-- Update: citizens requested while below the target (production enabled, none requested or being made), then the
-- requests of each epoch to the current one while there is room
function M.update(view, memory)
    local um = M.state(memory)
    local inprod = in_production_count()
    local room = view.population_cap - inprod - view.population
    -- A ten-citizen request may outlive the jobs that prompted it.
    -- Remove only unpaid requests. Paid training always finishes.
    local pending = um.waiting[C.citizen] or 0
    local paid = production(view, C.citizen) + production(view, C.female_citizen)
    if pending > 0 and M.hire_for_jobs(memory) then
        local openings = math.max(0, M.wanted_citizens(view, memory) - M.workers(view, memory) - paid)
        if pending > openings then
            local cut = M.cancel_request(memory, C.citizen, pending - openings)
            print(string.format("classic_lua labor.trim pending=%d paid=%d cut=%d", pending, paid, cut))
        end
    end
    local requested = M.is_requested(memory, C.citizen) or M.is_requested(memory, C.female_citizen)
    if room > 0 and um.enabled and not requested and paid == 0 then
        local missing = M.wanted_citizens(view, memory) - M.workers(view, memory)
        if missing > 0 then
            local island = memory.t.island
            if not island then
                if missing > 9 then
                    missing = 10
                end
            elseif missing > 4 then
                missing = 5
            end
            M.request(view, memory, C.citizen, missing)
            requested = true
        end
    end
    -- (the transport first: not ported yet, the islands' ferries are the navy stage)
    if room <= 0 then
        return
    end
    local workers = M.workers(view, memory)
    if standing(view, memory, um, room, workers) then room = room - 1 end
    if start_battery(view, memory, um, room, workers) then room = room - 1 end
    for e = 1, view.epoch + 1 do
        if room < 1 then
            return
        end
        local list = um.req[e]
        local k = 1
        while k <= #list and room > 0 do
            local q = list[k]
            local t = M.class_tech(view, q.class)
            local size = 1   -- (GetPopulationCost: one for every unit the classic requests)
            -- New (AI_RESEARCH 8.78): citizens wait up to 30 s while a settlement is being filled to become a town
            -- centre, so the batch is shared by both centres (queued a moment earlier, all ten waited at one)
            local civ = memory.civ
            local hold = (q.class == C.citizen or q.class == C.female_citizen) and civ ~= nil and civ.garrison ~= nil
                and view.time < (civ.garrison_t or 0) + 30000
            if t == nil or t.obsolete or q.n == 0 then
                unrequest(memory, um, q, q.n)
                table.remove(list, k)
            elseif hold then
                k = k + 1
            else
                if view.era >= ERA.copper and M.hire_for_jobs(memory) then
                    restore_barracks(view, memory, t)
                end
                local cost = M.cost(q.class)
                local all = room >= q.n * size
                if not all then
                    if size < room and M.can_afford(view, memory, cost, 1, q.class) then
                        local made = start_production(view, memory, q, 1)
                        room = room - size * made
                        q.n = q.n - made
                    end
                    k = k + 1
                elseif not M.can_afford(view, memory, cost, q.n, q.class) then
                    if M.can_afford(view, memory, cost, 1, q.class) then
                        local skip = false
                        if q.class ~= C.citizen and q.class ~= C.female_citizen then
                            if workers < view.population - workers and requested then
                                skip = true
                            end
                        end
                        if not skip then
                            local made = start_production(view, memory, q, 1)
                            room = room - size * made
                            q.n = q.n - made
                        end
                    end
                    k = k + 1
                else
                    local made = start_production(view, memory, q, q.n)
                    if made == 0 then
                        k = k + 1
                    else
                        room = room - size * made
                        q.n = q.n - made
                        if q.n == 0 then
                            table.remove(list, k)
                        else
                            k = k + 1
                        end
                    end
                end
            end
        end
    end
    if room > 0 then relief(view, memory, um) end
    wall_gun(view, memory, um, room)
end

return M
