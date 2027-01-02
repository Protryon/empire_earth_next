-- Unit and tech tree queries shared by strategy and movement.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C

local M = {}

local RES = R.RES

function M.state(memory)
    local um = memory.um
    if um == nil then
        um = {req = {}, waiting = {}, enabled = false, purposes = true}
        for e = 1, memory.t.epoch_count do
            um.req[e] = {}
        end
        memory.um = um
    end
    return um
end

-- ---------------------------------------------------------------------------------------------------------------
-- the tech tree as the classic reads it (EETechTreeNode): a class -> its tech's epoch, producers and cost; a tech id ->
-- its record. Rebuilt every epoch, every 30 s and after a stale conversion. The scripts decide on this copy,
-- so memory.tree keeps what can change in it (the flags and the price): a reload reads the same copy until its turn to
-- be rebuilt, not a newer one.

local TREE_MS = 30000
local FLAGS = {"researched", "available", "obsolete", "producible", "affordable"}
local sTree = {epoch = -1, list = {}}
local sMemory = nil

function M.bind_tree(memory)
    sMemory = memory
end

-- The engine replaces every tower together. Expire the cached
-- class before this step checks coverage or pays for another one.
-- A single refreshed tree serves all the replacements in the batch.
function M.tower_changed(memory, name)
    if name and name ~= memory.cp.guard_class and name:find("^b_guard_tower_") then
        memory.tree = nil
        sTree.time = nil
    end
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
    if sTree.epoch ~= view.epoch or sTree.time == nil or view.time - sTree.time >= TREE_MS
            or (sTree.refresh and sTree.refresh ~= view.time) then
        local before = ai.used()
        -- (the records are kept and brought up to date in place: nothing may hold one past its step)
        local list, packed, same = ai.techs{epoch = view.epoch_count - 1, into = sTree.list}
        local byClass, byId, lines, time = sTree.byClass, sTree.byId, sTree.lines, view.time
        local saved = sMemory and sMemory.tree
        if sTree.time == nil and saved and saved.epoch == view.epoch and view.time - saved.time < TREE_MS
                and unpack_techs(list, saved.techs) then
            time = saved.time
        elseif sMemory then
            sMemory.tree = {epoch = view.epoch, time = time, techs = packed}
        end
        if not same or byId == nil then
            byClass, byId, lines = {}, {}, {}
            for _, t in ipairs(list) do
                byId[t.id] = t
                if t.kind == 7 and t.conversions and not t.makes then lines[#lines + 1] = t end
                if t.makes ~= nil and byClass[t.makes] == nil then
                    byClass[t.makes] = t
                end
            end
        end
        local upgrade, changing = {}, {}
        for _, line in ipairs(lines) do
            if line.epoch <= view.epoch then
                for _, pair in ipairs(line.conversions) do
                    local old, new = byClass[pair.from], byClass[pair.to]
                    if line.researched and old and old.obsolete and new then
                        upgrade[pair.from] = pair.to
                    elseif not line.researched and old and not old.obsolete then
                        changing[pair.from] = old.id
                    end
                end
            end
        end
        sTree = {epoch = view.epoch, time = time, built = view.time, byClass = byClass, byId = byId,
                 list = list, lines = lines, upgrade = upgrade, changing = changing, work = ai.used() - before}
    end
    return sTree
end

-- Only lines that can still change in this age need a live check.
-- Keep this decision on a single tree. Expire the saved copy too so
-- a reload before the next step will also see the finished upgrade.
function M.retired(view, memory, name)
    local id = sTree.changing and sTree.changing[name]
    if not id then return false end
    local live = ai.techs{id=id}[1]
    if live and not live.obsolete then return false end
    memory.tree = nil
    sTree.refresh = view.time
    return true
end

-- Follow only researched conversions to a trainable successor. A
-- malformed cycle or a missing link leaves the original slot alone.
function M.successor(name)
    local upgrade = sTree.upgrade
    if not upgrade or not upgrade[name] then return end
    for _ = 1, #sTree.lines do
        name = upgrade[name]
        if not name then return end
        local t = sTree.byClass[name]
        if t.available and not t.obsolete and t.producible then return name end
    end
end

-- The age can retire a class without an upgrade path. A missing
-- producer or an unfinished conversion alone is not a retirement.
function M.expired_slot(view, name)
    local t = sTree.byClass and sTree.byClass[name]
    return t and t.obsolete and t.obsolete_epoch and t.obsolete_epoch < view.epoch
        and not (sTree.upgrade and sTree.upgrade[name])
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

-- A new age unlocks the upgrade order. Until it finishes, keep building
-- and defending with the previous tower or boat. The micro pass reads the
-- same tower class between strategy updates.
function M.active_lines(view, cp)
    if view.era < ERA.copper then return end
    local tree = M.tree(view)
    local function current(at, first)
        local last
        for era = view.era, first, -1 do
            local name = at(era)
            if name and name ~= last then
                local tech = tree.byClass[name]
                if tech and tech.available and not tech.obsolete then return name end
                last = name
            end
        end
    end
    view.guard_class = current(T.tower_class, ERA.prehistoric)
    cp.guard_class = view.guard_class
    view.boat_class = current(T.fishing_boat_class, ERA.stone)
    view.transport_class = current(T.sea_transport_class, ERA.stone)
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

-- The training target uses outstanding orders. Group capacity counts
-- the units already on the field as well.
function M.requested_military(memory)
    local n = 0
    for _, list in ipairs(M.state(memory).req) do
        for _, q in ipairs(list) do
            if M.is_military_class(q.class) then n = n + q.n end
        end
    end
    return n
end

function M.military(view, memory, requests)
    local n = #ai.units{category = "soldier"} + #ai.units{category = "siege"} + #ai.units{category = "ship"}
        + #ai.units{category = "air"}
    return requests and n + M.requested_military(memory) or n
end

-- Include the active trainee and paid orders behind it. Use the same
-- land forces as view.army_count when sizing field replacements. The
-- general training pipeline still counts every military domain.
-- Optionally retain the class counts from this same walk for purchasing.
function M.military_in_production_now(view, domain, counts)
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
            if not domain or R.class_of(t.makes).domain == domain then
                n = n + 1
                if counts then counts[t.makes] = (counts[t.makes] or 0) + 1 end
            end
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
function M.production(view, class)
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
    return M.production(view, class) > 0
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

-- Standard spear openings on islands can use the mainland battery
-- and research rules without switching to its worker allocation.
function M.island_opening(memory)
    local t = memory.t
    return memory.spears and t.island and not t.deathmatch and not t.planets
end

function M.hire_for_jobs(memory)
    local t = memory.t
    return t.personality.demand_split and not t.deathmatch and not t.island and not t.planets
end

return M
