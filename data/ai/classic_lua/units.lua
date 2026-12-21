-- EECPUnitManager in Lua (the classic port; ORIGIN in this folder): the unit requests in per-epoch FIFOs, the citizens
-- wanted, the production started at the least busy producers (ai.train), and EEComputerPlayer::CanAfford (the epoch
-- reserve and the personality's rules the classic checks before it pays). require("classic_lua.units").
--
-- Memory (memory.um): req[epoch + 1] = {{class = name, n = count}, ...}; waiting[class] = count.
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C

local M = {}

local RES = R.RES

function M.state(memory)
    local um = memory.um
    if um == nil then
        um = {req = {}, waiting = {}, enabled = false}
        for e = 1, 15 do
            um.req[e] = {}
        end
        memory.um = um
    end
    return um
end

-- ---------------------------------------------------------------------------------------------------------------
-- the tech tree as the classic reads it (EETechTreeNode): a class -> its tech's epoch, producers and cost; a tech id ->
-- its record. Rebuilt every epoch (ai.techs; the availability changes); not saved

local sTree = {epoch = -1}

function M.tree(view)
    if sTree.epoch ~= view.epoch or sTree.time == nil or view.time - sTree.time >= 30000 then
        local before = ai.used()
        local byClass, byId, list = {}, {}, ai.techs{epoch = 14}
        for _, t in ipairs(list) do
            byId[t.id] = t
            if t.makes ~= nil and byClass[t.makes] == nil then
                byClass[t.makes] = t
            end
        end
        sTree = {epoch = view.epoch, time = view.time, byClass = byClass, byId = byId, list = list,
                 work = ai.used() - before}
    end
    return sTree
end

-- A reload rebuilds the tree in a different step. Charging those reads to
-- the group scheduler can drop an order and change the next group cursor.
function M.tree_work(view)
    return sTree.time == view.time and sTree.work or 0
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
    return #R.of_type(C.citizen) + #R.of_type(C.female_citizen) + #R.of_type(T.fishing_boat_class(view.epoch))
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
        for e = 1, 15 do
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

-- Optionally collect the paid units by class for replacement pricing.
function M.military_in_production_now(view, mix)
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
            if mix then mix[t.makes] = (mix[t.makes] or 0) + 1 end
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
    for e = 1, 15 do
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

-- IsInProduction: a producer researches or has queued the class (the item being made, `producing`, and the queue
-- behind it, `queued`)
function M.in_production(view, class)
    local t = M.class_tech(view, class)
    if t == nil then
        return false
    end
    for _, u in ipairs(M.producers(view, class, true)) do
        if u.producing == t.id then
            return true
        end
        -- (IsResearchQueued: the queue behind the item being made counts too; the record's `queued`)
        for _, q in ipairs(u.queued or {}) do
            if q == t.id then
                return true
            end
        end
    end
    return false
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
-- makes the classic's checks before it orders: docs/AI_LUA_UNITS.md decision 1)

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

local ISLAND_FOOD = {s02_fishing_boat_stone = true, s04_fishing_boat_bronze = true, s11_fishing_boat_modern = true,
                     b_granary = true, b_farm = true}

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
        if view.epoch == 0 then
            threshold = opening.free_workers(view, memory)
        elseif view.epoch == 1 then
            if opening.save_wood(view, memory, class) then return false end
            if opening.first_boats(view, class) then return true end
            threshold = 75
        elseif view.epoch == 2 and opening.save_materials(view, memory, class, cost, n) then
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
    if ISLAND_FOOD[class] and (memory.t.island or memory.t.planets) then
        return true
    end
    -- military.prehistoric_army: the Prehistoric army cap unless a stronger enemy army is near
    local cap = view.epoch <= 0 and (memory.t.personality.prehistoric_army or 0) or 0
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
        -- If the iron crew leaves while saving for Copper, keep paying
        -- for immediate defenders and workers. Only use the surplus to
        -- prepay a line of recruits. Spearmen need both food and iron.
        local hold = memory.spears and view.epoch == 1 and share == 1000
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
                    return true
                end
            end
        end
    end
    for _, r in ipairs(RES) do
        local c = (cost[r] or 0) * n
        local keep = (reserved[r] or 0) * share // 1000
        if c > 0 and keep > 0 and view.stock[r] - c < keep then
            return false
        end
    end
    return true
end

-- ---------------------------------------------------------------------------------------------------------------
-- GetWantedCitizens: the pop cap x the citizen percentage; the personality's floor: the held sites' capacity up to
-- max_citizen_share of the cap

function M.wanted_citizens(view, memory)
    return R.memo("wanted_citizens", function()
        return M.wanted_citizens_now(view, memory)
    end)
end

function M.wanted_citizens_now(view, memory)
    local cap = view.population_cap
    local wanted = cap * T.b(memory, "citizen_percentage_k") // 1000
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

-- CancelRequest: up to n of a class's unstarted requests dropped (the earliest epochs' first); their costs leave the
-- needs. Returns how many
function M.cancel_request(memory, class, n)
    local um = M.state(memory)
    local left = n
    for e = 1, 15 do
        local list = um.req[e]
        local k = 1
        while left > 0 and k <= #list do
            local q = list[k]
            if q.class == class then
                local take = math.min(left, q.n)
                q.n = q.n - take
                left = left - take
                R.remove_costs(memory, M.ledger_cost(class), take)
                um.waiting[class] = math.max(0, (um.waiting[class] or 0) - take)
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
                table.remove(list, k)
            end
        end
    end
end

function M.has_later_requests(view, memory)
    local um = M.state(memory)
    for e = view.epoch + 2, 15 do
        if #um.req[e] > 0 then
            return true
        end
    end
    return false
end

-- A field army should be replaceable from recent deliveries. Keep
-- requests on the resource manager's ledger. Limit the order only
-- when a producer could actually start it, after the epoch reserve.
local REPLACEMENT_MINUTES, GUARD_MINUTES = 8, 4
local INCOME_WINDOW = 3 * 60000

local function note_income(view, um)
    local history = um.deliveries or {}
    if #history > 0 then
        local gap = view.time - history[#history].at
        if gap < 30000 then return end
        if gap >= INCOME_WINDOW then history = {} end
    end
    while #history > 1 and view.time - history[2].at >= INCOME_WINDOW do
        table.remove(history, 1)
    end
    local sample = {at = view.time}
    for _, r in ipairs(RES) do sample[r] = view.income_total[r] end
    history[#history + 1] = sample
    um.deliveries = history
end

local function field_unit(class)
    local c = R.class_of(class)
    -- The engine groups land siege weapons with soldiers.
    return c.category == "soldier" and c.domain == "land" and (c.attack or 0) > 0
end

-- Price the live army and units already bought, including the active
-- recruit and the queue behind it. Use the player's current prices.
local function count_field_costs(view, um)
    local first = um.deliveries[1]
    local elapsed = view.time - first.at
    local budget = {room = {}, rate = {}}
    for _, r in ipairs(RES) do
        -- The engine's last minute covers the first sample and older saves.
        local rate = elapsed >= 60000 and (view.income_total[r] - first[r]) * 60000 // elapsed or view.income[r]
        budget.rate[r] = math.max(0, rate)
        budget.room[r] = budget.rate[r] * REPLACEMENT_MINUTES
    end
    local mix = {}
    M.military_in_production_now(view, mix)
    local ids = ai.units{category = "soldier"}
    if #ids > 0 then
        local classes = ai.get(ids, {"type"}).type
        for i = 1, #ids do
            local c = classes[i]
            if c then mix[c] = (mix[c] or 0) + 1 end
        end
    end
    for _, c in ipairs(ai.keys(mix)) do
        if field_unit(c) then
            local price = M.cost(c)
            for _, r in ipairs(RES) do
                budget.room[r] = budget.room[r] - (price[r] or 0) * mix[c]
            end
        end
    end
    return budget
end

local function field_budget(view, um)
    return R.memo("field_budget", function() return count_field_costs(view, um) end)
end

local function fit_recruits(view, um, class, price, count)
    local budget = field_budget(view, um)
    local n, limit = count
    for _, r in ipairs(RES) do
        local cost = price[r] or 0
        if cost > 0 and budget.room[r] < cost * n then
            n, limit = math.max(0, budget.room[r] // cost), r
        end
    end
    if limit and view.time >= (um.report_limit or 0) then
        um.report_limit = view.time + 30000
        local income = budget.rate[limit]
        print(string.format("classic_lua army.limit type=%s order=%d/%d resource=%s value=%d per_min=%d minutes=%d",
            class, n, count, limit, income * REPLACEMENT_MINUTES - budget.room[limit], income, REPLACEMENT_MINUTES))
    end
    return n, budget
end

-- StartProduction: the request's units round robin at the least busy built producers (ai.train one at a time);
-- -> how many were started
local function start_production(view, memory, q, count, price, producer)
    local um = M.state(memory)
    local budget
    if view.epoch >= 2 and not memory.t.deathmatch and field_unit(q.class) then
        count, budget = fit_recruits(view, um, q.class, price, count)
        if count == 0 then return 0 end
    end
    local units = producer and {producer} or M.producers(view, q.class, true)
    if #units == 0 then
        return 0
    end
    table.sort(units, function(a, b)
        if (a.queue or 0) ~= (b.queue or 0) then
            return (a.queue or 0) < (b.queue or 0)
        end
        return a.id < b.id
    end)
    local made, j = 0, 1
    for _ = 1, count do
        local code = ai.train(units[j].id, q.class, 1)
        if code ~= "ok" then
            break
        end
        made = made + 1
        j = j + 1
        if j > #units then
            j = 1
        end
    end
    -- Other orders in this step share the same deliveries.
    if budget and made > 0 then
        for _, r in ipairs(RES) do
            budget.room[r] = budget.room[r] - (price[r] or 0) * made
        end
    end
    um.waiting[q.class] = math.max(0, (um.waiting[q.class] or 0) - made)
    return made
end

-- the units being made at the own buildings (mNumInProduction: the port counts the queues)
local function in_production_count()
    local n = 0
    for _, id in ipairs(ai.units{category = "building", built = true}) do
        local u = R.unit(id)
        if u ~= nil and u.producing ~= nil and u.producing >= 15 then
            n = n + (u.queue or 0)
        end
    end
    return n
end

-- During a full epoch reserve the army can be wiped out before the
-- last resource arrives. Rebuild a smaller force at idle local buildings,
-- spacing guard orders three replacement times apart.
local function replace_guard(view, memory, q, price)
    local um = M.state(memory)
    if view.epoch < 2 or memory.t.deathmatch or not um.enabled or view.town_x < 0
        or view.time < (um.next_guard or 0) or not field_unit(q.class) then return false end
    local share, need = M.reserve_share(view, memory)
    if share < 1000 or not need then return false end

    -- Keep food for two citizens. Never interrupt a fully funded
    -- advance or spend the materials saved for the first university.
    local stock, saving = view.stock, false
    if stock.food - (price.food or 0) < 2 * (M.cost(C.citizen).food or 0) then return false end
    for _, r in ipairs(RES) do
        if stock[r] < (price[r] or 0) then return false end
        if stock[r] < (need[r] or 0) then saving = true end
    end
    if not saving then return false end
    if view.epoch == 2 and memory.spears
        and require("classic_lua.spears").save_materials(view, memory, q.class, price, 1) then return false end

    local budget = field_budget(view, um)
    local wait = 1
    for _, r in ipairs(RES) do
        local cost, rate = price[r] or 0, budget.rate[r]
        if cost > 0 then
            local value = rate * REPLACEMENT_MINUTES - budget.room[r]
            if rate <= 0 or value + cost > rate * GUARD_MINUTES then return false end
            wait = math.max(wait, (cost * 3 * 60 + rate - 1) // rate)
        end
    end
    for _, u in ipairs(M.producers(view, q.class, true)) do
        if u.queue == 0 and R.d2(view.town_x, view.town_y, u.x, u.y) <= 24 * 24 then
            local tech = M.class_tech(view, q.class)
            local live = tech and ai.techs{id = tech.id}[1]
            if live and live.affordable and live.producible
                and start_production(view, memory, q, 1, price, u) == 1 then
                R.touch(u.id)
                um.next_guard = view.time + wait * 1000
                print(string.format("classic_lua army.guard type=%s wait_s=%d", q.class, wait))
                return true
            end
        end
    end
    return false
end

-- Update: citizens requested while below the target (production enabled, none requested or being made), then the
-- requests of each epoch to the current one while there is room
function M.update(view, memory)
    local um = M.state(memory)
    if view.epoch >= 2 and not memory.t.deathmatch then note_income(view, um) end
    local inprod = in_production_count()
    local room = view.population_cap - inprod - view.population
    local requested = M.is_requested(memory, C.citizen) or M.is_requested(memory, C.female_citizen)
    local queued = M.in_production(view, C.citizen) or M.in_production(view, C.female_citizen)
    if room > 0 and um.enabled and not requested and not queued then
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
                table.remove(list, k)
            elseif hold then
                k = k + 1
            else
                local cost = M.cost(q.class)
                local all = room >= q.n * size
                if not all then
                    if size < room and M.can_afford(view, memory, cost, 1, q.class) then
                        local made = start_production(view, memory, q, 1, cost)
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
                            local made = start_production(view, memory, q, 1, cost)
                            room = room - size * made
                            q.n = q.n - made
                        end
                    elseif replace_guard(view, memory, q, cost) then
                        q.n, room = q.n - 1, room - size
                    end
                    k = k + 1
                else
                    local made = start_production(view, memory, q, q.n, cost)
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
end

return M
