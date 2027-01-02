-- Strategy owns all Classic spending here. Read P.step for the order of
-- decisions. A request records a need. A command spends only on acceptance.
-- Keep the saved queues on the player so existing games can resume.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local CIV = require("classic_lua.civ")
local RS = require("classic_lua.research")
local E = require("classic_lua.econ")
local W = require("classic_lua.walls")
local C, RES, d2 = T.C, R.RES, R.d2
local D = require("classic_lua.dispatch")
local G = require("lib.groups")
local P = {}
local FIELD_BUDGET_MS = 90000
local RANGE = 11  -- ai.improve takes the numeric index for "range"

-- Read this list top to bottom. The early rules can spend before the
-- later ones, but every order sees the stock left by its predecessors.
-- Unpaid requests remain in the player's queues. Dispatch reports expire
-- at the end of this pass, including when the corresponding group is gone.
function P.step(view, memory)
    view.receipts = {refused=0}
    view.deferred = view.time % 30000 < 1000 and {} or nil
    local needs = D.needs(view)
    local defending = D.home_under_attack(memory)
    P.prepare_age(view, memory, needs)
    P.population(view, memory)
    P.irrigate(view, memory)

    local groups = memory.army and G.all(memory.army) or {}
    local siege = require("lib.tactics").SIEGE
    -- A new emergency recruit already counts towards a matching slot.
    P.emergency(view, memory, needs)
    P.reconcile(view, memory, groups, siege, defending)
    P.rebuild_barracks(view, memory, defending)
    P.upgrade_lines(view, memory)
    P.tower_range(view, CIV.state(memory))
    P.improve_crews(view, memory)
    P.arm_main_force(view, memory, siege)
    view.factory_budget = P.factory_budget(view, memory, groups, siege, defending)

    -- Baseline workforce, standing force and orders for active objectives.
    P.train_units(view, memory)
    if needs.hit_tower or memory.tower_repair then P.repair_tower(view, memory, needs.hit_tower) end
    P.food_and_mines(view, memory, needs)
    -- A full site search can consume another 200–300k instructions
    -- when many towns are checking approaches. Leave the queues and
    -- due times intact for the next update after a costly combat turn.
    if not G.over_share(800) then P.construct(view, memory) end
    if not G.over_share(850) then P.walls(view, memory) end
    P.research(view, memory)
    P.upkeep(view, memory)

    -- Requests that can wait for a production slot go into the same queues.
    P.scouting(view, memory, needs)
    P.shipping(view, memory, needs)
    P.missile_defense(view, memory, needs)
    for _, selection in ipairs(needs.formations or {}) do P.improve_army(view, memory, selection) end
    if view.time % 30000 < 1000 and not G.over_share(800) then P.replenish(view, memory) end
    P.report(view, memory)
end

-- Baselines. Worker demand follows jobs. The peacetime land force must
-- fit both the population allowance and six minutes of income. Charge
-- each resource separately so a surplus of food cannot pay for iron.
local SPARE_CITIZENS = 12
local PRIORITY_CITIZENS = 15
local RECOVERY = 12
local REPLACEMENT_MINUTES = 6
local lines = {
    [ERA.bronze]      = {"inf04_phalanx", "cav04_bronze_spear_cavalry", "gun_siege04_catapult"},
    [ERA.dark]        = {"inf04_phalanx", "cav05_cataphract", "gun_siege04_catapult"},
    [ERA.middle]      = {"inf06_pikeman", "cav06_knight", "gun_siege06_trebuchet"},
    [ERA.renaissance] = {"inf07_arquebus", "cav07_royal_cuirassier_sword", "gun_siege07_basilisk_cannon"},
    [ERA.imperial]    = {"inf08_musketeer", "cav07_royal_cuirassier_sword", "gun_siege07_basilisk_cannon"},
    [ERA.industrial]  = {"inf09_grenadier", "cav09_imperial_cuirassier_sword", "gun_siege09_serpentine_cannon"},
}

-- Prefer the newest unlocked gun infantry through Industrial. A mod
-- may remove the upgrade or keep an earlier generation in service.
function P.gun_infantry(view)
    if view.era < ERA.renaissance or view.era >= ERA.atomic_ww1 then return end
    for age = view.era, ERA.renaissance, -1 do
        local name = lines[age][1]
        local t = U.class_tech(view, name)
        if t and t.producible and not t.obsolete then return name end
    end
end

-- dbfamily spear thrower, sword, archers, spear, Viking and the
-- mounted lines. The regular queue and open slots use the new line.
-- Keep hand cannoneers, sharpshooters, mounted guns and support.
-- A lancer can still answer an emergency or replace missing cavalry.
local LANCER = 15
local RETRAIN = {[10]=true, [13]=true, [14]=true, [LANCER]=true, [29]=true,
                 [40]=true, [41]=true, [45]=true, [54]=true}
local function replace_line(view, name)
    return view.gun_infantry and RETRAIN[R.class_of(name).family]
end

P.island_opening = U.island_opening

local function island_jobs(view, memory)
    return P.island_opening(memory) and view.era >= ERA.bronze
end

-- Jobs set the target. Use the same upper bound for hiring and
-- retirement so a full town keeps the workers it has just trained.
local function worker_share(view, memory)
    local base = T.b(memory, "citizen_percentage_k")
    if not memory.spears or view.era < ERA.copper
            or not (U.hire_for_jobs(memory) or island_jobs(view, memory)) then return base end
    return math.max(base, math.min(600, memory.t.personality.max_citizen_share_k or 0))
end

function P.worker_target(limit, jobs, boats)
    return math.min(limit, jobs + boats + SPARE_CITIZENS)
end

-- The worker budget counts fishing boats. The land census excludes them.
function P.land_target(total, boats)
    return math.max(0, total - boats)
end

-- This baseline keeps replacements coming even with an army in the
-- field. It is a target for work in progress, capped at five new orders
-- per review. The faster replacement rule below counts fielded units.
function P.pipeline_need(workers, ratio, limit, waiting, paid)
    local goal = math.min(limit, ratio * workers // 1000)
    return math.min(5, math.max(0, goal - waiting - paid))
end

function P.army_limit(cap, era)
    return math.min(cap // 4, 36 + 4 * (era - ERA.bronze))
end

function P.force_targets(limit, income, options)
    local remaining, target, total = {}, {0, 0, 0}, 0
    for _, r in ipairs(RES) do remaining[r] = REPLACEMENT_MINUTES * (income[r] or 0) end
    -- Each of the four batches can exchange two infantry places
    -- for archers. Pay for all four roles from the same income.
    local bows = options[4] and 2 or 0
    if bows > 0 then target[4] = 0 end
    for _ = 1, 4 do
        for i, n in ipairs({(limit - 12) // 4 - bows, 2, 1, bows}) do
            local o = options[i]
            if o and n > 0 then
                n = math.min(n, limit - total)
                for _, r in ipairs(RES) do
                    local price = o.price[r] or 0
                    if price > 0 then n = math.min(n, remaining[r] // price) end
                end
                for _, r in ipairs(RES) do remaining[r] = remaining[r] - n * (o.price[r] or 0) end
                target[i], total = target[i] + n, total + n
            end
        end
    end
    return target, total
end

-- Quote the outgoing roster at current prices. Each producer counts
-- once even when it trains several classes. The last 60 steps give a
-- resource payback time, not the time to finish the training queues.
function P.replacement(view, classes, n)
    local bill, seen, types = {}, {}, {}
    local sites, trainable = 0, 0
    for i = 1, n do
        local name = classes[i]
        local entry = types[name]
        if not entry then
            entry = {cost = U.cost(name)}
            types[name] = entry
            local tech = U.class_tech(view, name)
            if tech and tech.producible and not tech.obsolete then
                for _, u in ipairs(U.producers(view, name, true)) do
                    entry.live = true
                    if not seen[u.id] then seen[u.id], sites = true, sites + 1 end
                end
            end
        end
        if entry.live then trainable = trainable + 1 end
        for _, r in ipairs(RES) do bill[r] = (bill[r] or 0) + (entry.cost[r] or 0) end
    end
    local seconds, bottleneck = 0, "none"
    for _, r in ipairs(RES) do
        local rate, price = view.income[r] or 0, bill[r] or 0
        if price > 0 then
            if rate <= 0 then return nil, sites, trainable, r end
            local wait = (60 * price + rate - 1) // rate
            if wait > seconds then seconds, bottleneck = wait, r end
        end
    end
    return seconds, sites, trainable, bottleneck
end

-- Requests describe missing troops *after* dispatch has assigned free
-- units. Two columns cannot use the same soldier. The army floor can
-- overlap either column. Apply paid production once to the combined need.
function P.shortfall(floor, owned, paid, additional)
    return math.max(0, math.max(floor - owned, additional) - paid)
end

-- One class can be useful to several missions. Consume actual production
-- first, then give matching ordinary orders the mission's priority.
-- Only the uncovered remainder needs a new request.
function P.allocate(need, paid, ordinary)
    local due = math.max(0, need - paid)
    local shared = math.min(ordinary, due)
    return due - shared, shared, math.max(0, paid - need)
end

-- Rebuild a list of open, unpaid needs each step. Priority breaks ties
-- for the same recruit. The order of the groups themselves is stable.
local REQUEST_ORDER = {"defense", "siege", "raid"}
local function purpose(g, name, siege)
    if g.mission ~= 2 or g.wonder_defend then return "defense" end
    return siege[name] and "siege" or "raid"
end

function P.requests(groups, siege, defending)
    local wanted = {defense={}, siege={}, raid={}}
    local paused = 0
    for _, g in ipairs(groups) do
        for _, slot in ipairs(g.slots or {}) do
            local kind = purpose(g, slot.c, siege)
            if kind == "defense" or not defending then
                local by_class = wanted[kind]
                by_class[slot.c] = (by_class[slot.c] or 0) + 1
            else
                paused = paused + 1
            end
        end
    end
    return wanted, paused
end

-- Order receipts and spending report
----------------------------------------------------------------------------------

-- A quote is not a payment. Read the new balance only after the engine
-- accepts a command. It applies civilization prices, refunds and any
-- partial fill. Never subtract the estimated cost a second time.
local function issue(view, purpose, action, ...)
    local code, reason, count, id = action(...)
    if code == "ok" then
        if view and view.receipts and ai.stock then view.stock = ai.stock() end
        if view and view.receipts then
            local r = view.receipts
            r[purpose] = (r[purpose] or 0) + 1
        end
    elseif view and view.receipts then
        local r = view.receipts
        r.refused = r.refused + 1
    end
    return code, reason, count, id
end

local function untouched_dock(memory, b)
    return b and (b.type == C.dock or b.type == C.navy_yard) and b.player == memory.me
        and not b.built and b.hp == 1 and not b.pending
end

-- A shore may be accessible without a usable building position.
-- Remember the worker's tile only for successful nearby assignments.
local function watch_dock(view, memory, b, worker)
    if not untouched_dock(memory, b) then return end
    local u = R.unit(worker)
    if not u then return end
    -- The location is the corner. A worker on the opposite shore
    -- can stand next to a large yard and still be far from that tile.
    local span = math.max(0, (R.class_of(b.type).size or 1) - 1)
    local dx = math.max(b.x - u.x, u.x - b.x - span, 0)
    local dy = math.max(b.y - u.y, u.y - b.y - span, 0)
    if dx*dx + dy*dy > 4^2 then return end
    local bm = B.state(memory)
    bm.docks = bm.docks or {}
    local last = bm.docks[b.id]
    local same = last and last.worker == worker
    bm.docks[b.id] = {worker=worker, x=u.x, y=u.y, sent=view.time, failed=same and last.failed or 0,
        prior_x=same and last.x or nil, prior_y=same and last.y or nil}
end

-- Dispatch checks the complete route before committing workers. A
-- partial receipt does not identify which workers were reassigned.
function P.send_crew(view, memory, ids, command, ...)
    local arg, x, y, bx, by = ...
    local kind, site, other
    if command == ai.build or command == ai.wall then
        kind = command == ai.wall and "wall" or "build"
        site = {x=x, y=y, type=arg}
        if kind == "wall" then other = {x=bx, y=by} end
    else
        kind = command == ai.garrison and "garrison" or "repair"
        if memory.dispatch then site = R.unit(arg) end
    end
    -- Plot construction takes wood at the worker's first build tick.
    -- When only wood is missing give research a short head start.
    if view and view.hold_plots and kind == "repair" and site
            and site.type == C.farm and site.hp == 1 and not site.built then
        return "failed", "irrigation", 0
    end
    if not R.crew_clear(memory, ids, kind, site, other) then
        return "failed", "unsafe_dispatch", 0
    end
    local target = (kind == "repair" or kind == "garrison") and arg or nil
    if not D.crew_free(ids, kind, target) then return "failed", "crew_assigned", 0 end
    local status, reason, sent, foundation = issue(view, kind, command, ids, ...)
    if status == "ok" and sent and sent > 0 then
        D.claim_crew(ids, kind, target or (kind == "build" and foundation or nil))
    end
    if status == "ok" and sent == #ids then
        R.crew_assigned(memory, ids, command == ai.garrison)
        if sent == 1 and memory.cp then
            if command == ai.repair then
                local b = R.unit(...)
                R.remember_builder(memory, ids[1], b)
                watch_dock(view, memory, b, ids[1])
            elseif command == ai.build and foundation then
                local class, x, y = ...
                R.remember_builder(memory, ids[1], {type=class, x=x, y=y, id=foundation, hp=1})
            end
        end
    end
    return status, reason, sent, foundation
end

-- Counts are accepted commands, not the number of units in a batch.
-- Report accepted commands since the last sample, plus the current
-- unpaid units. A partially filled row counts only its outstanding units.
local function counts_text(counts)
    local text = {}
    for _, k in ipairs(ai.keys(counts)) do text[#text+1] = k .. "=" .. counts[k] end
    return table.concat(text, " ")
end

function P.report(view, memory)
    local um = U.state(memory)
    local recent = um.spending or {}
    um.spending = recent
    for k, n in pairs(view.receipts) do recent[k] = (recent[k] or 0) + n end
    if view.time % 30000 >= 1000 then return end
    local pending, blocked = {}, {}
    for e, list in ipairs(um.req) do
        for _, q in ipairs(list) do
            local kind = q.purpose or "ordinary"
            pending[kind] = (pending[kind] or 0) + q.n
            local held = view.deferred[q]
            local left = q.n
            while held and left > 0 do
                local n = math.min(left, held.n)
                blocked[held.why] = (blocked[held.why] or 0) + n
                left, held = left - n, held.previous
            end
            if left > 0 then
                local why = e > view.epoch + 1 and "epoch" or "next"
                blocked[why] = (blocked[why] or 0) + left
            end
        end
    end
    print(string.format("classic_lua purchases pending=%d/%d/%d/%d paused=%d %s deferred=[%s]",
        pending.ordinary or 0, pending.defense or 0, pending.siege or 0, pending.raid or 0,
        view.paused or 0, counts_text(recent), counts_text(blocked)))
    um.spending = nil
end

-- Availability and player settings
----------------------------------------------------------------------------------

local priorities = {
    [0] = { -- No contact yet
        {"workers", "settle", "advance", "defense", "build", "scout"},
        {"morale", "research", "improve"},
    },
    [1] = { -- Contact
        {"advance", "research", "settle", "workers", "build", "morale"},
        {"defense", "scout", "improve"},
    },
    [2] = { -- Taking damage
        {"improve", "defense", "build", "workers", "settle", "morale"},
        {"research", "advance", "scout"},
    },
}

-- Which optional requests may enter this cycle? Keep the Classic personality
-- limits and tie breaks. Urgent responses and previously accepted orders do
-- not have to win another place in this list to continue.
function P.eligible(stock, b, until_attack, until_advance, damaged)
    local peace = not until_attack or until_attack > b.manager_attack_wait * 1000
    local equipment = math.min(stock.food, stock.gold, stock.iron)
    return {
        workers = peace and stock.food >= (b.enable_stock_production or 0),
        settle = stock.wood >= (b.enable_stock_resource or 0),
        advance = peace and until_advance ~= nil and until_advance < b.manager_epoch_advance_wait * 1000,
        defense = damaged or equipment >= (b.enable_stock_defense or 0),
        build = math.max(stock.wood, stock.stone) >= (b.enable_stock_build or 0),
        scout = equipment >= (b.enable_stock_exploration or 0),
        morale = stock.wood >= (b.enable_stock_build or 0),
        research = stock.gold >= (b.enable_stock_research or 0),
        improve = stock.gold >= (b.enable_stock_combat or 0),
    }
end

local function select_rules(rules, eligible, limit)
    local enabled, count = {}, 0
    local function take(name)
        if count >= limit then return end
        enabled[name], count = true, count + 1
    end
    for _, name in ipairs(rules[1]) do
        if eligible[name] then take(name) end
    end
    if count > 0 then
        local other = {}
        for _, name in ipairs(rules[2]) do
            if eligible[name] then other[#other+1] = name end
        end
        for i = #other, 2, -1 do
            local j = ai.random(1, i)
            other[i], other[j] = other[j], other[i]
        end
        for _, name in ipairs(other) do take(name) end
    end
    return enabled
end

-- In the land opening the town itself decides when to commission
-- prerequisites. It does not need a second place in the manager lottery.
local function advances_on_state(memory)
    return memory.spears and (U.hire_for_jobs(memory) or P.island_opening(memory))
        and not T.cheat(memory, "epochs")
end

function P.priorities(view, memory)
    local cp, civ, b = memory.cp, CIV.state(memory), memory.t.behavior
    local enabled = {}
    if memory.t.all_managers then
        for _, names in ipairs(priorities[0]) do
            for _, name in ipairs(names) do enabled[name] = true end
        end
    else
        local until_advance
        if not advances_on_state(memory) then until_advance = math.max(0, civ.next_advance - view.time) end
        local until_attack
        if not (memory.spears and U.hire_for_jobs(memory) and view.era >= ERA.copper) then
            until_attack = math.max(0, cp.next_attack - view.time)
        end
        local eligible = P.eligible(view.stock, b, until_attack,
            until_advance, cp.building_damaged or cp.citizen_damaged)
        enabled = select_rules(priorities[cp.combat_state] or priorities[2], eligible, b.max_enabled_managers + 1)
    end
    civ.enabled_advance = enabled.advance or false
    R.state(memory).settle_enabled = enabled.settle or false
    RS.state(memory).enabled = enabled.research or false
    U.state(memory).enabled = enabled.workers or false
    civ.counts_enabled = enabled.build or false
    civ.morale_enabled = enabled.morale or false
    cp.defense_enabled = enabled.defense or false
    cp.explore_enabled = enabled.scout or false
    cp.improve_enabled = enabled.improve or false
    cp.next_enable = view.time + b.enable_interval_k
end

-- First town
----------------------------------------------------------------------------------

function P.first_town(view, memory, avail, sites)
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
                    P.send_crew(view, memory, {builder}, ai.build, storage, x, y)
                end
                return
            end
        end
    end
end

-- Money and reservations
----------------------------------------------------------------------------------

-- AddCosts(node, n): a cost table (by resource name, scaled as the player pays) times n into the needs
function P.add_costs(memory, cost, n)
    local rm = R.state(memory)
    for _, r in ipairs(RES) do
        local c = cost[r] or 0
        if c > 0 then
            rm.needs[r] = rm.needs[r] + c * n
        end
    end
end

function P.remove_costs(memory, cost, n)
    local rm = R.state(memory)
    for _, r in ipairs(RES) do
        local c = cost[r] or 0
        if c > 0 then
            rm.needs[r] = rm.needs[r] - c * n
        end
    end
end

-- Spend: what was gathered since the last step lowers the needs (EEComputerPlayer::AddResource -> Spend; the view's
-- income_total is the same sum)
function P.spend_income(view, memory)
    local rm = R.state(memory)
    local total = view.income_total
    if total == nil then
        return
    end
    for _, r in ipairs(RES) do
        local last = rm.last_income[r]
        if last ~= nil and total[r] > last then
            rm.needs[r] = rm.needs[r] - (total[r] - last)
        end
        rm.last_income[r] = total[r]
    end
end

local function sum_cost(cost)
    local s = 0
    for _, r in ipairs(RES) do
        s = s + (cost[r] or 0)
    end
    return s
end

-- Opening
----------------------------------------------------------------------------------

local SPEAR = "inf02_spearman"
local BOATS = 12

function P.stone(view, memory)
    memory.spears.stone = view.time
    local tech = U.class_tech(view, SPEAR)
    if tech and tech.producible then
        memory.cp.favorite_land = SPEAR
        -- Only replace unstarted standing army requests. A group waiting
        -- for a specific unit still needs its requested class.
        local club = "inf01_clubman"
        local spare = U.state(memory).waiting[club] or 0
        for _, group in pairs(memory.army and memory.army.groups or {}) do
            for _, slot in ipairs(group.slots or {}) do
                if slot.asked and slot.c == club then spare = spare - 1 end
            end
        end
        local replaced = spare > 0 and P.cancel_units(memory, club, spare) or 0
        local count = math.max(3, replaced)
        P.request_unit(view, memory, SPEAR, count)
        print(string.format("classic_lua stone.spears count=%d replaced=%d", count, replaced))
    end
end

-- Postpone requests that compete for the first two drop sites' builders
-- and wood. A tower still covers the opening workforce.
function P.defer_building(view, memory, class)
    if class == C.temple then return true end
    if class == C.barracks then return U.workers(view, memory) < 12 end
    if class == T.guard(view) then
        return U.workers(view, memory) < 10 or #ai.units{type = class} > 0
    end
    return false
end

-- Leave room for a dock and the first fleet while the coast is scouted.
-- Time out even without a viable fishing site.
function P.save_wood(view, memory, class)
    local stone = memory.spears.stone
    return stone and not memory.t.waterless and view.time - stone < 300000 and view.stock.wood < T.FLEET_WOOD
        and (class == C.temple or class == C.archery_range or class == C.town_center or class == C.settlement or class == C.house)
end

-- While there is still a long food shortage, spare cutters can help
-- pay for Stone. Leave enough wood for a dock and three fishing boats
-- at the player's prices. Payment clears the pending request.
function P.opening_food(view, memory, next_age)
    if not memory.spears or view.era ~= ERA.prehistoric or not memory.rs
            or memory.rs.pending ~= view.epoch + 1 then return false end
    if view.stock.food + 2 * (view.income.food or 0) >= (next_age.cost.food or 0) then return false end
    local dock = U.cost(C.dock).wood
    local boat = U.cost(T.fishing_boat_class(ERA.stone)).wood
    return dock and boat and view.stock.wood >= dock + 3 * boat
end

-- With room for only one or two crews on food, extra citizens usually
-- end up cutting wood. Bank the food for Stone when wood is plentiful.
function P.free_workers(view, memory)
    if R.food_limited(view, R.state(memory)) then return 20 end
    return 30
end

-- Once Bronze is due, a single missing building can leave the army
-- spending the wood it needs for many minutes. Give the university one
-- short opportunity, retaining the usual tech, site and budget checks.
function P.prepare_bronze(view, memory)
    local plan = memory.spears
    if plan.university_until or view.threat_strength ~= 0 or #R.of_type(C.university) > 0 then return end
    local tech = U.class_tech(view, C.university)
    if tech and tech.producible and not tech.researched and tech.counts_toward_epoch then
        P.request_building(view, memory, C.university, false, true)
        plan.university_until = view.time + 300000
        print("classic_lua bronze.university")
    end
end

function P.save_materials(view, memory, class, cost, n)
    -- The university and first granary can each reserve the same wood.
    -- Honor the paid Copper plan first, then resume saving for Bronze.
    if class == C.granary and view.irrigation_cost and view.irrigation_cost.granary then return false end
    local until_ms = memory.spears.university_until
    if not until_ms or view.time >= until_ms or class == C.university or view.threat_strength ~= 0
        or #R.of_type(C.university) > 0 then return false end
    local hold = U.cost(C.university)
    for _, r in ipairs({"wood", "stone"}) do
        local price = (cost[r] or 0) * n
        if price > 0 and view.stock[r] - price < (hold[r] or 0) then return true end
    end
    return false
end

-- Coast demand is two boats per known fish. Allow up to four per
-- shoal in the opening fleet. Keep each order to three or fewer.
function P.opening_boats(view, memory, coast)
    local plan = memory.spears
    if view.time < (plan.next_boats or 0) then return end
    plan.next_boats = view.time + 10000
    require("classic_lua.spears").clear_launch(view, plan)
    local wanted = math.min(BOATS, coast(view, memory) * 2)
    if wanted == 0 or #ai.units{type = C.dock, built = true} == 0 then return end
    local boat = T.boat(view)
    local n = wanted - view.boats
    if n > 0 and not U.is_requested(memory, boat) and not U.in_production(view, boat) then
        P.request_unit(view, memory, boat, math.min(3, n))
    end
end

function P.first_boats(view, class)
    return class == T.boat(view) and view.boats < BOATS
end

-- Unit demand, production and replacement
----------------------------------------------------------------------------------

-- ---------------------------------------------------------------------------------------------------------------
-- EEComputerPlayer::CanAfford (the classic engine's override; a Lua seat's engine check is the plain one, so the port
-- makes the classic's checks before it orders: docs/Ai/AI_LUA_UNITS.md decision 1)

-- New (AI_RESEARCH 8.85): citizens are trained past the epoch reserve while the player has fewer workers than this
-- (the C++: below RECOVERY only). The reserve had held the food for the next epoch while the economy was too small to
-- fill it, and the port's citizens stalled for 15-20 minutes; the advance now waits for an economy that carries it
-- (32 seeds: Prehistoric land 22-3 against 13-13, a Stone Age start on land 14-9 against 2-21, a Copper Age start on
-- the islands 19-0 against 3-18)
local RESERVE_FREE_WORKERS = 50
local FULL_ONCE_ORDERED = true

-- EECPArmyThreat: enemy soldiers within 40 tiles of the town centre stronger (hit points x attack) than the own army;
-- for 4 minutes. DEVIATION (fog): the soldiers seen (the original reads every player's units)
function P.army_threat(view, memory)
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
    local tree = U.tree(view)
    for _, id in ipairs(ai.units{category = "building", built = true}) do
        local u = R.unit(id)
        if u ~= nil and u.producing ~= nil then
            local t = tree.byId[u.producing]
            if t ~= nil and t.makes ~= nil and U.is_military_class(t.makes) then
                n = n + 1
            end
        end
    end
    return n
end

-- the epoch pressure share of the pending advance's reserve (0..1000), and the pending epoch's cost (nil: none)
function P.reserve_share(view, memory)
    if memory.rs == nil or memory.rs.pending == nil or T.cheat(memory, "epochs") then
        return 0, nil
    end
    if advances_on_state(memory) then
        local e = ai.epoch(memory.rs.pending)
        return 1000, e and e.cost
    end
    local p = memory.t.personality
    local pressure = P.epoch_pressure_k(view, memory)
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
    if FULL_ONCE_ORDERED and CIV.state(memory).advancing then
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

-- A dock can train a warship or a carrier. A carrier still needs a
-- fighter. Protect one requested pair until the carrier is paid for,
-- then only the fighter. Stop when a combat ship is paid for or active.
local SPACE_FIGHTER = "sp15_space_fighter"
local combat_ships = {"sp15_space_corvette", "sp15_capital_ship", SPACE_FIGHTER}
local function first_hull(view, memory, waiting)
    if U.count(C.space_dock) == 0 and not B.is_queued(memory, C.space_dock) then return end
    local chosen
    for _, name in ipairs(combat_ships) do
        if U.count(name) > 0 or U.in_production(view, name) then return end
        if not chosen and name ~= SPACE_FIGHTER and (waiting[name] or 0) > 0 then chosen = name end
    end
    local fighter = (waiting[SPACE_FIGHTER] or 0) > 0 and U.cost(SPACE_FIGHTER)
    if U.count(C.space_carrier) > 0 or U.in_production(view, C.space_carrier) then
        if fighter then return fighter, SPACE_FIGHTER end
        return
    end
    if (waiting[C.space_carrier] or 0) > 0 then
        local ship = U.cost(C.space_carrier)
        if not fighter then return ship, C.space_carrier end
        local price = {}
        for _, r in ipairs(RES) do price[r] = (ship[r] or 0) + (fighter[r] or 0) end
        return price, C.space_carrier
    end
    if chosen then return U.cost(chosen), chosen end
end

-- Standard starts can spend the iron for a corvette on one more
-- infantry order every time it arrives. Only hold an order a ready
-- producer can take within three minutes at the current income.
local FIRST_SHIP_SECONDS = 180
local WAR_RAFT = "s02_stone_frigate_war_raft"
local function fleet_budget(view, memory, waiting, room)
    if memory.t.deathmatch then return first_hull(view, memory, waiting) end
    if room < 1 or D.home_under_attack(memory) then return end
    local price, name = first_hull(view, memory, waiting)
    if not price then return end
    local tech = U.class_tech(view, name)
    if not tech or not tech.producible or tech.obsolete then return end
    if P.reserve_deadline(view, price) > FIRST_SHIP_SECONDS then return end
    for _, u in ipairs(U.producers(view, name, true)) do
        if u.queue == 0 then return price end
    end
end

-- A forming attack can keep buying cheap wood units until it
-- marches without its guns. Protect one queued factory only if
-- a minute of deliveries can pay for it. A foundation suffices.
function P.factory_budget(view, memory, groups, siege, defending)
    if defending or #groups == 0 or view.era < ERA.bronze or view.era > ERA.industrial
            or view.army_count < 16 or not U.hire_for_jobs(memory) or view.threat_strength > 0 then return end
    for _, g in ipairs(groups) do
        if g.march_size and g.role == "army" and g.phase == "wait" and g.mission == 2
                and not g.air and not g.sea and not g.spaceship then
            for _, slot in ipairs(g.slots or {}) do
                if siege[slot.c] then
                    local factory = C.siege_factory
                    if not B.is_queued(memory, factory) or #ai.units{type=factory, limit=1} > 0 then return end
                    local tech = U.class_tech(view, factory)
                    if not tech or not tech.producible or tech.obsolete then return end
                    local wood = U.cost(factory).wood or 0
                    if wood > 0 and (view.income.wood or 0) >= wood then return {wood=wood, group=g} end
                    return
                end
            end
        end
    end
end

-- CanAfford(class or tech cost, n): the stock covers it, and the classic's rules hold
function P.can_afford(view, memory, cost, n, class, is_epoch)
    if is_epoch and T.cheat(memory, "epochs") then
        return true
    end
    for _, r in ipairs(RES) do
        if (cost[r] or 0) * n > view.stock[r] then
            return false, r
        end
    end
    if is_epoch or T.cheat(memory, "epochs") then
        return true
    end
    if view.rebuild_wood and (cost.wood or 0) > 0 and view.stock.wood - cost.wood * n < view.rebuild_wood
            and class ~= C.barracks
            and not ((class == C.farm or class == C.granary or class == C.robotic_farm)
                and view.stock.food < PRIORITY_CITIZENS * (U.cost(C.citizen).food or 0))
            and class ~= C.citizen and class ~= C.female_citizen then
        return false, "barracks"
    end
    local factory = view.factory_budget
    if factory and (cost.wood or 0) > 0 and view.stock.wood - cost.wood * n < factory.wood
            and class ~= C.siege_factory and class ~= C.farm and class ~= C.granary
            and class ~= C.settlement and class ~= C.citizen and class ~= C.female_citizen then
        local g = factory.group
        if not g.saved_wood then
            print(string.format("classic_lua factory.save id=%d need=%d have=%d income=%d defer=%s use=%d",
                g.id, factory.wood, view.stock.wood, view.income.wood, class or "-", cost.wood * n))
            g.saved_wood = true
        end
        return false, "factory"
    end
    if view.irrigation_cost and class ~= C.farm and not (class == C.granary and view.irrigation_cost.granary)
            and not ((class == C.citizen or class == C.female_citizen) and U.workers(view, memory) - view.boats < RECOVERY)
            and draws_on(view.stock, cost, n, view.irrigation_cost, 1000) then
        return false, "irrigation"
    end
    if view.coast_price and class ~= WAR_RAFT
            and draws_on(view.stock, cost, n, view.coast_price, 1000) then
        return false, "raft"
    end
    if view.mining_cost and draws_on(view.stock, cost, n, view.mining_cost, 1000)
            and not ((class == C.citizen or class == C.female_citizen)
                and U.workers(view, memory) - view.boats < RECOVERY) then
        return false, "mining"
    end
    if view.line_cost and draws_on(view.stock, cost, n, view.line_cost, 1000) then
        return false, "line"
    end
    if view.hull_price and class ~= C.space_carrier and class ~= SPACE_FIGHTER
            and class ~= "sp15_space_corvette"
            and class ~= "sp15_capital_ship" and draws_on(view.stock, cost, n, view.hull_price, 1000) then
        return false, "first_ship"
    end
    if view.granary_wood and class ~= C.granary and class ~= C.robotic_farm
            and (cost.wood or 0) > 0 and view.stock.wood - cost.wood * n < view.granary_wood then
        return false, "granary"
    end
    if view.field_wood and class ~= view.field_class and class ~= C.university
            and (cost.wood or 0) > 0
            and view.stock.wood - cost.wood * n < view.field_wood then
        return false, "field"
    end
    local threshold = RESERVE_FREE_WORKERS
    if memory.spears then
        -- Bank food for Stone earlier, then grow while saving for Copper.
        if view.era == ERA.prehistoric then
            threshold = P.free_workers(view, memory)
        elseif view.era == ERA.stone then
            if P.save_wood(view, memory, class) then return false, "opening_wood" end
            if P.first_boats(view, class) then return true end
            -- Keep the crew that can still reach farms. Once Copper is
            -- ordered, higher staffing must use the one-payment allowance
            -- below or leave enough food for the transition.
            -- Island crews still need hands for the docks and mines.
            if memory.spears.save_at and memory.civ and memory.civ.advancing
                    and not P.island_opening(memory) then
                threshold = 32 + view.boats
            else
                threshold = 75
            end
        elseif view.era == ERA.copper and P.save_materials(view, memory, class, cost, n) then
            return false, "opening_materials"
        end
    end
    local citizen = class == C.citizen or class == C.female_citizen
    local few = U.workers(view, memory) < RECOVERY
    if citizen and (few or U.workers(view, memory) < threshold) then
        return true
    end
    -- New (AI_RESEARCH 8.97): on island and planets maps the fishing boats, then the granary and its farms, are the
    -- food: the stock pays them whatever the epoch's reserve holds (with the whole advance kept once it is ordered, a
    -- Large Islands town with a dock had no boat all game)
    if (memory.t.island or memory.t.planets)
        and (class == C.granary or class == C.farm or class == T.boat(view)) then
        return true
    end
    -- military.prehistoric_army: the Prehistoric army cap unless a stronger enemy army is near
    local cap = view.era <= ERA.prehistoric and (memory.t.personality.prehistoric_army or 0) or 0
    if cap > 0 and class ~= nil and U.is_military_class(class) and count_soldiers(view) >= cap
        and not P.army_threat(view, memory) then
        return false, "army_cap"
    end
    if not citizen and few then
        local cc = U.cost(C.citizen)
        for _, r in ipairs(RES) do
            local c = (cost[r] or 0) * n
            if c > 0 and (cc[r] or 0) > 0 and view.stock[r] - c < cc[r] then
                return false, "recovery"
            end
        end
    end
    local share, reserved = P.reserve_share(view, memory)
    if reserved == nil or share <= 0 then
        return true
    end
    -- Keep enough residents to fill the mines, and a first screen the
    -- town can replace, even after the order for Copper. Stop using
    -- reserve resources when the last payment is close.
    if memory.spears and view.era == ERA.stone and U.hire_for_jobs(memory) and n == 1
            and memory.spears.save_at and view.income_total
            and (citizen and U.workers(view, memory) - view.boats < 80
                or class and view.army_count < 18 and R.class_of(class).category == "soldier")
            and P.reserve_deadline(view, reserved) >= 240 then
        local within = true
        for _, r in ipairs(RES) do
            if (cost[r] or 0) > 0 and view.stock[r] - cost[r] < (reserved[r] or 0)
                    and view.income_total[r] >= memory.spears.save_at[r] then
                within = false
            end
        end
        if within then return true end
    end
    -- economy.claim_needed: an advance that cannot be reached reserves nothing (a resource short with no gatherer)
    if memory.t.personality.claim_needed then
        local rm = R.state(memory)
        -- A lone miner under attack cannot finance the advance by itself.
        -- Keep the army rebuilding even if that worker resumed gathering.
        if n == 1 and view.era >= ERA.bronze and class and not citizen and U.hire_for_jobs(memory)
                and view.army_count < 16 and view.threat_strength > view.army_strength
                and R.class_of(class).category == "soldier" and R.class_of(class).domain == "land"
                and require("classic_lua.army").favorite_land_ok(class) then
            for _, kind in ipairs({"iron", "gold"}) do
                if #rm.lists[kind] == 1
                        and (reserved[kind] or 0) > view.stock[kind] + 3 * (view.income[kind] or 0)
                        and draws_on(view.stock, cost, n, reserved, share)
                        and view.army_count + U.military_in_production_now(view, "land") + n <= 16 then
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
            for _, u in ipairs(U.producers(view, class, true)) do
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
    local held = draws_on(view.stock, cost, n, reserved, share)
    if held then return false, "reserve_" .. held end
    return true
end

-- ---------------------------------------------------------------------------------------------------------------
-- In the Low games eight workers covered nine out of ten construction
-- and repair samples. Keep four more available for immediate replacements.

function P.wanted_citizens(view, memory)
    return R.memo("wanted_citizens", function()
        return P.wanted_citizens_now(view, memory)
    end)
end

-- Consider the most depleted stock first, then the nearest deposit.
-- This is a candidate for this construction pass only.
function P.mine_to_claim(view, sites)
    if not sites or view.era < ERA.copper then return end
    local tx, ty = R.town(view)
    if not tx then return end
    local best, lowest, nearest = nil, 1500, nil
    for _, site in ipairs(sites) do
        local stock = view.stock[site.kind]
        local distance = d2(tx, ty, site.x, site.y)
        if stock < lowest or (best and stock == lowest and distance < nearest) then
            best, lowest, nearest = site, stock, distance
        end
    end
    return best
end

function P.wanted_citizens_now(view, memory)
    local cap = view.population_cap
    local share_limit = cap * worker_share(view, memory) // 1000
    local mainland = U.hire_for_jobs(memory)
    if mainland or island_jobs(view, memory) then
        local patches, fields, hunt, wood, sites, worked = R.land_jobs(view, memory)
        if mainland then
            view.working_outpost = worked and memory.spears and view.era >= ERA.copper
            view.mine_claim = P.mine_to_claim(view, sites)
        end
        local jobs = patches + fields + hunt + wood
        -- workers() includes fishing boats. Losing one must not open a land job.
        local target = P.worker_target(share_limit, jobs, view.boats)
        if view.time % 60000 < 1000 then
            print(string.format("classic_lua labor.jobs patches=%d fields=%d hunt=%d wood=%d boats=%d"
                .. " spare=%d ceiling=%d land_target=%d", patches, fields, hunt, wood, view.boats,
                SPARE_CITIZENS, share_limit, P.land_target(target, view.boats)))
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

function P.request_unit(view, memory, class, n, purpose)
    local um = U.state(memory)
    local t = U.class_tech(view, class)
    if t == nil or n <= 0 then
        return
    end
    local list = um.req[t.epoch + 1]
    if list == nil then
        return
    end
    local cost = U.ledger_cost(class)
    for _, q in ipairs(list) do
        if q.class == class and q.purpose == purpose then
            P.add_costs(memory, cost, n)
            q.n = q.n + n
            um.waiting[class] = (um.waiting[class] or 0) + n
            return
        end
    end
    local done = false
    local others = {}
    for _, p in ipairs(t.producers or {}) do
        if U.count(p) > 0 then
            done = true
            break
        end
        if p ~= C.citizen and p ~= C.town_center then
            others[#others + 1] = p
        end
    end
    if not done and #others > 0 then
        table.sort(others, function(a, b)
            local ca, cb = sum_cost(U.cost(a)), sum_cost(U.cost(b))
            if ca ~= cb then
                return ca < cb
            end
            return a < b
        end)
        for _, p in ipairs(others) do
            local pt = U.class_tech(view, p)
            if pt ~= nil and pt.available then
                -- A space carrier is a mobile producer. The building flag
                -- also covers it, but citizens cannot construct one.
                if p == C.space_carrier then
                    if (um.waiting[p] or 0) == 0 and not U.in_production(view, p) then
                        P.request_unit(view, memory, p, 1)
                    end
                elseif R.class_of(p).building then
                    P.request_building(view, memory, p, false, false)
                else
                    P.request_unit(view, memory, p, 1)
                end
                done = true
            end
        end
    end
    if done then
        P.add_costs(memory, cost, n)
        list[#list + 1] = {class = class, n = n, purpose = purpose}
        um.waiting[class] = (um.waiting[class] or 0) + n
    end
end

-- Release the unpaid portion exactly once. Started units are paid by
-- income and have already left the waiting count.
local function unrequest(memory, um, q, n)
    if n <= 0 then return end
    P.remove_costs(memory, U.ledger_cost(q.class), n)
    um.waiting[q.class] = math.max(0, (um.waiting[q.class] or 0) - n)
end

-- CancelRequest: up to n of a class's unstarted requests dropped (the earliest epochs' first); their costs leave the
-- needs. Returns how many
function P.cancel_units(memory, class, n, purpose)
    local um = U.state(memory)
    local left = n
    for e = 1, #um.req do
        local list = um.req[e]
        local k = 1
        while left > 0 and k <= #list do
            local q = list[k]
            if q.class == class and q.purpose == purpose then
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
function P.drop_units(view, memory, epoch)
    local um = U.state(memory)
    for e = 1, epoch do
        local list = um.req[e]
        for k = #list, 1, -1 do
            local t = U.class_tech(view, list[k].class)
            if t ~= nil and t.obsolete_epoch < epoch then
                unrequest(memory, um, list[k], list[k].n)
                table.remove(list, k)
            end
        end
    end
end

function P.future_units(view, memory)
    local um = U.state(memory)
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
function P.can_train_priest(view, name)
    return view.army_strength > view.threat_strength
        and ai.stock().food - (U.cost(name).food or 0) >= 2 * (U.cost(C.citizen).food or 0)
        and U.count("priest") + U.count("emissary") == 0
        and not U.in_production(view, "priest") and not U.in_production(view, "emissary")
end

-- Prefer docks with no visible warship nearby. Keep the normal
-- production options when every dock is under pressure.
function P.fishing_docks(view, plan, docks)
    local clear, first = {}, nil
    for _, dock in ipairs(docks) do
        if #ai.seen{enemy=true, armed=true, category="ship", near={dock.x,dock.y,14}, limit=1} > 0 then
            first = first or dock
        else
            clear[#clear+1] = dock
        end
    end
    -- Recheck visibility on each purchase. A new dock can open or
    -- the threat can move while the blocked count stays the same.
    local blocked = #docks - #clear
    local danger, alternative = first and first.id, clear[1] and clear[1].id
    if (plan.blocked_docks or 0) ~= blocked or blocked > 0 and
            (plan.dock_at_risk ~= danger or plan.dock_alternative ~= alternative or plan.dock_options ~= #clear) then
        plan.blocked_docks = blocked
        plan.dock_at_risk, plan.dock_alternative, plan.dock_options = danger, alternative, #clear
        print(string.format("classic_lua launch.docks blocked=%d clear=%d first=%d boats=%d alternative=%d",
            blocked, #clear, danger or 0, view.boats or 0, alternative or 0))
    end
    return #clear > 0 and clear or docks
end

-- StartProduction: the request's units round robin at the least busy built producers (ai.train one at a time);
-- -> how many were started
local function start_production(view, memory, q, count, idle_only, reason)
    if q.class == "priest" or q.class == "emissary" then
        if not P.can_train_priest(view, q.class) then return 0 end
        count = math.min(count, 1)
    end
    local units = U.producers(view, q.class, true)
    -- All new boats need a safe launch. After the scouting pair,
    -- also require a vacant school. Leave blocked requests unpaid.
    if #units > 0 and P.island_opening(memory) and view.era >= ERA.copper
            and q.class == T.boat(view) then
        local jobs = {}
        for _, d in ipairs(units) do
            if R.fishing_job(memory, d, q.class, view.boats < 2) then jobs[#jobs+1] = d end
        end
        local closed = #jobs == 0 or nil
        if memory.spears.fishery_closed ~= closed then
            print(string.format("classic_lua fishing.%s boats=%d docks=%d available=%d",
                closed and "pause" or "resume", view.boats, #units, #jobs))
            memory.spears.fishery_closed = closed
        end
        units = jobs
    end
    if #units > 1 and memory.spears and not memory.t.deathmatch and view.era >= ERA.stone and view.era <= ERA.bronze
            and q.class == T.boat(view) then
        units = P.fishing_docks(view, memory.spears, units)
    end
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
    -- A paid line upgrade can finish between tree reads. Admission can
    -- still succeed for the old class, which would be refunded as soon
    -- as it reached the front. Keep this payment for the next request.
    if U.retired(view, memory, q.class) then
        print(string.format("classic_lua recruit.changed class=%s orders=%d", q.class, count))
        return 0
    end
    -- For a partial round of hires among idle centers, avoid sending
    -- citizens out beside visible enemies. Keep the same number of hires.
    if q.class == C.citizen and view.era >= ERA.bronze and U.hire_for_jobs(memory)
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
    -- Keep one replacement waiting per active line. A second
    -- formation can share the same producer and the same budget.
    local slots
    if view.era>=ERA.atomic_modern and memory.t.island and memory.t.deathmatch
            and U.is_military_class(q.class) then
        slots={}
        for i,u in ipairs(units) do slots[i]=2-(u.queue or 0) end
    end
    local made, j = 0, 1
    for _ = 1, count do
        if slots then
            local first=j
            while slots[j]<=0 do
                j=j % #units + 1
                if j==first then break end
            end
            if slots[j]<=0 then break end
            slots[j]=slots[j]-1
        end
        local why = reason or q.purpose or (q.class == C.citizen and "worker" or "ordinary")
        local code, _, sent = issue(view, why, ai.train, units[j].id, q.class, 1)
        if code ~= "ok" or sent == 0 then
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
    local um = U.state(memory)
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
    if view.stock.food - (cost.food or 0) < 2 * (U.cost(C.citizen).food or 0) then return false end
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

local function try_defender(view, memory, q, goal, slow, alarm)
    -- A siege specialist such as a Samson is classified as a soldier.
    -- Keep the extra training slot for ordinary land combatants.
    if q.n <= 0 then return false end
    local c = R.class_of(q.class)
    if c.category ~= "soldier" or c.domain ~= "land"
        or not require("classic_lua.army").favorite_land_ok(q.class) then return false end
    local cost = U.cost(q.class)
    local spend = draws_on(view.stock, cost, 1, goal, 1000)
    if not spend then return false end
    if alarm then
        if view.stock.food - (cost.food or 0) < 2 * (U.cost(C.citizen).food or 0) then return false end
        if alarm.deadline and not P.can_refill(view, goal, cost, alarm.deadline, true) then return false end
        local _, reason = P.can_afford(view, memory, cost, 1, q.class)
        if reason ~= "reserve_" .. spend then return false end
    elseif not relief_price(view, goal, cost) or P.can_afford(view, memory, cost, 1, q.class) then
        return false
    end
    local t = U.class_tech(view, q.class)
    local now = t and ai.techs{id = t.id}[1]
    if not now or not now.producible or not now.affordable then return false end
    if start_production(view, memory, q, 1, true, "emergency") == 0 then return false end
    print(string.format("classic_lua relief.train class=%s tech=%d army=%d age=%d slow=%s draw=%s cost=%d income=%d",
        q.class, t.id, view.army_count, view.epoch, slow, spend, cost[spend], view.income[spend]))
    return true
end

-- The ordinary pass has already handled the normal budget and
-- citizen orders. Fill one existing request at an idle producer.
local function fund_defender(view, memory, um, goal, slow, alarm)
    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for k, q in ipairs(list) do
            if try_defender(view, memory, q, goal, slow, alarm) then
                q.n = q.n - 1
                if q.n == 0 then table.remove(list, k) end
                return true
            end
        end
    end
end

-- Estimate the longest wait at current rates, capped at ten minutes.
function P.reserve_deadline(view, goal)
    local seconds = 0
    for _, r in ipairs(RES) do
        local short = (goal[r] or 0) - view.stock[r]
        if short > 0 then
            local rate = view.income[r] or 0
            if rate <= 0 then return 600 end
            seconds = math.max(seconds, 60 * short // rate)
        end
    end
    return math.min(seconds, 600)
end

-- Normally leave one full minute of slack. An existing request
-- during an attack can use that minute up to the current bottleneck.
function P.can_refill(view, goal, cost, deadline, urgent)
    local seconds = urgent and deadline or deadline - 60
    for _, r in ipairs(RES) do
        local price = cost[r] or 0
        local short = (goal[r] or 0) - view.stock[r] + price
        if price > 0 and short > 0 then
            local income = view.income[r] or 0
            if not urgent and income < 2 * price then return false end
            if 60 * short > seconds * income then return false end
        end
    end
    return true
end

-- Under immediate threat the preferred class may be waiting on a
-- scarce metal. Try one affordable alternative at an idle building
-- after ordinary requests have had a chance to spend.
local function available_defender(view, memory, name, goal, deadline, food, rebuild)
    local record = R.class_of(name)
    if replace_line(view, name) and record.family ~= LANCER then return end
    if record.category ~= "soldier" or record.domain ~= "land"
            or not require("classic_lua.army").favorite_land_ok(name) then return end
    local tech = U.class_tech(view, name)
    if not tech or tech.obsolete or not tech.producible then return end
    local cost = U.cost(name)
    if view.stock.food - (cost.food or 0) < food then return end
    local allowed, why = P.can_afford(view, memory, cost, 1, name)
    local draw = draws_on(view.stock, cost, 1, goal, 1000)
    if not allowed and (not draw or why ~= "reserve_" .. draw) then return end
    if draw and not P.can_refill(view, goal, cost, deadline) then
        if not rebuild then return end
        -- A missing home guard can cost some time to Bronze. Limit a
        -- replacement to half a minute of income for each reserve it uses.
        for _, resource in ipairs(RES) do
            local price = cost[resource] or 0
            if view.stock[resource] - price < (goal[resource] or 0)
                    and price * 2 > (view.income[resource] or 0) then return end
        end
    end
    for _, producer in ipairs(U.producers(view, name, true)) do
        if producer.queue == 0 then
            local now = ai.techs{id = tech.id}[1]
            if now and now.producible and now.affordable then
                return (record.epoch or 0) * 1000 + (record.attack or 0), draw
            end
            return
        end
    end
end

local function choose_defender(view, memory, um, goal, deadline, rebuild)
    local food = 2 * (U.cost(C.citizen).food or 0)
    local best, score, draw
    for _, spec in ipairs(view.costs or {}) do
        if spec.military and not spec.building and (um.waiting[spec.type] or 0) == 0 then
            local rank, resource = available_defender(view, memory, spec.type, goal, deadline, food, rebuild)
            if rank and (not score or rank > score) then
                best, score, draw = spec.type, rank, resource
            end
        end
    end
    if not best or start_production(view, memory, {class=best}, 1, true, "emergency") == 0 then return end
    P.add_costs(memory, U.ledger_cost(best), 1)
    print(string.format("classic_lua relief.alternate army=%d class=%s horizon=%d draw=%s%s",
        view.army_count, best, deadline, draw or "none", rebuild and " rebuild=1" or ""))
    return true
end

function P.alternate_defender(view, memory, um)
    if view.era < ERA.copper or view.time % 5000 > 1050
            or not (U.hire_for_jobs(memory) or P.island_opening(memory))
            or view.army_count >= 8 or not D.home_under_attack(memory)
            or view.threat_strength <= view.army_strength or U.military_in_production_now(view, "land") > 0 then return end
    local share, goal = P.reserve_share(view, memory)
    if not goal or share ~= 1000 then return end
    return choose_defender(view, memory, um, goal, P.reserve_deadline(view, goal))
end

local function relief(view, memory, um)
    -- After a landing, an island can lose its home force with enough
    -- resources for replacements still tied up in an unpaid advance.
    if view.era < ERA.stone or not (U.hire_for_jobs(memory) or P.island_opening(memory)) then return end
    -- A later town can lose its entire guard while saving for the
    -- next age. Only extend the alert for an outmatched home force.
    local saving = view.era >= ERA.bronze and view.era <= ERA.industrial
        and memory.civ and memory.civ.advancing and view.army_count < 24
        and (view.threat_strength or 0) > (view.army_strength or 0) and not G.over_share(720)
    local alarm = (view.era <= ERA.copper or saving) and D.home_under_attack(memory)
    if view.era == ERA.stone and not (memory.spears and alarm) then return end
    -- A lost guard still needs replacements after the attackers leave.
    -- A request for a Slinger cannot use the surviving Barracks.
    if memory.spears and view.era == ERA.copper and view.army_count and view.army_count < 6
            and U.workers(view, memory) >= RECOVERY then
        local share, goal = P.reserve_share(view, memory)
        if share == 1000 and goal then
            local due = P.reserve_deadline(view, goal)
            if due >= 180 and view.army_count + U.military_in_production_now(view, "land") < 6 then
                if fund_defender(view, memory, um, goal, "guard", {deadline=due}) then return true end
                if choose_defender(view, memory, um, goal, due, true) then return true end
            end
        end
    end
    if not memory.civ or not alarm and not memory.civ.advancing or U.workers(view, memory) < RECOVERY then
        return P.alternate_defender(view, memory, um)
    end
    if view.army_count >= (alarm and 24 or 8) or view.threat_strength <= view.army_strength then return end
    local share, goal = P.reserve_share(view, memory)
    if not goal or share ~= 1000 then return end
    if alarm then
        local field = view.army_count + U.military_in_production_now(view, "land")
        if field >= 24 then return end
        -- Preserve the advance. Try an existing request, then
        -- an affordable alternative, before dipping into the scarce
        -- resource. A front line of six can be gone before another
        -- group leaves training. Count paid troops towards the twelve.
        local deadline = P.reserve_deadline(view, goal)
        if saving and view.deferred then
            print(string.format("classic_lua relief.alarm age=%d army=%d field=%d own=%d threat=%d deadline=%d",
                view.epoch, view.army_count, field, view.army_strength, view.threat_strength, deadline))
        end
        if fund_defender(view, memory, um, goal, "spare", {deadline=deadline}) then return true end
        if choose_defender(view, memory, um, goal, deadline) then return true end
        if field < 12 then
            return fund_defender(view, memory, um, goal, field < 6 and "breach" or "second", {})
        end
        return
    end
    for _, r in ipairs(RES) do
        if (goal[r] or 0) > view.stock[r] + 3 * (view.income[r] or 0) then
            if U.military_in_production_now(view, "land") > 0 then return end
            if fund_defender(view, memory, um, goal, r) then return true end
            break
        end
    end
    return P.alternate_defender(view, memory, um)
end

-- An enemy gun in range of our finished wall or gate justifies
-- keeping counterfire in the normal purchase order.
local function exposed_wall(view)
    local x, y = R.town(view)
    if not x then return false end
    local guns = require("lib.tactics").SIEGE
    local seen = ai.seen{enemy=true, armed=true, type=ai.keys(guns), near={x, y, T.siege_range}}
    for _, id in ipairs(seen) do
        local u = R.unit(id)
        if u and not u.inside and (u.range or 0) >= T.ranged_reach then
            local area = {u.x, u.y, u.range // 100 + 1}
            for _, own in ipairs(ai.units{category="building", built=true, near=area}) do
                local b = R.unit(own)
                if b and (b.type:find("^b_wall_") or b.type:find("^b_gate_")) then return true end
            end
        end
    end
    return false
end

-- A remembered wall or gate can justify one ranged weapon once the
-- army is large enough. Check idle factories after normal hiring and
-- requests. A distant advance can lend a limited share of its income.
local function wall_gun(view, memory, um, room)
    if view.era < ERA.bronze or view.time % 15000 >= 1050 or view.time < (um.gun_next or 0)
        or room < 3 or not U.hire_for_jobs(memory) or view.army_count < 32
        or U.workers(view, memory) < RECOVERY then return end
    if #ai.units{type = C.siege_factory, built = true, limit = 1} == 0 then return end
    local wall
    for _, m in ipairs(ai.memory{buildings = true}) do
        if m.type:find("^b_wall_") or m.type:find("^b_gate_") then wall = m; break end
    end
    if not wall then return end
    local guns = require("lib.tactics").SIEGE
    local best
    for _, class in ipairs(ai.keys(guns)) do
        if #ai.units{type = class, limit = 1} > 0 or U.in_production(view, class) then return end
        local t = U.class_tech(view, class)
        if t and t.producible and not t.obsolete and (not best or t.epoch > best.epoch) then best = t end
    end
    if not best then return end
    local class = best.makes
    local cost = U.cost(class)
    local stock = ai.stock()
    for _, res in ipairs(RES) do
        if (cost[res] or 0) > stock[res] then return end
    end
    local share, goal = P.reserve_share(view, memory)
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
    elseif not P.can_afford(view, memory, cost, 1, class) then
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
    if start_production(view, memory, {class = class}, 1, true, "breach") == 0 then return end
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

-- Fund a waiting battery when its escort is already in the field.
-- Count each surviving escort once, even during an upgrade. Earlier
-- armies may complete the battery in a quiet town. Later armies
-- may borrow from the age reserve only for an unarmed column.
local function waiting_battery(view, memory, guns)
    if view.army_count < 32 or not memory.army or not memory.army.groups then return end
    local need = view.era >= ERA.renaissance and 12 or 8
    for _, g in ipairs(require("lib.groups").all(memory.army)) do
        if g.role == "army" and g.phase == "wait" and g.mission == 2 and not g.sea and not g.air
                and not g.spaceship and #g.units >= need and g.slots then
            for _, sl in ipairs(g.slots) do
                if sl.asked and guns[sl.c] then
                    local cols = ai.get(g.units, {"id", "player", "type", "inside"})
                    local ready, seen, field = 0, {}, 0
                    for i = 1, #g.units do
                        local id = cols.id[i]
                        if id and not seen[id] and cols.player[i] == memory.me and not cols.inside[i] then
                            if guns[cols.type[i]] then field = field + 1 else ready = ready + 1 end
                            seen[id] = true
                        end
                    end
                    if ready >= need and (field == 0 or (view.era < ERA.renaissance and field < 4
                            and not D.home_under_attack(memory))) then
                        return g, sl.c, ready, field
                    end
                    break
                end
            end
        end
    end
end

-- Let the first two requested engines compete with the age reserve.
-- Two more can equip a formed attack when the first two are in the field.
-- Pay from real stock at an idle factory, never from food. A rejected
-- order must keep its place in the queue and leave the allowance intact.
-- From Renaissance on, only lift the age reserve for an unarmed
-- attack with enough soldiers to march. Home defense keeps priority.
local function start_battery(view, memory, um, room, workers)
    if view.era < ERA.bronze or view.era > ERA.industrial or view.army_count < 12 or room < 3
        or workers < RECOVERY or view.time < (um.prepay_at or 0)
        or not (U.hire_for_jobs(memory) or P.island_opening(memory)) then return end
    local paid = um.prepay_epoch == view.epoch and um.prepaid or 0
    if paid >= 4 then return end
    local late = view.era >= ERA.renaissance
    if late and (paid >= 2 or view.army_count < 32 or view.threat_strength > 0
            or D.home_under_attack(memory)) then return end

    local guns = require("lib.tactics").SIEGE
    local classes, pending = ai.keys(guns)
    for _, name in ipairs(classes) do
        if (um.waiting[name] or 0) > 0 then pending = true; break end
    end
    if not pending then return end
    local have = 0
    for _, name in ipairs(classes) do
        have = have + #ai.units{type = name, limit = 4}
        if have >= 4 or U.in_production(view, name) then return end
    end
    local group, requested, count, field
    if have >= 2 or late then
        group, requested, count, field = waiting_battery(view, memory, guns)
        if not group then return end
    elseif paid >= 2 then return end

    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for i, q in ipairs(list) do
            if guns[q.class] and q.n > 0 and (not requested or requested == q.class) then
                if late then
                    local _, why = P.can_afford(view, memory, U.cost(q.class), 1, q.class)
                    if not why or why:sub(1, 8) ~= "reserve_" then return end
                end
                local t = U.class_tech(view, q.class)
                local live = t and ai.techs{id = t.id}[1]
                if live and live.producible and not live.obsolete and live.affordable
                    and (U.cost(q.class).food or 0) == 0 and start_production(view, memory, q, 1, true, "siege") == 1 then
                    q.n = q.n - 1
                    if q.n == 0 then table.remove(list, i) end
                    um.prepay_at, um.prepay_epoch, um.prepaid = view.time + 40000, view.epoch, paid + 1
                    um.gun_next = view.time + 180000
                    if group then
                        group.gun_collect_until = view.time + 60000
                        print(string.format("classic_lua fort.next id=%d n=%d name=%s have=%d paid=%d in_group=%d",
                            group.id, count, q.class, have, paid + 1, field))
                    end
                    print(string.format("classic_lua fort.prepaid name=%s age=%d paid=%d have=%d army=%d",
                        q.class, view.epoch, paid + 1, have, view.army_count))
                    return true
                end
            end
        end
    end
end

-- During a long Bronze campaign a standing bow or rider can spend
-- every new gold delivery. When food and iron are already covered,
-- let gold reach the next age. Keep training the infantry screen,
-- and reopen support if the defense shrinks or the mines go quiet.
local function save_last_gold(view, memory, field, stock, option, slot)
    if view.era ~= ERA.bronze or (slot ~= 2 and slot ~= 4) or field < 20 or view.army_count < 12
            or not memory.rs or memory.rs.pending ~= view.epoch + 1
            or not memory.civ or not memory.civ.advancing
            or (option.price.gold or 0) <= 0 or (view.income.gold or 0) <= 0 then return false end
    local share, goal = P.reserve_share(view, memory)
    if share ~= 1000 or not goal or stock.food < (goal.food or 0) or stock.iron < (goal.iron or 0)
            or stock.gold - option.price.gold >= (goal.gold or 0) then return false end
    print(string.format("classic_lua refill.bank name=%s age=%d field=%d army=%d gold=%d need=%d income=%d",
        option.name, view.era, field, view.army_count, stock.gold, goal.gold, view.income.gold))
    return true
end

-- A healthy army can wait for the next line if replacing an outgoing
-- class would delay a funded advance. Keep training the classes shared
-- with the next named era. The next slot may use different resources.
local function wait_for_upgrade(view, memory, field, stock, option, slot)
    if save_last_gold(view, memory, field, stock, option, slot) then return true end
    local line = lines[view.era + 1]
    if not line or not line[slot] or line[slot] == option.name or field < 24 or not memory.civ or not memory.civ.advancing then return false end
    -- During an alarm a replacement must not hold up an imminent
    -- advance. Need a live screen and no slack beyond the bottleneck.
    local alarm = view.threat_strength > 0 or D.home_under_attack(memory)
    if alarm and (view.era < ERA.bronze or view.army_count < 12) then return false end
    local share, goal = P.reserve_share(view, memory)
    if share ~= 1000 or not goal or not draws_on(stock, option.price, 1, goal, share) then return false end
    -- Earlier orders on this step may have spent part of the snapshot.
    local budget = {stock=stock, income=view.income}
    local eta = P.reserve_deadline(budget, goal)
    if eta > (alarm and 30 or 300) or P.can_refill(budget, goal, option.price, eta, alarm) then return false end
    print(string.format("classic_lua refill.wait name=%s next=%s age=%d field=%d army=%d eta=%d",
        option.name, line[slot], view.era, field, view.army_count, eta))
    return true
end

-- A full army can still lack the two guns needed for a breach. Count
-- previous generations and paid queues. Keep the income test and the
-- age reserve, and wait for the current gun to finish before the next.
local function breach_pair(view, memory, gun, um)
    if not gun or gun.goal == 0 or gun.have >= 2 or U.in_production(view, gun.name) then return false end
    gun.goal, gun.have = math.min(2, gun.goal), 0
    for _, name in ipairs(ai.keys(require("lib.tactics").SIEGE)) do
        gun.have = gun.have + #ai.units{type = name, limit = 2} + U.production(view, name)
        if gun.have >= gun.goal then return false end
    end
    local ok, why = P.can_afford(view, memory, gun.price, 1, gun.name)
    -- Repeated smaller purchases can empty the same mine's proceeds
    -- before there is enough for one gun. Protect only the missing
    -- metal until the next review. Keep the normal reserve for ages.
    if not ok and gun.have < 1 and view.era >= ERA.middle and (why == "iron" or why == "gold")
            and view.stock.wood >= (gun.price.wood or 0)
            and view.stock[why] + (view.income[why] or 0) >= gun.price[why]
            and not D.home_under_attack(memory) then
        for _, site in ipairs(U.producers(view, gun.name, true)) do
            if site.queue == 0 then
                um.first_gun = {name=gun.name, metal=why, epoch=view.epoch}
                break
            end
        end
    end
    return ok
end

-- dbfamily spear thrower, gun infantry, swords, human infantry,
-- archers, machine gunners, spears, Vikings and elite guards.
local FOOT_LINE = {[10]=true, [12]=true, [13]=true, [23]=true, [29]=true,
                   [38]=true, [40]=true, [45]=true, [52]=true}

-- Use the whole line across era changes. A previous generation still
-- covers its role, as does a replacement that is already paid for.
function P.replacement_order(soldiers, paid, goals)
    local have, order = {0, 0, 0}, {1, 2, 3}
    if goals[4] then have[4], order[4] = 0, 4 end
    local guns = require("lib.tactics").SIEGE
    local function add(name, count)
        local c = R.class_of(name)
        local rider = T.mounted[c.family] and (c.range or 0) < T.ranged_reach
        local i = goals[4] and c.family == 29 and 4
            or guns[name] and 3 or rider and 2 or FOOT_LINE[c.family] and 1
        if i then have[i] = have[i] + count end
    end
    for _, s in ipairs(soldiers) do add(s.type, s.count) end
    for _, name in ipairs(ai.keys(paid)) do add(name, paid[name]) end
    -- Restore a small infantry screen. Then prefer the least complete
    -- role by fraction of its own affordable target. Break ties by slot.
    table.sort(order, function(i, j)
        if have[1] < 12 and (i == 1 or j == 1) then return i == 1 and j ~= 1 end
        if goals[i] == 0 or goals[j] == 0 then
            if goals[i] ~= goals[j] then return goals[i] > 0 end
        else
            local a, b = have[i] * goals[j], have[j] * goals[i]
            if a ~= b then return a < b end
        end
        return i < j
    end)
    return order, have
end

-- Flaming Arrows has separate recruitment and upgrade orders.
-- Check both variants at each tier before trying an older weapon.
local FOOT_BOWS = {
    "arch06_long_bow", "arch06_long_bow_flaming",
    "arch05_composite_bow", "arch05_composite_bow_flaming",
    "arch03_simple_bowman", "arch03_simple_bowman_flaming",
}

-- Protect the first melee screen in a quiet town. If it is being
-- overrun, the army may never reach eight while replacing losses.
local function standing_bow(view, memory)
    if view.era < ERA.bronze or view.era >= ERA.renaissance then return end
    if view.army_count < 8 and not D.home_under_attack(memory) then return end
    for _, name in ipairs(FOOT_BOWS) do
        local tech = U.class_tech(view, name)
        if tech and tech.producible and not tech.obsolete then
            return name
        end
    end
end

-- A field force is a standing order independent of group deadlines.
-- Allocate six income windows across the whole force, using each
-- resource only once. Allocate the line before supporting units.

local function standing(view, memory, um, room, workers)
    local names = lines[view.era]
    if not names or room < 3 or workers < RECOVERY or not U.hire_for_jobs(memory)
        or view.time < (um.next_standing or 0) then return end
    um.next_standing, um.first_gun = view.time + 5000, nil
    local limit = P.army_limit(view.population_cap, view.era)
    local paid
    if view.army_count >= 12 and view.army_count < limit and view.threat_strength == 0
        and not D.home_under_attack(memory) then paid = {} end
    local field = view.army_count + U.military_in_production_now(view, "land", paid)
    local full = field >= limit
    if full and (view.army_count < 32 or view.threat_strength ~= 0 or not R.known_fortification()) then return end
    local bow = not full and standing_bow(view, memory)
    if bow then names = {names[1], names[2], names[3], bow} end
    local options = {}
    for i, name in ipairs(names) do
        if i == 1 and view.gun_infantry then name = view.gun_infantry end
        local t = U.class_tech(view, name)
        if t and t.producible and not t.obsolete and #U.producers(view, name, true) > 0 then
            options[i] = {name=name, tech=t.id, price=U.cost(name), have=U.count(name)+U.production(view, name), goal=0}
        end
    end
    local goals, total = P.force_targets(limit, view.income, options)
    -- Under eight, try a bow without displacing the original quota
    -- if the range is busy or the purchase cannot be made.
    local ordinary
    if options[4] and view.army_count < 8 then
        local base
        base, ordinary = P.force_targets(limit, view.income, {options[1], options[2], options[3]})
        for i = 1, 3 do goals[i] = base[i] end
    end
    for i=1, #names do
        if options[i] then options[i].goal = goals[i] end
    end
    local order, roles = options[4] and {4, 1, 2, 3} or {1, 2, 3}
    if full then
        if not breach_pair(view, memory, options[3], um) then return end
        order = {3}
    elseif field >= total and (not ordinary or field >= ordinary) then
        return
    elseif paid then
        order, roles = P.replacement_order(view.soldiers, paid, goals)
        for i, n in ipairs(roles) do
            if options[i] then options[i].have = n end
        end
    end
    local stock = ai.stock()
    for _, i in ipairs(order) do
        local o = options[i]
        local quota = i ~= 4 and ordinary or total
        if o and (full or field < quota) and o.have < o.goal and (i ~= 3 or view.army_count >= 12)
            and stock.food - (o.price.food or 0) >= 2 * (U.cost(C.citizen).food or 0) then
            local live = ai.techs{id=o.tech}[1]
            if live and live.producible and not live.obsolete and live.affordable
                and not wait_for_upgrade(view, memory, field, stock, o, i)
                and start_production(view, memory, {class=o.name}, 1, true, "standing") == 1 then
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
                if not found then P.add_costs(memory, U.ledger_cost(o.name), 1) end
                if roles and goals[4] then
                    print(string.format("classic_lua army.balance name=%s foot=%d riders=%d guns=%d bows=%d field=%d want=%d,%d,%d,%d",
                        o.name, roles[1], roles[2], roles[3], roles[4], field, goals[1], goals[2], goals[3], goals[4]))
                elseif roles then
                    print(string.format("classic_lua army.balance name=%s foot=%d riders=%d guns=%d field=%d want=%d,%d,%d",
                        o.name, roles[1], roles[2], roles[3], field, goals[1], goals[2], goals[3]))
                elseif full then
                    print(string.format("classic_lua gun.extra name=%s tech=%d field=%d have=%d want=%d",
                        o.name, o.tech, field, o.have, o.goal))
                end
                print(string.format("classic_lua army.refill name=%s tech=%d age=%d have=%d want=%d army=%d field=%d target=%d cap=%d requested=%d",
                    o.name, o.tech, view.epoch, o.have, o.goal, view.army_count, field, quota, view.population_cap, found and 1 or 0))
                if i == 4 and view.army_count < 8 then
                    print(string.format("classic_lua defense.bow name=%s army=%d field=%d", o.name, view.army_count, field))
                end
                return true
            end
        end
    end
end

-- After a raid the recruiters may have no spare food and thus no
-- active training order. Start replacing a lost trainer before the
-- next cohort is affordable. A foundation already pays this cost.
function P.rebuild_barracks(view, memory, defending)
    if not memory.barracks_lost then return end
    if U.count(C.barracks) > 0 then
        memory.barracks_lost = nil
        return
    end
    if view.era < ERA.stone or not (U.hire_for_jobs(memory) or P.island_opening(memory))
            or not defending and view.army_count >= 8 then return end
    local tech = U.class_tech(view, C.barracks)
    if not tech or not tech.producible or tech.obsolete then return end
    if P.request_building(view, memory, C.barracks, false, true) then
        print(string.format("classic_lua barracks.rebuild army=%d wood=%d", view.army_count, view.stock.wood))
    end
    -- Keep immediate food recovery and the first irrigated plot ahead
    -- of replacement. A food surplus can wait for the next granary.
    if not B.is_queued(memory, C.barracks) or view.irrigation_cost or view.granary_wood then return end
    if view.field_wood and view.stock.food < PRIORITY_CITIZENS * (U.cost(C.citizen).food or 0) then return end
    local cost = U.cost(C.barracks)
    if P.reserve_deadline(view, cost) <= 240 then
        view.field_wood, view.field_class = nil, nil
        view.rebuild_wood = cost.wood
    end
end

-- A soldier request can outlive its barracks. A pagoda can train
-- some of the same units, so check all producers before rebuilding.
local function restore_barracks(view, memory, t)
    local needed = false
    for _, producer in ipairs(t.producers or {}) do
        if U.count(producer) > 0 then return end
        if producer == C.barracks then needed = true end
    end
    if not needed then return end
    local tech = U.class_tech(view, C.barracks)
    if tech and tech.available and not tech.obsolete and tech.epoch <= view.epoch then
        -- The normal queue accounts for existing orders and foundations.
        P.request_building(view, memory, C.barracks, false, false)
    end
end

-- Update: citizens requested while below the target (production enabled, none requested or being made), then the
-- requests of each epoch to the current one while there is room
-- Within a class, preserve dispatch order. Within a priority, preserve
-- the old epoch and insertion order. A blocked line yields to the next
-- useful job, including jobs that spend different resources.
local function purpose_of(q)
    if q.class == C.citizen or q.class == C.female_citizen then return "workers" end
    return q.purpose or "routine"
end

-- Split priority for this step only. Keep a single underlying order,
-- so releasing the mission can never withdraw the routine request.
local function schedule(buckets, q, covered, later)
    local kind, n = purpose_of(q), q.n
    if kind == "routine" and covered then
        for _, earlier in ipairs({"defense", "siege"}) do
            local take = math.min(n, covered[earlier] or 0)
            if take > 0 then
                local jobs = later or buckets[earlier]
                jobs[#jobs+1] = {order=q, n=take, reason=earlier}
                n, covered[earlier] = n - take, covered[earlier] - take
            end
        end
    end
    if n > 0 then
        local jobs = later or buckets[kind]
        jobs[#jobs+1] = {order=q, n=n}
    end
end

-- Aim for a working pair before the departure deadline. Interleave
-- adjacent siege jobs without changing the underlying requests. Each
-- unit still has to pass the usual stock, reserve and room checks.
function P.battery_queue(era, jobs)
    local partner = T.bombard_partner[era]
    if not partner then return jobs end
    for i = 2, #jobs do
        local quick, far = jobs[i-1], jobs[i]
        if quick.order.class == T.BOMBARD then quick, far = far, quick end
        if quick.order.class == partner and far.order.class == T.BOMBARD then
            local ordered = {}
            for j = 1, i-2 do ordered[j] = jobs[j] end
            for j = 1, math.max(quick.n, far.n) do
                if j <= quick.n then ordered[#ordered+1] = {order=quick.order, n=1, reason=quick.reason} end
                if j <= far.n then ordered[#ordered+1] = {order=far.order, n=1, reason=far.reason} end
            end
            for j = i+1, #jobs do ordered[#ordered+1] = jobs[j] end
            return ordered
        end
    end
    return jobs
end

local function payable_units(view, memory, um)
    local guns = view.era >= ERA.bronze and D.home_under_attack(memory) and require("lib.tactics").SIEGE
    local buckets = {workers={}, defense={}, siege={}, raid={}, routine={}, later={}}
    local last
    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for _, q in ipairs(list) do
            local t = U.class_tech(view, q.class)
            if not t or t.obsolete then
                unrequest(memory, um, q, q.n)
                q.n = 0
            elseif q.n > 0 then
                local gun = guns and guns[q.class]
                if gun and last == nil then last = not exposed_wall(view) end
                -- Move only the payment. Keep its requested role and
                -- coverage so a shared order still counts exactly once.
                schedule(buckets, q, view.coverage and view.coverage[q.class], gun and last and buckets.later)
            end
        end
    end
    return buckets
end

local function shortage(view, cost)
    for _, r in ipairs(RES) do
        if (cost[r] or 0) > (view.stock[r] or 0) then return r end
    end
    return "batch"
end

-- The queue may be first in line yet never reach the price of a
-- single gun. Pause competing purchases only while metal is coming in.
function P.battery_iron(view, memory, jobs, room, workers)
    if #jobs == 0 or view.era < ERA.renaissance or view.era > ERA.industrial
        or room < 3 or workers < RECOVERY or view.army_count < 24
        or view.threat_strength > 0 or D.home_under_attack(memory) or not U.hire_for_jobs(memory) then return end
    local guns = require("lib.tactics").SIEGE
    for _, job in ipairs(jobs) do
        local q = job.order
        if q.n > 0 and guns[q.class] then
            local cost = U.cost(q.class)
            local price, stock = cost.iron or 0, view.stock.iron
            local tech = U.class_tech(view, q.class)
            if stock < price and stock + (view.income.iron or 0) >= price
                and view.stock.wood >= (cost.wood or 0) and tech and tech.producible and not tech.obsolete then
                for _, f in ipairs(U.producers(view, q.class, true)) do
                    if f.queue == 0 then return q.class end
                end
            end
        end
    end
end

local function gun_reserve(view, memory, um, jobs, room, workers)
    local name = P.battery_iron(view, memory, jobs, room, workers)
    if name then return name, "iron" end
    local gun = um.first_gun
    if gun and gun.epoch == view.epoch and view.time < um.next_standing and view.threat_strength == 0
            and not D.home_under_attack(memory) and not U.in_production(view, gun.name) then
        return gun.name, gun.metal
    end
end

-- An overdue attack can disable normal recruitment even while dispatch
-- keeps the army home. A gap of twenty includes at least eight real
-- jobs beyond the twelve spare slots. Keep funding defense if overrun.
local function rebuilding_workers(view, memory)
    return memory.rm and memory.rm.init and view.era >= ERA.copper
        and U.hire_for_jobs(memory)
        and (not D.home_under_attack(memory) or view.army_count >= 16)
        and view.stock.food >= 500
        and P.wanted_citizens(view, memory) - U.workers(view, memory) >= 20
end

-- Only spend reserved food on a hire that can start now. Protect the
-- last two minutes of saving. Stock and other rules were checked by
-- can_afford before it returned reserve_food for this single citizen.
local function release_worker_food(view, memory)
    -- A single worker for a vacant job may start when the food will
    -- be back a minute before the slowest payment for the next age.
    if memory.spears and (view.era == ERA.stone or view.era == ERA.copper) and U.hire_for_jobs(memory)
            and memory.civ and memory.civ.advancing
            and (not D.home_under_attack(memory) or view.army_count >= 16)
            and P.wanted_citizens(view, memory) > U.workers(view, memory) + SPARE_CITIZENS then
        local share, goal = P.reserve_share(view, memory)
        if goal and share == 1000 and P.can_refill(view, goal, U.cost(C.citizen), P.reserve_deadline(view, goal)) then
            return true
        end
    end
    if not rebuilding_workers(view, memory) then return false end
    local share, goal = P.reserve_share(view, memory)
    return goal and (goal.food or 0) * share // 1000 > view.stock.food + 2 * (view.income.food or 0)
end

-- Only a pending combat hull with a free producer can borrow the
-- iron. Count paid hulls between purchases, including this step.
function P.sea_cover(view, memory, name, cost)
    if (view.boats or 0) < 8 or view.era < ERA.bronze or view.era > ERA.industrial
            or view.army_count < 12 or not U.hire_for_jobs(memory) then return end
    local c = R.class_of(name)
    if c.domain ~= "sea" or c.category ~= "ship" or (c.attack or 0) < 1 or c.is_transport then return end
    local hulls = #ai.units{category="ship", limit=3}
    if hulls >= 3 or hulls + U.military_in_production_now(view, "sea") >= 3 then return end
    local share, goal = P.reserve_share(view, memory)
    if share ~= 1000 or not goal then return end
    local eta = P.reserve_deadline(view, goal)
    if eta < 180 then return end
    return P.can_refill(view, goal, cost, eta, true)
end

-- An idle trainer can fill an existing request while the slower
-- resource accumulates. Check every cost against the same deadline
-- and include the previous orders in this pass in the field limit.
function P.field_replacement(view, memory, name, cost)
    if view.era < ERA.dark or view.era > ERA.industrial
            or not U.hire_for_jobs(memory) or not view.income then return end
    local limit = P.army_limit(view.population_cap, view.era)
    if view.army_count >= limit then return end
    local c = R.class_of(name)
    if c.domain ~= "land" or c.category ~= "soldier" or (c.attack or 0) < 1 then return end
    local share, goal = P.reserve_share(view, memory)
    if share ~= 1000 or not goal then return end
    local eta = P.reserve_deadline(view, goal)
    if eta < 180 or not P.can_refill(view, goal, cost, eta, true) then return end
    if view.stock.food - (cost.food or 0) < 2 * (U.cost(C.citizen).food or 0) then return end
    if view.army_count + U.military_in_production_now(view, "land") >= limit then return end
    return eta
end

local function fund(view, memory, jobs, room, hiring, gun, metal)
    local civ = memory.civ
    for _, job in ipairs(jobs) do
        if room < 1 and not view.deferred then break end
        local q, why = job.order
        local due = math.min(q.n, job.n)
        -- A promotion can open another training slot within 30 seconds.
        local workers = purpose_of(q) == "workers"
        local hold = workers and civ and civ.garrison and view.time < (civ.garrison_t or 0) + 30000
        if room < 1 then
            why = "cap"
        elseif hold then
            why = "promotion"
        elseif due > 0 and gun and (U.cost(q.class)[metal] or 0) > 0 then
            why = "battery_" .. metal
            if view.deferred then
                print(string.format("classic_lua gun.hold for=%s skip=%s n=%d %s=%d income=%d",
                    gun, q.class, due, metal, view.stock[metal], view.income[metal]))
            end
        elseif due > 0 then
            if view.era >= ERA.copper and U.hire_for_jobs(memory) then
                restore_barracks(view, memory, U.class_tech(view, q.class))
            end
            local cost = U.cost(q.class)
            local count, released, replacement = math.min(due, room), false
            if not P.can_afford(view, memory, cost, count, q.class) then
                local keep_food = not workers and hiring and 2 * U.workers(view, memory) < view.population
                count = 0
                if keep_food then
                    why = "hiring"
                else
                    local ok, reason = P.can_afford(view, memory, cost, 1, q.class)
                    if ok then
                        count = 1
                    elseif workers and reason == "reserve_food" and release_worker_food(view, memory) then
                        count, released = 1, true
                    elseif reason == "reserve_iron" and P.sea_cover(view, memory, q.class, cost) then
                        count, released = 1, true
                    elseif (reason == "reserve_iron" or reason == "reserve_gold") and not workers then
                        replacement = P.field_replacement(view, memory, q.class, cost)
                        if replacement then count, released = 1, true else why = reason end
                    else
                        why = reason or "policy"
                    end
                end
            end
            if count > 0 then
                local made = start_production(view, memory, q, count, released, job.reason)
                if replacement and made > 0 then
                    print(string.format("classic_lua reserve.paid age=%d army=%d class=%s eta=%d",
                        view.era, view.army_count, q.class, replacement))
                elseif released and made > 0 and not workers then
                    print(string.format("classic_lua navy.paid class=%s army=%d boats=%d iron=%d income=%d", q.class,
                        view.army_count, view.boats, view.stock.iron, view.income.iron or 0))
                elseif released and made > 0 then
                    print(string.format("classic_lua labor.refill paid=%d army=%d income=%d",
                        made, view.army_count, view.income.food or 0))
                end
                q.n, room, due = q.n - made, room - made, due - made
                if due > 0 and view.deferred then
                    why = room < 1 and "cap" or made < count and "producer" or shortage(view, cost)
                end
            end
        end
        if view.deferred and why and due > 0 then
            view.deferred[q] = {why=why, n=due, previous=view.deferred[q]}
        end
    end
    return room
end

-- A ship can train while the last occupied slot is still in use.
-- Let one new maintenance request enter the defense queue. Paid
-- hulls already count, even when launch must wait for population.
-- Use the normal stock, producer, reserve and receipt checks.
local function queue_fleet(view, memory, jobs, fleet, hiring)
    if view.population_cap <= 0 then return end
    for _, job in ipairs(jobs) do
        local q = job.order
        local n = math.min(fleet[q.class] or 0, q.n, job.n)
        if n > 0 and U.production(view, q.class) == 0 then
            local tech = U.class_tech(view, q.class)
            if tech and tech.producible then
                local left = fund(view, memory, {job}, n, hiring)
                if left < n then
                    print(string.format("classic_lua fleet.paid class=%s n=%d", q.class, n - left))
                    return
                end
            end
        end
    end
end

-- Sample the balance and usable sites just before this pass pays
-- for workers. The stock at the end of the step also reflects all
-- the military and building purchases that followed it.
local function hiring_sample(view, memory, room)
    if not view.deferred or view.time % 60000 >= 1000 or view.era < ERA.copper or not U.hire_for_jobs(memory) then
        return
    end
    local sites = U.producers(view, C.citizen, true)
    local free = 0
    for _, u in ipairs(sites) do if u.queue == 0 then free = free + 1 end end
    return {sites=#sites, free=free, food=view.stock.food, room=room}
end

local function report_hiring(view, memory, sample, jobs, training, pending, room, enabled)
    local why, due = "none", 0
    for _, job in ipairs(jobs) do
        due = due + job.n
        local held = view.deferred[job.order]
        if held and why == "none" then why = held.why end
    end
    print(string.format("classic_lua labor.train sites=%d free=%d food=%d price=%d room=%d enabled=%d"
        .. " training=%d pending=%d due=%d paid=%d alert=%d why=%s", sample.sites, sample.free,
        sample.food, U.cost(C.citizen).food or 0, sample.room, enabled and 1 or 0, training, pending,
        due, sample.room - room, D.home_under_attack(memory) and 1 or 0, why))
end

-- At a working fishery the first armed ship can itself be the
-- defense. Check ships in sight, on the boats' own water, that
-- could actually hit a boat. Do not react to a distant sighting.
function P.fishery_attacker()
    if not ai.seen then return end
    for _, id in ipairs(ai.seen{enemy=true, armed=true, category="ship", limit=12}) do
        local ship = ai.unit(id)
        if ship then
            local boats = ai.units{category="boat", near={ship.x, ship.y, 12}, limit=4}
            for _, uid in ipairs(boats) do
                local boat = ai.unit(uid)
                if boat and ai.can_hurt(ship.type, boat.type) then
                    local a, b = ai.tile(ship.x, ship.y), ai.tile(boat.x, boat.y)
                    if a and b and a.sea and a.sea > 0 and b.sea == a.sea then return id end
                end
            end
        end
    end
end

do
-- An immediate purchase can fill a queued request or create a new
-- one. Training debits the waiting count. Record the listed cost
-- only when the request had not already put it in the ledger.
local function pay_priority_unit(view, memory, name, tech, purpose)
    local order
    for _, q in ipairs(U.state(memory).req[tech.epoch + 1]) do
        if q.class == name and q.n > 0 then order = q break end
    end
    if start_production(view, memory, order or {class=name}, 1, false, purpose) ~= 1 then return end
    if order then
        order.n = order.n - 1
    else
        P.add_costs(memory, U.ledger_cost(name), 1)
    end
    return true, order ~= nil
end

-- An exploration order can wait behind the army until the fishery
-- is gone. Give one war raft priority after workers and home defense.
-- A partial reserve lives only on this view. Recheck the dock, fleet,
-- alarm and income before protecting the price again.
local function first_raft(view, memory, room)
    local plan = memory.spears
    if view.era ~= ERA.stone or not plan or plan.paid_raft or room < 1
            or (view.boats or 0) < 4 or not U.hire_for_jobs(memory) then return end
    if #ai.units{category="ship", limit=1} > 0 or U.in_production(view, WAR_RAFT) then return end
    local attacker
    if view.army_count < 8 or view.threat_strength > 0 or D.home_under_attack(memory) then
        attacker = P.fishery_attacker()
        if not attacker then return end
    end
    local tech = U.class_tech(view, WAR_RAFT)
    if not tech or not tech.producible or tech.obsolete then return end
    local dock
    for _, producer in ipairs(U.producers(view, WAR_RAFT, true)) do
        if (producer.queue or 0) <= 2 then dock = producer.id break end
    end
    if not dock then return end
    local price = U.cost(WAR_RAFT)
    local ok, why = P.can_afford(view, memory, price, 1, WAR_RAFT)
    if not ok then
        -- A paid advance clears rs.pending while the town is still
        -- working on Copper. Buy a ready ship, but don't tie up
        -- resources for a Stone order that will expire on arrival.
        if attacker and memory.civ and memory.civ.advancing then return end
        if (why == "wood" or why == "iron") and not (memory.rs and memory.rs.pending)
                and P.reserve_deadline(view, price) <= 240 then
            view.coast_price = price
            if not plan.raft_due then
                print(string.format("classic_lua raft.reserve army=%d boats=%d iron=%d wood=%d raider=%d",
                    view.army_count, view.boats, view.stock.iron, view.stock.wood, attacker or 0))
                plan.raft_due = true
            end
        end
        return
    end
    local paid, requested = pay_priority_unit(view, memory, WAR_RAFT, tech, "fishery")
    if paid then
        plan.paid_raft = view.time
        print(string.format("classic_lua raft.train army=%d boats=%d iron=%d wood=%d raider=%d requested=%d",
            view.army_count, view.boats, view.stock.iron, view.stock.wood, attacker or 0, requested and 1 or 0))
        return true
    end
end

-- Pay through the ordinary producer and reserve checks. An aircraft
-- already on the order list fills that request, including its ledger.
local function order_lift(view, memory, name)
    local tech = name and U.class_tech(view, name)
    if not tech or not tech.producible or tech.obsolete then return end
    local price = U.cost(name)
    if U.in_production(view, name) or not P.can_afford(view, memory, price, 1, name) then return end
    if not pay_priority_unit(view, memory, name, tech, "ferry") then return end
    print(string.format("classic_lua ferry.ready class=%s wood=%d gold=%d iron=%d army=%d",
        name, price.wood or 0, price.gold or 0, price.iron or 0, view.army_count))
    return true
end

-- The port can be blocked, out of wood or busy fishing. Check the
-- airport separately. Keep a second pair for a long flight.
local function prepare_flight(view, memory)
    if view.stock.gold < 800 or view.stock.iron < 800
            or #ai.units{type=C.airport,built=true,limit=1} == 0 then return end
    local tree = U.tree(view)
    local function current(list)
        for _, id in ipairs(list) do
            local t = tree.byId[id]
            if t and t.makes and t.producible and not t.obsolete then return t.makes end
        end
    end
    local lift = current({13203,12004})
    local c = lift and ai.class(lift)
    if not c or c.transport_domain ~= "air" then return end
    local fighter = current({15030,14034,13010,12001})
    local cover = fighter and #ai.units{type=fighter}+U.production(view, fighter) or 0
    local planes = #require("lib.navy").transports("air")+U.production(view, lift)
    if view.deferred then
        print(string.format("classic_lua ferry.air craft=%s n=%d cover=%s ready=%d",
            lift,planes,fighter or "-",cover))
    end
    if cover < 2 and order_lift(view, memory, fighter) then return true end
    if planes < 2 and order_lift(view, memory, lift) then return true end
    if cover < 4 and order_lift(view, memory, fighter) then return true end
    local room = D.needs(view).airlift
    if planes < 4 and view.army_count >= 20 or planes < 10 and room and room > 0 then
        return order_lift(view, memory, lift)
    end
end

-- Count a ship in port and its upgrade on the slipway together.
-- Pay for the class the yard can actually train this epoch.
local function warships(view, classes)
    local current, n = nil, 0
    for _, name in ipairs(classes) do
        if ai.class(name) then
            local tech = U.class_tech(view, name)
            if not current and tech and tech.producible and not tech.obsolete then current = name end
            n = n + #ai.units{type=name} + U.production(view, name)
        end
    end
    return current, n
end

local BATTLESHIPS = {
    "s13_leviathon_battleship", "s11_bismarck_battleship", "s10_dreadnought_battleship",
    "s09_royal_battleship", "s08_imperial_battleship", "s07_renaissance_battleship_galleon",
    "s06_middle_ages_battleship_decereme", "s05_byzantine_battleship_septrireme",
    "s04_bronze_battleship_pentakonter", "s03_copper_battleship_galley",
}

-- A field army and a transport make a defended landing plausible.
-- Count ships on order and older hulls before asking for more. A
-- paid range improvement covers the whole class and uses no berth.
local function shore_battery(view, memory)
    if (view.army_count or 0) < 12 or view.era < ERA.copper or D.home_under_attack(memory)
            or G.over_share(850) or #require("lib.navy").transports("sea") == 0 then return end
    local name, n = warships(view, BATTLESHIPS)
    if not name then return end
    if n >= 3 then
        local id = ai.units{type=name, limit=1}[1]
        local quote = id and ai.improve_cost(name, "range")
        if quote and quote.level >= 1 and quote.level <= quote.max
                and P.can_afford(view, memory, quote, 1, name)
                and issue(view, "ferry", ai.improve, id, RANGE) == "ok" then
            print(string.format("classic_lua salvo.range class=%s level=%d", name, quote.level))
            return
        end
    end
    if n < 4 and order_lift(view, memory, name) then
        print(string.format("classic_lua siege.ship class=%s have=%d", name, n))
        return true
    end
end

function P.prepare_landing(view, memory, room)
    -- On a standard island start an actual shortfall can outrank
    -- routine training. Use the active hull, consume its existing
    -- request and charge the same payment and reserves as any ferry.
    if room >= 2 and memory.t.island and not memory.t.deathmatch
            and (D.needs(view).crossing or 0) > 0 and not D.home_under_attack(memory) then
        return order_lift(view, memory, require("classic_lua.ferry").transport_class(view))
    end
    if room >= 2 and shore_battery(view, memory) then return true end
    if room < 2 or view.era < ERA.atomic_modern or not memory.t.island or not memory.t.deathmatch
            or view.army_count < 12 or D.home_under_attack(memory) then return end
    local hull = require("classic_lua.ferry").transport_class(view)
    if hull and view.stock.wood >= 1000 then
        local n = #require("lib.navy").transports("sea") + U.production(view, hull)
        local guns, have = warships(view, require("classic_lua.lift").cruisers)
        if n < 2 and n <= have and order_lift(view, memory, hull) then return true end
        if have < 2 and order_lift(view, memory, guns) then return true end
    end
    if prepare_flight(view, memory) then return true end
    if view.stock.gold >= 1500 and view.stock.iron >= 1500 then
        local sub, have = warships(view, require("classic_lua.lift").batteries)
        if have < 2 then return order_lift(view, memory, sub) end
    end
end

function P.train_units(view, memory)
    local um = U.state(memory)
    local inprod = in_production_count()
    local room = view.population_cap - inprod - view.population
    -- A ten-citizen request may outlive the jobs that prompted it.
    -- Remove only unpaid requests. Paid training always finishes.
    local pending = um.waiting[C.citizen] or 0
    local paid = U.production(view, C.citizen) + U.production(view, C.female_citizen)
    if pending > 0 and (U.hire_for_jobs(memory) or island_jobs(view, memory)) then
        local openings = P.shortfall(P.wanted_citizens(view, memory), U.workers(view, memory), paid, 0)
        if pending > openings then
            local cut = P.cancel_units(memory, C.citizen, pending - openings)
            print(string.format("classic_lua labor.trim pending=%d paid=%d cut=%d", pending, paid, cut))
        end
    end
    local requested = U.is_requested(memory, C.citizen) or U.is_requested(memory, C.female_citizen)
    if room > 0 and not requested and paid == 0 and (um.enabled or rebuilding_workers(view, memory)) then
        local missing = P.wanted_citizens(view, memory) - U.workers(view, memory)
        if missing > 0 then
            if um.enabled then
                missing = math.min(missing, memory.t.island and 5 or 10)
            else
                print(string.format("classic_lua labor.priority gap=%d army=%d", missing, view.army_count))
                missing = 1
            end
            P.request_unit(view, memory, C.citizen, missing)
            requested = true
        end
    end
    local workers = U.workers(view, memory)
    if P.prepare_landing(view, memory, room) then room = room - 1 end
    local jobs = payable_units(view, memory, um)
    if view.era == ERA.space and memory.t.space then
        view.hull_price = fleet_budget(view, memory, um.waiting, room)
    end
    local sample = hiring_sample(view, memory, room)
    room = fund(view, memory, jobs.workers, room, requested)
    if sample then
        report_hiring(view, memory, sample, jobs.workers, paid, pending, room, um.enabled)
    end
    room = fund(view, memory, jobs.defense, room, requested)
    if first_raft(view, memory, room) then room = room - 1 end
    local fleet = view.needs and view.needs.fleet_slots
    if fleet and room < 1 and not (view.receipts and view.receipts.retire) then
        queue_fleet(view, memory, jobs.defense, fleet, requested)
    end
    if standing(view, memory, um, room, workers) then room = room - 1 end
    if #jobs.later == 0 and start_battery(view, memory, um, room, workers) then room = room - 1 end
    room = fund(view, memory, P.battery_queue(view.era, jobs.siege), room, requested)
    local gun, metal = gun_reserve(view, memory, um, jobs.siege, room, workers)
    room = fund(view, memory, jobs.routine, room, requested, gun, metal)
    room = fund(view, memory, jobs.raid, room, requested, gun, metal)
    if #jobs.later > 0 then
        if start_battery(view, memory, um, room, workers) then room = room - 1 end
        room = fund(view, memory, P.battery_queue(view.era, jobs.later), room, requested)
    end
    for e = 1, view.epoch + 1 do
        local list = um.req[e]
        for i = #list, 1, -1 do
            if list[i].n == 0 then table.remove(list, i) end
        end
    end
    if room > 0 and relief(view, memory, um) then
        room = room - 1
    end
    wall_gun(view, memory, um, room)
end
end

-- Matching open orders to dispatch
----------------------------------------------------------------------------------

-- Keep a small mounted counter chosen for this enemy. A vacant
-- favorite or a rider from an obsolete line still becomes infantry.
local function line_slot(view, name, counter, kept)
    if not replace_line(view, name) then return name, kept end
    if counter and kept < 4 and name == lines[view.era][2] then
        local tech = U.class_tech(view, name)
        if tech and tech.producible and not tech.obsolete then return name, kept + 1 end
    end
    return view.gun_infantry, kept
end

-- Use any veterans who filled the formation before this pass. Change
-- only open slots and unpaid routine orders. The ordinary reconciliation
-- below reprices each mission and credits any paid gun infantry.
local function modernize(view, memory, groups, um)
    local changed, released = 0, 0
    for _, g in ipairs(groups) do
        local kept = 0
        for _, slot in ipairs(g.slots or {}) do
            local name = slot.c
            slot.c, kept = line_slot(view, name, g.mission == 2 and slot.counter, kept)
            if name ~= slot.c then
                slot.counter = nil
                changed = changed + 1
            end
        end
        if kept > 0 and not g.counter_picks then
            g.counter_picks = kept
            print(string.format("classic_lua counter.pick id=%d name=%s n=%d", g.id, lines[view.era][2], kept))
        end
    end
    for _, list in ipairs(um.req) do
        for i = #list, 1, -1 do
            local q = list[i]
            if not q.purpose and replace_line(view, q.class) then
                unrequest(memory, um, q, q.n)
                released = released + q.n
                table.remove(list, i)
            end
        end
    end
    if changed + released > 0 then
        print(string.format("classic_lua army.modernize name=%s slots=%d released=%d",
            view.gun_infantry, changed, released))
    end
end

-- The engine owns accepted training. Reconcile only the unpaid orders
-- tagged with a purpose. An expired attack cannot cancel a scout or a
-- defensive request for the same class.
function P.reconcile(view, memory, groups, siege, defending)
    local um = U.state(memory)
    if view.gun_infantry then modernize(view, memory, groups, um) end
    -- Renew the formation's request before subtracting its paid units
    -- and repricing its unpaid orders. Leave the mission intact.
    local renewed
    for _, g in ipairs(groups) do
        -- Never cancel a paid order or remove a soldier. Drop only open
        -- positions that are past their last age with no conversion.
        local expired
        local kept = 0
        for i, slot in ipairs(g.slots or {}) do
            local name = U.successor(slot.c)
            if name then
                renewed = renewed or {}
                renewed[slot.c] = (renewed[slot.c] or 0) + 1
                slot.c = name
            end
            if not name and U.expired_slot(view, slot.c) then
                expired = expired or {}
                expired[slot.c] = (expired[slot.c] or 0) + 1
            else
                kept = kept + 1
                if kept ~= i then g.slots[kept] = slot end
            end
        end
        if expired then
            for i = kept + 1, #g.slots do g.slots[i] = nil end
            for _, old in ipairs(ai.keys(expired)) do
                print(string.format("classic_lua recruit.expired group=%d name=%s removed=%d left=%d have=%d",
                    g.id or 0, old, expired[old], kept, g.units and #g.units or 0))
            end
        end
    end
    if renewed then
        for _, old in ipairs(ai.keys(renewed)) do
            print(string.format("classic_lua recruit.renew from=%s to=%s slots=%d",
                old, U.successor(old), renewed[old]))
        end
    end
    local wanted, paused = P.requests(groups, siege, defending)
    view.paused = paused
    local ordinary, pending, paid = {}, {}, {}
    view.coverage = {}
    for _, kind in ipairs(REQUEST_ORDER) do pending[kind] = {} end
    for _, list in ipairs(um.req) do
        for _, q in ipairs(list) do
            local row = pending[q.purpose] or ordinary
            row[q.class] = (row[q.class] or 0) + q.n
        end
    end
    for _, kind in ipairs(REQUEST_ORDER) do
        local counts = wanted[kind]
        for _, name in ipairs(ai.keys(pending[kind])) do counts[name] = counts[name] or 0 end
        for _, name in ipairs(ai.keys(counts)) do
            local need = counts[name]
            local available = ordinary[name] or 0
            local missing, shared, left = P.allocate(need, paid[name] or U.production(view, name), available)
            paid[name], ordinary[name] = left, available - shared
            if shared > 0 and kind ~= "raid" then
                -- The routine queue already precedes the raid queue.
                local covered = view.coverage[name] or {}
                covered[kind] = shared
                view.coverage[name] = covered
            end
            local old = pending[kind][name] or 0
            if old > missing then
                P.cancel_units(memory, name, old - missing, kind)
            elseif missing > old then
                P.request_unit(view, memory, name, missing - old, kind)
            end
        end
    end
    for _, g in ipairs(groups) do
        for _, slot in ipairs(g.slots or {}) do
            local active = not defending or purpose(g, slot.c, siege) == "defense"
            if active and not slot.asked then slot.asked_t = view.time end
            slot.asked = active
        end
    end
    return wanted
end

-- Older saves combined every purpose in one row per class. Before
-- dispatch can release a slot, return its unpaid portion to the planner
-- once. Reconcile will recreate only the slots that still need funding.
function P.adopt_requests(view, memory)
    local um = U.state(memory)
    if um.purposes then return end
    um.purposes = true
    if not memory.army then return end
    local old = {}
    for _, g in ipairs(G.all(memory.army)) do
        for _, slot in ipairs(g.slots or {}) do
            if slot.asked then old[slot.c] = (old[slot.c] or 0) + 1 end
        end
    end
    for _, name in ipairs(ai.keys(old)) do
        local unpaid = math.max(0, old[name] - U.production(view, name))
        P.cancel_units(memory, name, math.min(unpaid, um.waiting[name] or 0))
    end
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

function P.choose_favorites(view, memory)
    local ARMY = require("classic_lua.army")
    local cp = memory.cp
    cp.favorite_land = choose_favorite(view, "land", ARMY.favorite_land_ok) or cp.favorite_land
    cp.favorite_sea = choose_favorite(view, "sea", ARMY.favorite_sea_ok) or cp.favorite_sea
    cp.favorite_space = choose_favorite(view, "space", ARMY.favorite_space_ok) or cp.favorite_space
end

-- Compare the time to fund one batch of ordinary reinforcements
-- and the next age. A scarce resource can be spent when another
-- mine or the food supply is still the obstacle to advancing.
local function funding_time(view, goal, price)
    local seconds = 0
    for _, r in ipairs(RES) do
        local gap = (goal[r] or 0) + 4 * (price[r] or 0) - view.stock[r]
        if gap > 0 then
            local rate = view.income[r] or 0
            if rate <= 0 then return math.maxinteger end
            seconds = math.max(seconds, (60 * gap + rate - 1) // rate)
        end
    end
    return seconds
end

local function compare_line(view, memory, current)
    if not memory.spears or view.era < ERA.bronze or view.era > ERA.middle
            or not U.hire_for_jobs(memory) or view.time % 10000 >= 1000
            or view.epoch >= memory.t.epoch_end or T.cheat(memory, "epochs") then return end
    local old = U.cost(current)
    if (old.gold or 0) <= 0 then return end
    local line = lines[view.era][1]
    local tech = U.class_tech(view, line)
    if not tech or not tech.producible or tech.obsolete then return end
    local cost, s = U.cost(line), view.stock
    if (cost.iron or 0) <= 0 or (cost.gold or 0) > 0
            or s.food < 4 * (cost.food or 0) or s.iron < 4 * cost.iron then return end
    local e = ai.epoch(view.epoch + 1)
    if not e or not e.cost then return end
    local now, alternative = funding_time(view, e.cost, old), funding_time(view, e.cost, cost)
    if now - alternative < 15 or #U.producers(view, line, true) == 0 then return end
    print(string.format("classic_lua army.substitute from=%s to=%s gold=%d iron=%d food=%d old=%d new=%d",
        current, line, s.gold, s.iron, s.food, now, alternative))
    return line
end

-- A fortified attack can still be asking for the old favorite when
-- the funding forecast changes. Keep counters, the battery and any
-- paid units. Reconciliation prices the remaining positions this step.
function P.reprice_escorts(view, memory, previous, name)
    local a = memory.army
    if not a or a.was_attacked or D.home_under_attack(memory) then return end
    for _, g in ipairs(G.all(a)) do
        if g.breach and g.minimum and #g.units < g.minimum and g.phase == "wait"
                and g.state ~= "fighting" and g.mission == 2 and g.march_size
                and not g.sea and not g.air then
            local paid, changed = U.production(view, previous), 0
            for _, slot in ipairs(g.slots or {}) do
                if slot.line and slot.c == previous and not slot.counter then
                    if paid > 0 then
                        paid = paid - 1
                    else
                        slot.c = name
                        changed = changed + 1
                    end
                end
            end
            if changed > 0 then
                print(string.format("classic_lua column.reprice id=%d from=%s to=%s open=%d",
                    g.id, previous, name, changed))
            end
        end
    end
end

function P.prefer_line(view, memory)
    if memory.cp then
        for _, key in ipairs({"favorite_land", "favorite_sea", "favorite_space"}) do
            local previous = memory.cp[key]
            local name = U.successor(previous)
            if name then
                memory.cp[key] = name
                print(string.format("classic_lua army.favorite from=%s to=%s", previous, name))
            end
        end
    end
    view.gun_infantry = P.gun_infantry(view)
    if view.gun_infantry and memory.cp then
        local previous = memory.cp.favorite_land
        if previous ~= view.gun_infantry then
            memory.cp.favorite_land = view.gun_infantry
            print(string.format("classic_lua army.favorite from=%s to=%s", previous or "-", view.gun_infantry))
        end
        return
    end
    -- Keep the normal land draw. If it chose a field weapon, try
    -- a trainable escort before the standing army and attack groups
    -- can put the whole order on one siege factory. Explicit requests
    -- for field weapons and the separate siege slots are unchanged.
    local favorite = memory.cp and memory.cp.favorite_land
    local alternative = favorite and compare_line(view, memory, favorite)
    if alternative then
        memory.cp.favorite_land = alternative
        P.reprice_escorts(view, memory, favorite, alternative)
        return
    end
    local field_weapon = 0x0a
    if favorite and view.era >= ERA.bronze and view.era <= ERA.industrial
            and R.class_of(favorite).ai_kind == field_weapon and U.hire_for_jobs(memory) then
        -- Fall back to an available escort if the gun line is locked.
        local preferred = view.era >= ERA.renaissance and lines[view.era][1]
        local line = require("classic_lua.army").escort_class(view, preferred)
        if line and R.class_of(line).ai_kind ~= field_weapon then
            memory.cp.favorite_land = line
            print(string.format("classic_lua army.favorite from=%s to=%s", favorite, line))
        end
    end
end

-- Resource weights for personalities using the original gatherer split.
-- The economy receives the shares and assigns workers to individual sites.
local function army_weights(view, memory)
    local weights = {}
    local p, fav = memory.t.personality, memory.cp.favorite_land
    if not fav or (p.army_floor_k or 0) <= 0 then return weights end
    local target = p.standing_army_k * U.workers(view, memory) // 1000
    local missing = target - U.military(view, memory, false)
    if missing <= 0 then return weights end
    local cost = U.cost(fav)
    local total = sum_cost(cost)
    if total > 0 then
        for _, r in ipairs(RES) do
            weights[r] = p.army_floor_k * missing * (cost[r] or 0) // (target * total)
        end
    end
    return weights
end

-- Granaries use the live upgrade when choosing a foundation (farm_type_in).
-- A player advancing into Space can still depend on manual plots.
local ROBOTIC_FARM_UPGRADE = 15036

function P.forecast(view, memory)
    if view.era >= ERA.space then
        local upgrade = ai.techs{id = ROBOTIC_FARM_UPGRADE}[1]
        CIV.state(memory).farm_type = upgrade and upgrade.researched and C.robotic_farm or C.farm
    end
    P.adopt_requests(view, memory)
    local rm, p = R.state(memory), memory.t.personality
    P.spend_income(view, memory)
    -- A waiting guard cannot be funded if the split keeps releasing
    -- the quarry crew. Keep one working crew while its stone is needed.
    if rm.init and view.time >= rm.next_assign and memory.spears and view.era >= ERA.copper
            and view.era <= ERA.bronze and U.hire_for_jobs(memory) then
        local tower = T.guard(view)
        if tower and B.is_queued(memory, tower) and view.stock.stone < (U.cost(tower).stone or 0) then
            view.quarry_floor = T.b(memory, "mining_limit")
        end
    end
    if rm.init and view.time >= rm.next_wanted then
        if p.demand_split then
            view.opening_mines = memory.spears and view.era >= ERA.stone and view.era <= ERA.bronze
                and (U.hire_for_jobs(memory) or P.island_opening(memory))
            view.demand = P.demand(view, memory)
            local next_age = p.claim_needed and ai.epoch(view.epoch + 1)
            if next_age then
                view.opening_food = P.opening_food(view, memory, next_age)
                view.epoch_shortage = {}
                for _, r in ipairs({"stone", "gold", "iron"}) do
                    view.epoch_shortage[r] = (next_age.cost[r] or 0) > view.stock[r]
                end
            end
        else
            view.army_weights = army_weights(view, memory)
        end
    end
    view.support = {}
    for _, name in ipairs({"priest", "emissary"}) do
        local tech = U.class_tech(view, name)
        if tech and tech.producible and tech.affordable and P.can_train_priest(view, name) then
            view.support[name] = true
        end
    end
end

-- Demand forecast for work assignments
----------------------------------------------------------------------------------

-- An automated farm has no vacancies. A food shortage needs a build,
-- even when the employment and building-count passes request nothing.
local function granary_budget(view, memory, civ)
    if not R.automatic_fields(memory) or memory.t.deathmatch or R.state(memory).uses_fishing
            or view.stock.food >= PRIORITY_CITIZENS * (U.cost(C.citizen).food or 0)
            or #ai.units{type=C.robotic_farm, built=false, limit=1} > 0
            or #ai.units{type=C.granary, built=false, limit=1} > 0 then
        civ.granary_until = nil
        return
    end
    local tech = U.class_tech(view, C.granary)
    if not tech or not tech.producible then return end
    local wood = U.cost(C.granary).wood or 0
    if wood <= 0 then return end
    -- Save for one granary. Even without an income stop after three
    -- minutes. Once funded allow two ordinary building-count passes.
    local stop = civ.granary_until or view.time + 180000
    if view.stock.wood >= wood then stop = math.min(stop, view.time + 65000) end
    civ.granary_until = stop
    if view.time < stop then return wood end
end

-- EECPRMGetDemand puts the next citizens, army shortage and first two
-- buildings in tier one. Epoch pressure comes next, followed by the
-- remaining units, research and buildings.
function P.demand(view, memory)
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
    local um = U.state(memory)
    -- Keep food production ready for the next batch of replacements.
    -- This affects gatherer demand only. Hiring still requires openings.
    local batch = PRIORITY_CITIZENS
    if not U.hire_for_jobs(memory) then
        batch = math.min(batch, P.wanted_citizens(view, memory) - U.workers(view, memory))
    end
    add(1, U.cost(C.citizen), batch)
    local fav = memory.cp.favorite_land
    if fav ~= nil then
        local target = memory.t.personality.standing_army_k * U.workers(view, memory) // 1000
        local short = target - U.military(view, memory, false)
        if short > 15 then
            short = 15
        end
        add(1, U.cost(fav), short)
    end
    for e = 1, #um.req do
        for _, q in ipairs(um.req[e]) do
            if q.class ~= C.citizen then
                add(3, U.cost(q.class), q.n)
            end
        end
    end
    local bm = B.state(memory)
    for e = 1, #bm.q do
        for k, q in ipairs(bm.q[e]) do
            add(k <= 2 and 1 or 3, U.cost(q.class), 1)
        end
    end
    local rs = memory.rs
    if rs ~= nil then
        local tree = U.tree(view)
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
    local share, reserved = P.reserve_share(view, memory)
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
function P.can_wait_for_fields(view, memory)
    local farm = memory.civ and memory.civ.farm_type or C.farm
    -- A working robotic plot never has a gatherer.
    if farm == C.robotic_farm then return false, " automatic=1" end
    local empty = 0
    for _, id in ipairs(ai.units{type = farm, built = true}) do
        if R.gatherers(id) == 0 then
            empty = empty + 1
            if empty >= 8 then
                local tiers = view.demand or P.demand(view, memory)
                local batch = PRIORITY_CITIZENS * (U.cost(C.citizen).food or 0)
                local need = math.max(batch, tiers[1].food) + tiers[2].food
                return view.stock.food >= need, string.format(" food=%d need=%d orders=%d batch=%d advance=%d",
                    view.stock.food, need, tiers[1].food, batch, tiers[2].food)
            end
        end
    end
    return false, string.format(" empty=%d", empty)
end

-- Food and mine sites
----------------------------------------------------------------------------------

-- ---------------------------------------------------------------------------------------------------------------
-- the boats (EECPRMRequestBoats / RequestFishingBoats)

local function request_boats(view, memory)
    local wanted = E.coast_boats_wanted(view, memory)
    local boat = T.boat(view)
    if wanted == 0 then
        -- RequestFishingBoats(1): unless one exists or is requested
        if view.boats == 0 and not U.is_requested(memory, boat) and not U.in_production(view, boat) then
            P.request_unit(view, memory, boat, 1)
        end
        return
    end
    local built = #ai.units{type = C.dock, built = true}
    if built == 0 then
        P.request_building(view, memory, C.dock, false, true)
        return
    end
    -- (EECPRMRequestBoats' count: the boats it has, requested or being made; fixed in the C++ too, AI_RESEARCH 8.56)
    local um = U.state(memory)
    if (um.waiting[boat] or 0) == 0 and not U.in_production(view, boat) and view.boats < wanted then
        P.request_unit(view, memory, boat, 1)
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- the forage patches' rules (economy.forage_patches): the patch settlements, the site towers, the centres claimed

local SETTLE_MS, GUARD_MS = 20000, 30000

-- EECPRMSettlePatches: a settlement by the forage patch (and the worked mines) of an active centre in the claim range
-- with no drop site within 3 tiles, nearest the town first, one every 20 s
local function settle_patches(view, memory)
    local rm = R.state(memory)
    if not rm.settle_enabled then
        return
    end
    local storage, t = U.drop_class(view)
    if t == nil or not t.producible then
        return
    end
    if rm.settle_last ~= nil and view.time - rm.settle_last < SETTLE_MS then
        return
    end
    if B.is_queued(memory, storage) or U.has_unfinished(storage) then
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
                    and R.in_claim(view, memory, u.x, u.y) and not E.patch_served(memory, u, r == "food", tx, ty)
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
    local x, y = E.drop_site(view, memory, storage, best, 5)
    if x == nil then
        R.claim_expand(view, memory)
        return
    end
    rm.settle_last = view.time
    P.request_building(view, memory, storage, false, false, x, y)
end

-- EECPRMGuardSites: a tower for each worked site of an active centre in the claim range with none within 8 tiles, one
-- every 30 s
local function guard_sites(view, memory)
    local rm = R.state(memory)
    if rm.guard_last ~= nil and view.time - rm.guard_last < GUARD_MS then
        return
    end
    local tower = T.guard(view)
    local t = U.class_tech(view, tower)
    if t == nil or not t.producible or B.is_queued(memory, tower) or U.has_unfinished(tower) then
        return
    end
    for _, c in ipairs(rm.centres) do
        if c.active then
            for _, r in ipairs(RES) do
                local u = R.find_resource_unit(c, r)
                if u ~= nil and R.gatherers(u.id) > 0 and R.in_claim(view, memory, u.x, u.y)
                    and not B.tower_near(view, u.x, u.y, 64) then
                    rm.guard_last = view.time
                    local req = P.request_building(view, memory, tower, false, true)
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
local function close_metal(view, memory, storage, res, first_food, kind)
    if not res or res.kind ~= kind or R.gatherers(res.id) < 3 then return false end
    if first_food and view.stock.wood < 400 + (U.cost(storage).wood or 0) then return false end
    local worked = memory.spears and view.era >= ERA.stone and U.hire_for_jobs(memory)
        and R.gatherers(res.id) >= 5 and memory.town_x and memory.town_x >= 0
        and R.d2(memory.town_x, memory.town_y, res.x, res.y) <= D.MINE_RADIUS^2
    -- A full gold crew can justify a closer store inside the usual
    -- spacing limit. Leave a store that already serves this patch alone.
    if kind == "gold" and (not worked or R.drop_near(res.x, res.y, 3)) then return false end
    return (worked or R.in_claim(view, memory, res.x, res.y)) and not R.enemy_near(res.x, res.y)
        and not R.danger_at(memory, res.x, res.y)
        and not B.is_queued(memory, storage) and not U.has_unfinished(storage)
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
    local storage, t = U.drop_class(view)
    if t == nil or not t.producible or not P.can_afford(view, memory, U.cost(storage), 1, storage) then
        return
    end
    local r = T.b(memory, 'drop_off_distance')
    local ids = ai.units{category = 'citizen', held = 'lua'}
    if #ids == 0 then
        return
    end
    local cols = ai.get(ids, {'gathers', 'target'})
    local first_food = memory.spears and view.era == ERA.prehistoric
    local check_target = B.patch_drop(memory, storage)
    local tried = {}   -- (a resource tested once a call: its gatherers share the answer; the late game's 120 gatherers
                       -- tested each blew the step's budget)
    for k = 1, #ids do
        local kind, target = cols.gathers[k], cols.target[k]
        if kind ~= nil and target ~= nil and (not first_food or kind == "food" or kind == "iron")
                and rm.settle_for[kind] == nil and not tried[target] then
            tried[target] = true
            local res = R.unit(target)
            local c = res ~= nil and R.class_of(res.type) or nil
            local close = (kind == "iron" or kind == "gold")
                and close_metal(view, memory, storage, res, first_food, kind)
            if res ~= nil and (not check_target or res.kind == kind)
                    and c.family ~= 0x11 and res.type ~= C.farm and res.type ~= C.robotic_farm
                    and (not first_food or kind == "food" or close)
                    and not R.drop_near(res.x, res.y, close and 2 or r, kind == 'food') then
                local ok = true
                if kind == 'wood' then
                    ok = #ai.resources{kind = 'wood', near = {res.x, res.y, 3}, limit = 5} >= 5
                end
                if ok then
                    local x, y = E.drop_site(view, memory, storage, res, r)
                    if E.storage_fits(storage, res, x, y, r, close, first_food)
                            and B.builder_clear(memory, R.unit(ids[k]), {type=storage, x=x, y=y}) then
                        local code = P.send_crew(view, memory, {ids[k]}, ai.build, storage, x, y)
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
    if view.stock.wood < 2 * (U.cost(C.granary).wood or 0) then return end
    if not R.danger_at(memory, b.x, b.y) and not R.enemy_near(b.x, b.y) then return end
    -- The caller already ruled out a queued Granary. Only bypass the
    -- check for the unfinished building, once for this foundation.
    local request = P.request_building(view, memory, C.granary, true, false)
    if request then
        request.backup_of = b.id
        wait.requested = true
        rm.granary_more_t = view.time
        print(string.format("classic_lua granary.second id=%d age=%d", b.id, view.time - wait.since))
    end
end

local function granary_demand(view, memory, report)
    local rm = R.state(memory)
    local food_short, vacancies, log_demand = report.food_short, report.vacancies, report.log
    local gatherers, tiers, wanted = report.workers, view.demand, rm.wanted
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
        elseif wanted.food < E.gather_capacity(view, memory, "food") then more = "capacity"
        elseif B.is_queued(memory, C.granary) then more = "queued"
        elseif U.has_unfinished(C.granary) then
            more = "building"
            backup_granary(view, memory, rm)
        elseif view.time - (rm.granary_more_t or -60000) < 60000 then more = "cooldown"
        -- Count only foundations the builder assignment below will use.
        -- Four plots under attack at an outpost cannot feed the town.
        elseif #R.farms(memory, false, 4) >= 4 then more = "unfinished"
        else
            more = "request"
            rm.granary_more_t = view.time
            P.request_building(view, memory, C.granary, false, false)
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
    local tech = U.class_tech(view, C.dock)
    if tech == nil or tech.obsolete or not tech.available or view.epoch < tech.epoch then
        return
    end
    if #ai.units{type = C.dock} == 0 then
        if not B.is_queued(memory, C.dock) and #B.water_sites(view, memory) > 0 then
            P.request_building(view, memory, C.dock, false, true)
            print("classic_lua dock.stone queue")
        end
        return
    end
    if #ai.units{type = C.dock, built = true} == 0 or E.fishes(view, memory) then
        return
    end
    local boat = T.boat(view)
    if view.boats == 0 and not U.is_requested(memory, boat) and not U.in_production(view, boat) then
        P.request_unit(view, memory, boat, 1)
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
    if #ai.units{type = C.dock, built = true} == 0 or not E.fishes(view, memory) then
        return
    end
    local boat = T.boat(view)
    local um = U.state(memory)
    local wanted = E.coast_boats_wanted(view, memory)
    if (um.waiting[boat] or 0) == 0 and not U.in_production(view, boat) and view.boats < wanted then
        P.request_unit(view, memory, boat, 1)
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
    if #docks == 0 or #docks >= DOCKS_MAX or B.is_queued(memory, C.dock) then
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
                and not B.stalled_site(view, memory, C.dock, x, y) then
            P.request_building(view, memory, C.dock, true, false, x, y)
            print(string.format("classic_lua dock.fish queue at=%d,%d fish=%d near=%d", x, y, bs, near))
            return
        end
    end
end

local function island_granary(view, memory)
    if R.state(memory).uses_fishing or #ai.units{type = C.granary} > 0 or B.is_queued(memory, C.granary) then
        return
    end
    local farm = memory.civ ~= nil and memory.civ.farm_type or C.farm
    local tech = U.class_tech(view, farm)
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
    P.request_building(view, memory, C.granary, false, true)
    print(string.format("classic_lua granary.island queue bushes=%d", left))
end

-- a dock that has been making a unit for DOCK_STUCK_MS while no unit of that category came out (a fishing boat takes
-- 30 s) cannot let its ships out (a Large Islands dock stood on a shore whose water the new ship could not reach, its
-- boat queued for 50 minutes): it is deleted and its site never used again (build.lua's stalls, forever);
-- dock_check and island_dock build the next
local DOCK_STUCK_MS = 300000

local function stuck_docks(view, memory, first_boat)
    local rm = R.state(memory)
    rm.dock_prod = rm.dock_prod or {}
    local seen = {}
    local tree = U.tree(view)
    for _, id in ipairs(ai.units{type = C.dock, built = true}) do
        local u = R.unit(id)
        local t = u ~= nil and u.producing ~= nil and tree.byId[u.producing] or nil
        if t and t.makes and (not first_boat or t.makes == T.boat(view)) then
            seen[id] = true
            -- (by the class's category: a unit made is upgraded at once to the epoch's class of it)
            local k = ai.class(t.makes)
            local made = #ai.units{category = k ~= nil and k.category or "ship"}
            local p = rm.dock_prod[id]
            -- (at the population cap the engine holds the unit back: no fault of the dock's)
            local full = view.population + 2 >= view.population_cap
            if p == nil or p.item ~= u.producing or made ~= p.made or full then
                rm.dock_prod[id] = {item = u.producing, made = made, t = view.time}
            elseif view.time - p.t >= DOCK_STUCK_MS and issue(view, "abandon", ai.delete, {id}) == "ok" then
                rm.dock_prod[id] = nil
                B.forbid_site(memory, C.dock, u.x, u.y)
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
    if view.era < ERA.stone then return end
    if not require("classic_lua.ferry").water_map(memory) then
        -- A land start can still depend on fish. A dock that never
        -- launches its first boat can strand the town in Stone.
        if view.era ~= ERA.stone or not memory.spears or memory.t.waterless or rm.first_launch then return end
        if view.boats > 0 then
            rm.first_launch, rm.dock_prod = true, nil
        else
            stuck_docks(view, memory, true)
        end
        return
    end
    stuck_docks(view, memory)
    island_boats(view, memory)
    island_dock(view, memory)
    island_granary(view, memory)
end

function P.food_and_mines(view, memory, needs)
    local rm = R.state(memory)
    dock_check(view, memory)
    if memory.spears and view.era == ERA.stone then P.opening_boats(view, memory, E.coast_boats_wanted) end
    island_food(view, memory)
    settlement_for(view, memory)
    if needs.develop then
        settle_patches(view, memory)
        guard_sites(view, memory)
    end
    if needs.employment then granary_demand(view, memory, needs.employment) end
    if view.granary_wood and view.stock.wood >= view.granary_wood and not B.is_queued(memory, C.granary) then
        P.request_building(view, memory, C.granary, false, false)
    end
    if needs.fishing and needs.fishing < 8 and view.time >= rm.next_fish_boat then
        request_boats(view, memory)
        rm.next_fish_boat = view.time + 30000
    end
    for _, job in ipairs(needs.fields or {}) do
        local u, f = R.unit(job.worker), R.unit(job.field)
        if u and f and not f.built and B.builder_clear(memory, u, f)
                and P.send_crew(view, memory, {u.id}, ai.repair, f.id) == "ok" then
            B.used(u.id)
        end
    end
end

-- Buildings and repairs
----------------------------------------------------------------------------------

-- A Temple can wait behind more urgent construction. Check the training
-- queues both when requesting another one and when we reach its order.
function P.temple_needed(memory)
    if memory.t.deathmatch then return true end
    for _, id in ipairs(R.of_type(C.temple)) do
        local u = R.unit(id)
        if not u or not u.built or not u.producing or not u.queued or #u.queued == 0 then
            return false
        end
    end
    return true
end

-- QueueBuilding(class, append, front): in the class's epoch queue (append: always; else once, and not while one is
-- unfinished, at the front or the back), its cost into the needs. The personality's vetoes (the C++ classic's, for
-- the classic engine only): no houses in the Prehistoric with the claim range; before the Copper Age at most
-- early_trainers barracks and archery ranges
function P.request_building(view, memory, class, append, front, x, y)
    local p = memory.t.personality
    if memory.spears and view.era == ERA.prehistoric and P.defer_building(view, memory, class) then
        return
    end
    if class == C.house and p.claim_range and view.era <= ERA.prehistoric then
        return
    end
    local trainers = p.early_trainers or 0
    if trainers > 0 and view.era < ERA.copper and (class == C.barracks or class == C.archery_range) then
        if #ai.units{type = class} >= trainers then
            return
        end
    end
    local bm = B.state(memory)
    local t = U.class_tech(view, class)
    if t == nil then
        return
    end
    local list = bm.q[t.epoch + 1]
    if list == nil then
        return
    end
    local item = {class = class, x = x or 0, y = y or 0}
    if append or x ~= nil then
        list[#list + 1] = item
    else
        for _, q in ipairs(list) do
            if q.class == class then
                return
            end
        end
        if class ~= C.farm and class ~= C.robotic_farm and U.has_unfinished(class) then
            return
        end
        if front then
            table.insert(list, 1, item)
        else
            list[#list + 1] = item
        end
    end
    P.add_costs(memory, U.ledger_cost(class), 1)
    print(string.format("classic_lua build.queue %s e=%d", class, t.epoch))
    return item
end

-- DropObsoleteRequests
function P.drop_buildings(view, memory, epoch)
    local bm = B.state(memory)
    for e = 1, epoch do
        local list = bm.q[e]
        for k = #list, 1, -1 do
            local t = U.class_tech(view, list[k].class)
            if t ~= nil and t.obsolete_epoch < epoch then
                P.remove_costs(memory, U.ledger_cost(list[k].class), 1)
                table.remove(list, k)
            end
        end
    end
end

-- Keep construction helpers local to P.construct. Lua limits the number
-- of simultaneously active locals in the module.
do

-- Allow a Copper outpost to use a single tower price once there
-- are four finished guards. A foundation gives no protection yet.
local function copper_guards(view, tower)
    return view.era == ERA.copper and #ai.units{type=tower, built=true, limit=4} >= 4
end

local function outpost_builder(view, memory, tower, x, y)
    if x and not B.stalled_site(view, memory, tower, x, y) then
        return B.find_builder(memory, x, y, tower)
    end
end

local DROP_WITHOUT_BUILDER = {}
-- A true result retires the request, including requests resolved
-- without a builder. Report a start only for an accepted new build.
local function start_building(view, memory, req, epoch_queue)
    local class = req.class
    if (class:find("^b_wall") ~= nil) then
        return true, "wall"
    end
    local avail = B.available_citizens()
    if #avail == 0 then
        return false
    end
    local x, y, fid, help, post, covered = req.x, req.y, nil, nil, req.mine, 0
    local claim, builder = req.claim
    if req.backup_of then
        local original = R.unit(req.backup_of)
        if original and (original.built or original.hp > 1) then return true, "original_active" end
        x, y = B.find_granary_site(view, memory, true)
    elseif x == 0 and y == 0 then
        local fallback, explore
        if memory.spears and view.era >= ERA.stone and class == T.guard(view) and U.hire_for_jobs(memory) then
            local extra = view.era >= ERA.copper and view.stock and view.stock.stone >= 2 * (U.cost(class).stone or 0)
            explore = not req.guard and view.mine_claim and copper_guards(view, class) and not D.home_under_attack(memory)
            if not req.guard and view.era == ERA.stone then
                local sx, sy, ore = B.forward_post(view, memory, class)
                builder = outpost_builder(view, memory, class, sx, sy)
                if builder then x, y, claim = sx, sy, ore end
            end
            if not builder then x, y, post, covered = B.outpost_site(view, memory, class, extra) end
            -- A gate and an explicit crew request keep priority.
            if covered == 1 then
                fallback = {x, y, post}
                x, y, post, covered = nil, nil, nil, nil
            end
        else
            x = nil
        end
        if not x then x, y = B.crew_tower_site(view, memory, class, req.guard) end
        if not x and not req.guard and class == T.guard(view) then
            x, y = B.exposed_gate(view, memory, class)
            -- A second tower price rarely sits idle during Copper.
            -- Give an otherwise unassigned tower a reachable mine.
            if not x and explore and not G.over_share(780) then
                local sx, sy = B.claim_site(view, memory, class, view.mine_claim)
                builder = outpost_builder(view, memory, class, sx, sy)
                if builder then x, y, claim = sx, sy, view.mine_claim end
            end
        end
        if not x then x, y, fid = B.find_site(view, memory, class) end
        if not x and not req.guard then x, y, help = B.field_tower_site(view, memory, class) end
        if not x and fallback then
            x, y, post, covered = fallback[1], fallback[2], fallback[3], 1
        end
    end
    if x == nil then
        -- An age order can be placed twice on the strength of a
        -- single site. Keep the first foundation and let another
        -- building earn the missing credit. A short search can retry.
        if req.for_advance and req.for_advance == view.epoch + 1 and not R.site_budget_spent() and not G.over_share(780) then
            if req.tried_site then return true, "no_qualifying_plot" end
            req.tried_site = true
        end
        -- New (AI_RESEARCH 8.88): a farm request with no farm foundation left is done. Its foundation was built by
        -- the gatherers (AssignBuilders) before the queue reached it, and the request waited for one forever: the
        -- building counts queue the next granary (whose foundations are the next farms) only while no farm is queued,
        -- so a town stood at its first granary's 3 farms from the Copper Age on (the C++ classic keeps the request)
        if class == C.farm or class == C.robotic_farm then
            return true, "no_plot"
        end
        -- Earlier requests can consume the entire site budget. Give
        -- these one fresh turn. The priority pass has epoch_queue == 0.
        if epoch_queue > 0 and R.site_budget_spent() then
            if class == C.granary and not memory.bm.granary_retry then
                memory.bm.granary_first = epoch_queue
            elseif B.first_factory(view, memory, class) then
                memory.bm.factory_first = epoch_queue
            end
        end
        if req.backup_of then
            -- Retry a search interrupted by the budget. A completed
            -- search with no local site must not expand the claim.
            if R.site_budget_spent() then return false end
            print("classic_lua granary.skip id=" .. req.backup_of .. " reason=no_home_site")
            return true, "no_home_site"
        end
        -- no site: with the claim range a farm, granary or settlement claims more land
        if memory.t.personality.claim_range and (class == C.farm or class == C.granary or class == C.settlement) then
            R.claim_expand(view, memory)
        end
        return false
    end
    if fid == nil and B.stalled_site(view, memory, class, x, y) then
        return false
    end
    local field = fid and R.unit(fid)
    local w = builder or B.find_builder(memory, x, y, class, field)
    -- Keep fixed plots and work on an existing foundation in place.
    if not w and not fid and req.x == 0 and req.y == 0 then
        local sx, sy = B.trainer_fallback(view, memory, class, x, y)
        if sx and not B.stalled_site(view, memory, class, sx, sy) then
            x, y = sx, sy
            w = B.find_builder(memory, x, y, class)
        end
    end
    if w and fid and not B.builder_clear(memory, w, field) then return false end
    if w ~= nil then
        if fid ~= nil then
            if P.send_crew(view, memory, {w.id}, ai.repair, fid) ~= "ok" then return false end
        else
            local ids = help and help > 0 and B.help_tower(view, memory, x, y, w.id, help) or {w.id}
            local code, reason, n, id = P.send_crew(view, memory, ids, ai.build, class, x, y)
            if code ~= "ok" then return false, reason end
            if id and req.for_advance and req.for_advance == view.epoch + 1 then
                local bm = B.state(memory)
                bm.credits = bm.credits or {}
                bm.credits[id] = {class=class, for_advance=req.for_advance, sol_id=req.sol_id}
            end
            if id and class == C.dock then
                B.state(memory).last_dock = {id=id, x=x, y=y}
            elseif class == C.university and view.era == ERA.copper then
                -- The university could spend the granary's wood while
                -- both were queued. Give that plot its usual share of
                -- the timber after the university order succeeds.
                local civ = memory.civ
                if civ and civ.plot == C.granary and B.is_queued(memory, C.granary) then
                    civ.plot_until = view.time + FIELD_BUDGET_MS
                    print(string.format("classic_lua granary.funded fields=%d food=%d wood=%d",
                        civ.plot_count, view.stock.food, view.stock.wood))
                end
            end
            if claim then
                print(string.format("classic_lua tower.claim id=%d mine=%d kind=%s patch=%d,%d site=%d,%d builder=%d",
                    id, claim.id, claim.kind, claim.x, claim.y, x, y, w.id))
            elseif post then
                print(string.format("classic_lua tower.outpost id=%d mine=%d site=%d,%d workers=%d covered=%d",
                    id, post, x, y, R.gatherers(post), covered))
            elseif id and class:find("^b_guard_tower_") then
                print(string.format("classic_lua tower.place id=%d site=%d,%d", id, x, y))
            elseif id and (class == C.barracks or class == C.archery_range or class == C.stable or class == C.siege_factory) then
                print(string.format("classic_lua trainer.site id=%d class=%s at=%d,%d home=%d,%d worker=%d",
                    id, class, x, y, view.town_x or -1, view.town_y or -1, w.id))
            end
            if #ids > 1 then
                for i = 2, #ids do B.used(ids[i]) end
                print(string.format("classic_lua tower.crew id=%d n=%d builders=%s", id, n, table.concat(ids, ",")))
            end
        end
        B.used(w.id)
        print(string.format("classic_lua build.%s %s", fid and "resume" or "start", class))
        return true
    end
    -- no builder: these classes are dropped (the original's list)
    local drop = class == C.temple or class == C.university or class == C.hospital or class == C.house or class == C.farm
        or class == C.robotic_farm or class == C.granary or class == C.priest_tower
        or (class == C.dock and #ai.units{type = C.dock} > 0) or (class == C.navy_yard and #ai.units{type = C.navy_yard} > 0)
        or (class == C.airport and #ai.units{type = C.airport} > 0)
    return drop, "no_builder"
end

-- Between ordinary builder passes, finish one nearby automatic plot
-- at a time. The worker pays for it on arrival. Check the wood before
-- interrupting a job. See docs/Ai/CLASSIC_SPACE_FARMS.md.
local PLOT_CHECK_MS, PLOT_WALK = 30000, 8
local function assign_builders(view, memory, plots)
    local building = {}
    for _, id in ipairs(ai.units{category = "citizen"}) do
        local u = R.unit(id)
        if u ~= nil and u.action == "build" and u.target ~= nil then
            building[u.target] = true
        end
    end
    for _, id in ipairs(plots or ai.units{category = "building", built = false}) do
        local b = R.unit(id)
        if b ~= nil and not b.pending and not building[id] and not R.enemy_near(b.x, b.y) then
            local w = B.find_builder(memory, b.x, b.y, b.type, b)
            if w and (not plots or d2(w.x, w.y, b.x, b.y) <= PLOT_WALK ^ 2) and B.builder_clear(memory, w, b)
                    and P.send_crew(view, memory, {w.id}, ai.repair, id) == "ok" then
                B.used(w.id)
                building[id] = true
                if plots then
                    print(string.format("classic_lua fields.help worker=%d plot=%d walk2=%d",
                        w.id, id, d2(w.x, w.y, b.x, b.y)))
                    return
                end
            end
        end
    end
end

-- A gatherer returning a load can join an unfinished drop site without
-- an AI repair order. Workers standing on the footprint can then draw in
-- more helpers for the rest of the game without setting "stalled".
local function crowded_foundation(b, ids, targets)
    local crew = {}
    for k, worker in ipairs(ids) do
        if targets[k] == b.id then crew[#crew + 1] = worker end
    end
    if #crew < 8 then return false end
    local loc = ai.get(crew, {"action", "x", "y"})
    local near = 0
    for k = 1, #crew do
        if loc.action[k] == "build" and d2(loc.x[k], loc.y[k], b.x, b.y) <= 9 then
            near = near + 1
        end
    end
    return near >= 8, near
end

local function exclude_site(view, bm, b)
    local key = string.format("%s@%d,%d", b.type, b.x, b.y)
    bm.stalls = bm.stalls or {}
    bm.stalls[key] = {n = 2, t = view.time, class = b.type, x = b.x, y = b.y}
end

-- A builder travelling to a site can still be moving to a waypoint.
-- Check reserved trips as well as current repair targets.
local function release_foundation(view, memory, id, ids, targets, done)
    for k, worker in ipairs(ids) do
        local trip = memory.field_trips and memory.field_trips[worker]
        if targets[k] == id or (trip and trip.site == id) then return false end
    end
    if issue(view, "abandon", ai.delete, {id}) ~= "ok" then return false end
    done[id] = true
    R.touch(id)
    return true
end

-- A distant foundation can keep attracting replacements for an entire
-- age. After two losses or recalls at that exact ID, let strategy pick
-- another site. Never tear down work that another builder has reached.
local function retire_unstarted(view, memory, bm, ids, targets, done)
    if not memory.builder_losses then return end
    for _, hit in ipairs(memory.builder_losses) do
        local id = hit.abandon
        if id and not done[id] then
            local b = ai.unit(id)
            if not R.withdrawable(memory, b) then
                hit.abandon = nil
            elseif release_foundation(view, memory, id, ids, targets, done) then
                hit.abandon = nil
                B.withdraw(memory, b)
                exclude_site(view, bm, b)
                print(string.format("classic_lua build.retire id=%d class=%s x=%d y=%d", id, b.type, b.x, b.y))
            end
        end
    end
end

-- Require a full minute with eight builders on site and no progress
-- beyond the initial hit point. Leave normal construction and repairs
-- alone. Canceling the foundation releases the workers' gather goals.
local function check_storage(view, bm, ids, targets, done)
    local waiting
    for _, id in ipairs(ai.units{type = {C.settlement, C.town_center}, built = false}) do
        local b = not done[id] and ai.unit(id)
        if b and not b.pending and not b.built and b.hp == 1 then
            local crowded, near = crowded_foundation(b, ids, targets)
            if crowded then
                local since = bm.blocked and bm.blocked[id] or view.time
                if view.time - since < 60000 then
                    waiting = waiting or {}
                    waiting[id] = since
                elseif issue(view, "abandon", ai.delete, {id}) == "ok" then
                    -- Reuse the existing ten-minute site exclusion. Let
                    -- the economy choose the next drop beside its patch.
                    exclude_site(view, bm, b)
                    print(string.format("classic_lua build.blocked id=%d class=%s x=%d y=%d near=%d ms=%d",
                        id, b.type, b.x, b.y, near, view.time - since))
                end
            end
        end
    end
    bm.blocked = waiting
end

-- Count a failure once when a builder returns to idle at either
-- of the last two shore tiles without adding a hit point. A worker
-- can alternate between two positions and still never reach the site.
local function check_docks(view, memory, bm, ids, targets, done)
    if not bm.docks then return end
    for _, id in ipairs(ai.keys(bm.docks)) do
        local record = bm.docks[id]
        local b, u = ai.unit(id), ai.unit(record.worker)
        if done[id] or not untouched_dock(memory, b) or not u or u.player ~= memory.me
                or u.inside or (u.target and u.target ~= id) then
            bm.docks[id] = nil
        elseif u.action == "idle" and not u.target then
            if record.sent and view.time > record.sent then
                local returned = u.x == record.x and u.y == record.y
                    or u.x == record.prior_x and u.y == record.prior_y
                record.failed, record.sent = returned and record.failed + 1 or 0, nil
            end
            if not record.sent and record.failed >= 3 and release_foundation(view, memory, id, ids, targets, done) then
                bm.docks[id] = nil
                B.forbid_site(memory, b.type, b.x, b.y)
                print(string.format("classic_lua dock.unreachable id=%d x=%d y=%d worker=%d class=%s",
                    id, b.x, b.y, u.id, b.type))
            end
        end
    end
    if not next(bm.docks) then bm.docks = nil end
end

-- A citizen can stall while another unit occupies a foundation.
-- Cancel the order, let strategy pick a fresh site and send the worker home.
local function cancel_stalled(view, memory)
    local bm = B.state(memory)
    for _, key in ipairs(ai.keys(bm.stalls or {})) do
        if view.time - bm.stalls[key].t > B.STALL_MEMORY_MS and not bm.stalls[key].forever then
            bm.stalls[key] = nil
        end
    end
    local ids = ai.units{category = "citizen"}
    if #ids == 0 then
        bm.blocked = nil
        return
    end
    local cols = ai.get(ids, {"stalled", "target"})
    local done = {}
    for k = 1, #ids do
        local target = cols.target[k]
        if cols.stalled[k] and target ~= nil and not done[target] then
            done[target] = true
            local b = R.unit(target)
            if b ~= nil and issue(view, "abandon", ai.delete, {target}) == "ok" then
                -- Patch orders need a fresh site. A generic request
                -- would build the replacement back in town.
                if not B.patch_drop(memory, b.type) then
                    local t = U.class_tech(view, b.type)
                    local e = t ~= nil and (t.epoch or 0) + 1 or 1
                    bm.q[e] = bm.q[e] or {}
                    local replacement = {class=b.type, x=0, y=0}
                    local credit = bm.credits and bm.credits[target]
                    if credit then
                        replacement.for_advance, replacement.sol_id = credit.for_advance, credit.sol_id
                        bm.credits[target] = nil
                    end
                    table.insert(bm.q[e], 1, replacement)
                    -- Starting the old site already removed its cost. This
                    -- replacement has its own unpaid request.
                    P.add_costs(memory, U.ledger_cost(b.type), 1)
                end
                local tx, ty = R.town(view)
                if tx ~= nil then
                    R.return_crew(memory, {ids[k]}, tx, ty)
                end
                -- New (not the C++'s): the stalled site remembered; one that stalled twice in ten minutes is not
                -- used again for that class until then (a ship parked on a navy yard's shore site stalled it 33
                -- times in one game, AI_RESEARCH 8.73)
                B.record_stall(view, bm, b.type, b.x, b.y)
                print(string.format("classic_lua build.stalled %s at=%d,%d", b.type, b.x, b.y))
            end
        end
    end
    retire_unstarted(view, memory, bm, ids, cols.target, done)
    check_docks(view, memory, bm, ids, cols.target, done)
    check_storage(view, bm, ids, cols.target, done)
end

-- On a Space Age deathmatch opening, older requests can exhaust all
-- four attempts every step. Try one queued dock first so the fleet can
-- launch while there are still builders and resources.
local function first_dock(view, memory, bm)
    if not memory.t.space or not memory.t.deathmatch or view.era ~= ERA.space or #R.of_type(C.space_dock) > 0 then
        return nil
    end
    local tech = U.class_tech(view, C.space_dock)
    if tech and tech.producible and not tech.obsolete then
        for i, req in ipairs(bm.q[tech.epoch + 1]) do
            if req.class == C.space_dock then
                return bm.q[tech.epoch + 1], i
            end
        end
    end
end

local function retry_site(bm, key, class)
    local list = bm.q[bm[key]]
    bm[key] = nil
    for i, req in ipairs(list) do
        if req.class == class then return list, i, req end
    end
end

-- A failed order can reopen its own slot. Other credits may
-- already be under construction or in a trainer.
local function replace_credit(view, memory, req, reason)
    if not reason or not req.for_advance or req.for_advance ~= view.epoch + 1 then return end
    local civ = CIV.state(memory)
    if civ.advancing then return end
    civ.sol_requested, civ.retry_sol, civ.sol_after = false, true, req.sol_id
    civ.replace_sol = (civ.replace_sol or 0) + 1
    print(string.format("classic_lua sol.replace epoch=%d class=%s id=%d why=%s",
        view.epoch, req.class, req.sol_id, reason))
end

local function retire_order(view, memory, req, reason)
    P.remove_costs(memory, U.ledger_cost(req.class), 1)
    replace_credit(view, memory, req, reason)
end

-- Once the foundation exists the queue has already released its
-- cost. Losing that site must never subtract the price a second time.
local function review_credits(view, memory, bm)
    if not bm.credits then return end
    for _, id in ipairs(ai.keys(bm.credits)) do
        local req = bm.credits[id]
        local u = ai.unit(id)
        if req.for_advance ~= view.epoch + 1 or u and u.built then
            bm.credits[id] = nil
        elseif not u or u.type ~= req.class or u.player ~= memory.me then
            bm.credits[id] = nil
            replace_credit(view, memory, req, "lost_foundation")
        end
    end
    if not next(bm.credits) then bm.credits = nil end
end

function P.construct(view, memory)
    local bm = B.state(memory)
    if view.time <= bm.next_update then
        return
    end
    B.verify_dock(view, bm)
    review_credits(view, memory, bm)
    R.check_field_trips(memory, view.time, B.check_builder)
    cancel_stalled(view, memory)
    local tried, started = 0, false
    if B.is_queued(memory, C.granary) then
        view.field_wait, view.field_reason = P.can_wait_for_fields(view, memory)
    end
    local priority, index = first_dock(view, memory, bm)
    local retry
    local preferred = view.field_class or view.rebuild_wood and C.barracks
    if not priority and preferred then
        local tech = U.class_tech(view, preferred)
        local list = tech and bm.q[tech.epoch + 1]
        for i, q in ipairs(list or {}) do
            if q.class == preferred then
                priority, index, retry = list, i, q
                break
            end
        end
    end
    if not priority and bm.granary_first then
        priority, index, retry = retry_site(bm, "granary_first", C.granary)
    end
    if not priority and bm.factory_first then
        priority, index, retry = retry_site(bm, "factory_first", C.siege_factory)
    end
    -- A crowded town can fail the same four old requests indefinitely.
    -- A failed request already rotates inside its queue. Resume at the
    -- next age too when the attempt limit prevented a full pass.
    local count, first, limit = view.epoch + 1, bm.resume_queue or 1, 4
    bm.resume_queue = nil
    for turn = priority and 0 or 1, count do
        if started or tried >= limit then break end
        local e = turn == 0 and 0 or (first + turn - 2) % count + 1
        local list = e == 0 and priority or bm.q[e]
        local left = e == 0 and 1 or #list
        -- A failed priority request rotated to the back of its normal queue.
        if e > 0 and retry and list == priority and list[left] == retry then left = left - 1 end
        while left > 0 and not started and tried < limit do
            left = left - 1
            local req = table.remove(list, e == 0 and index or 1)
            local t = U.class_tech(view, req.class)
            if t ~= nil and t.obsolete then
                retire_order(view, memory, req, "obsolete")
            elseif req.class == C.temple and not P.temple_needed(memory) then
                retire_order(view, memory, req, "surplus_temple")
            elseif B.patch_drop(memory, req.class) and (req.x ~= 0 or req.y ~= 0)
                and (B.stalled_site(view, memory, req.class, req.x, req.y) or not ai.can_place(req.class, req.x, req.y)
                    or not B.drop_footprint_fits(req.class, req.x, req.y)) then
                -- A gatherer may have started a drop site while the order
                -- waited. Let the economy choose again on the next pass.
                P.remove_costs(memory, U.ledger_cost(req.class), 1)
            elseif t == nil or not t.producible
                or not P.can_afford(view, memory, U.cost(req.class), 1, req.class) then
                -- (CanProduceUnitType: producible and affordable, the classic's CanAfford)
                list[#list + 1] = req
                break
            else
                tried = tried + 1
                local done, reason = start_building(view, memory, req, e)
                -- One attempt per pass. If no builder or plot is available
                -- let the rest of the queue spend the wood this step.
                if req.class == C.barracks then view.rebuild_wood = nil end
                -- A fixed plot can be occupied while the order waits. A new
                -- builder cannot change it. Release the cost and let the planner
                -- pick a fresh site. A (0, 0) request already searches on retry.
                local stale = reason == "cannot_place" and (req.x ~= 0 or req.y ~= 0)
                if done or stale then
                    if reason then
                        local plot = stale and string.format(" at=%d,%d", req.x, req.y) or ""
                        print(string.format("classic_lua build.drop %s reason=%s%s", req.class, reason, plot))
                    end
                    retire_order(view, memory, req, reason)
                    started = done
                else
                    list[#list + 1] = req
                    if tried == limit and turn < count then
                        bm.resume_queue = e % count + 1
                    end
                end
            end
        end
    end
    -- A distant crew needs cover before it can be assigned. Try
    -- one paid tower on an otherwise idle pass. A failed attempt
    -- leaves no order behind and no claim on the builder.
    local settled = view.working_outpost
    if (view.mine_claim or settled) and not started and tried < limit and not G.over_share(780)
            and not D.home_under_attack(memory) then
        local tower = T.guard(view)
        local tech = U.class_tech(view, tower)
        if tech and tech.producible and not B.is_queued(memory, tower) and not U.has_unfinished(tower) then
            -- With a basic ring in place, the first guard at a vacant
            -- metal deposit can use its own price in Copper. Keep the
            -- extra reserve for follow-up towers at staffed patches.
            local spare = P.can_afford(view, memory, U.cost(tower), 2, tower)
            local x, y
            if view.mine_claim and (spare or (copper_guards(view, tower)
                    and P.can_afford(view, memory, U.cost(tower), 1, tower))) then
                x, y = B.claim_site(view, memory, tower, view.mine_claim)
            end
            if x then
                start_building(view, memory, {class=tower, x=x, y=y, claim=view.mine_claim}, 0)
            elseif spare and settled and not G.over_share(780) then
                -- Some working deposits fall outside the town's claim.
                -- A spare pass can fill the gap even if the town has
                -- stopped asking for more towers of its own.
                local a, b, mine = B.outpost_site(view, memory, tower, false, 3)
                if a and start_building(view, memory, {class=tower, x=a, y=b, mine=mine}, 0) then
                    print(string.format("classic_lua tower.extra mine=%d site=%d,%d", mine, a, b))
                end
            end
        end
    end
    if view.time > bm.next_builder_check then
        if bm.next_builder_check > 0 then
            assign_builders(view, memory)
        end
        bm.next_builder_check = view.time + 120000
        bm.next_plot_check = view.time + PLOT_CHECK_MS
    elseif view.time >= (bm.next_plot_check or 0) and R.automatic_fields(memory) and not memory.t.deathmatch
            and view.stock.food < PRIORITY_CITIZENS * (U.cost(C.citizen).food or 0) and not G.over_share(800) then
        bm.next_plot_check = view.time + PLOT_CHECK_MS
        if view.stock.wood >= (U.cost(C.robotic_farm).wood or 0) then
            local plots = ai.units{type=C.robotic_farm, built=false}
            if #plots > 0 then assign_builders(view, memory, plots) end
        end
    end
    bm.next_update = view.time + 3000
end
end -- P.construct

-- Walls and gates
----------------------------------------------------------------------------------

-- A fallback can be several minutes old by the time it wins. Check
-- every tile against current threats before committing any workers.
local function line_ready(view, memory, r)
    local class = W.classes[view.era]
    local line = ai.wall_line(r.ax, r.ay, r.bx, r.by)
    -- Only a run with five consecutive level tiles can take a gate.
    -- A shorter fallback can close the town's own supply route.
    if not r.level or #line < 5 or not W.line_clear(memory, line) then return false, "unsafe" end
    return P.can_afford(view, memory, U.cost(class), #line, class)
end

-- BuildWall: a builder for every 10 tiles (the nearest available citizens), the wall ordered
local function build_wall(view, memory, w, r)
    local n = math.max(1, math.ceil(math.sqrt(d2(r.ax, r.ay, r.bx, r.by)) / 10))
    local ids = {}
    for _ = 1, n do
        local b = B.find_builder(memory, r.ax, r.ay, W.classes[view.era])
        if b == nil then
            break
        end
        B.used(b.id)
        ids[#ids + 1] = b.id
    end
    if #ids == 0 then
        return false
    end
    local code, _, sent = P.send_crew(view, memory, ids, ai.wall, "wall", r.ax, r.ay, r.bx, r.by)
    print(string.format("classic_lua wall.build at=%d,%d-%d,%d builders=%d result=%s", r.ax, r.ay, r.bx, r.by, #ids,
        tostring(code)))
    if code ~= "ok" then
        return false
    end
    if sent == #ids then B.remember_wall(memory, ids, r) end
    w.plan = {ax = r.ax, ay = r.ay, bx = r.bx, by = r.by, t = view.time}
    return true
end

-- Progress means finishing another section or increasing the hit
-- points under construction. Assigning another builder is not enough.
-- Keep only this line on hold so that unrelated gates can still open.
local function retire_line(view, w, line, unstarted, reason)
    local p, cancelled = w.plan, 0
    if #unstarted > 0 then
        local code, _, sent = issue(view, "abandon", ai.delete, unstarted)
        cancelled = sent or 0
        if code ~= "ok" or cancelled ~= #unstarted then
            -- Recount the surviving pieces next step. A permanently
            -- refused cancellation must not own the entire wall queue.
            p.refused = (p.refused or 0) + 1
            if p.refused < 3 then return end
        end
    end
    local tiles = {}
    for _, t in ipairs(line.tiles) do tiles[t[1] * 65536 + t[2]] = true end
    w.pause = {tiles=tiles, until_ms=view.time+180000}
    print(string.format("classic_lua wall.abandon at=%d,%d-%d,%d cancelled=%d why=%s left=%d",
        p.ax, p.ay, p.bx, p.by, cancelled, reason, #unstarted - cancelled))
    w.plan = nil
    w.next_time = view.time + 30000
end

-- AddGates (the planned wall finished): the gate on the tile nearest the wall's middle where one fits
local function place_gate(view, memory, w)
    local line = ai.wall_line(w.plan.ax, w.plan.ay, w.plan.bx, w.plan.by)
    local mid = line[#line // 2 + 1] or line[1]
    table.sort(line, function(a, b)
        local da, db = d2(a[1], a[2], mid[1], mid[2]), d2(b[1], b[2], mid[1], mid[2])
        if da ~= db then
            return da < db
        end
        return a[1] * 65536 + a[2] < b[1] * 65536 + b[2]
    end)
    for _, t in ipairs(line) do
        local code = issue(view, "gate", ai.gate, "gate", t[1], t[2])
        if code == "ok" then
            w.gate_x, w.gate_y = t[1], t[2]
            print(string.format("classic_lua wall.gate at=%d,%d", t[1], t[2]))
            return
        end
    end
    w.gate_x, w.gate_y = mid[1], mid[2]
end

-- Update: every step (the wall's own timers inside)
function P.walls(view, memory)
    if view.era < ERA.copper or W.classes[view.era] == nil or ai.wall_stretches == nil then
        return
    end
    local w = W.state(memory)
    if w.pause and view.time >= w.pause.until_ms then w.pause = nil end
    -- the own town centres and capitols: their plans (AddGates of a town centre or capitol: AddWalls)
    for _, t in ipairs({C.town_center, C.capitol}) do
        for _, id in ipairs(ai.units{type = t, built = true}) do
            if not w.seen["u" .. id] then
                w.seen["u" .. id] = true
                W.add_walls(view, memory, id)
            end
        end
    end
    if w.plan ~= nil then
        -- (the planned wall's pieces under way: no new wall; all built: the gate)
        local line = W.active_line(memory, w.plan)
        local built, open, unstarted, work = W.plan_pieces(line)
        local p = w.plan
        if not p.progress_t or built > p.built or (built == p.built and work > p.work) then
            p.progress_t, p.built, p.work = view.time, built, work
            p.refused = nil
        end
        if open > 0 and line.blocked then
            -- Let a passing raid clear. If the line stays under fire,
            -- release the remaining orders and keep all real progress.
            p.unsafe_since = p.unsafe_since or view.time
            if view.time - p.unsafe_since < 60000 then return end
            return retire_line(view, w, line, unstarted, "exposed")
        end
        p.unsafe_since = nil
        if open > 0 and view.time - p.progress_t >= 180000 then
            return retire_line(view, w, line, unstarted, "stalled")
        end
        p.refused = nil
        if open == 0 and (built > 0 or view.time - w.plan.t > 120000) then
            if built > 0 then
                place_gate(view, memory, w)
            end
            w.plan = nil
        else
            return
        end
    end
    if view.time < w.next_time then
        return
    end
    if #w.queue == 0 then
        -- (DEVIATION, fog: the classic queued its plans at the start, every enemy known; the port again for its
        -- town centres and capitols whenever its queue is empty, for the enemies it has met since)
        for _, t in ipairs({C.town_center, C.capitol}) do
            for _, id in ipairs(ai.units{type = t, built = true}) do
                W.add_walls(view, memory, id)
            end
        end
    end
    if #w.queue > 0 then
        w.next_time = view.time + 30000
        local run, town = W.survey(view, memory, w, line_ready)
        if run and build_wall(view, memory, w, run) then
            W.add_walls(view, memory, town)
        end
    else
        w.next_time = view.time + 300000
    end
end

-- Technology and epoch requirements
----------------------------------------------------------------------------------

local function is_epoch(memory, id)   -- (an epoch's id is its number)
    return id >= 0 and id < memory.t.epoch_count
end

-- the pending epoch: the first epoch id in the lists (EECPPendingEpoch)
local function update_pending(memory, rs)
    rs.pending = nil
    for e = 1, #rs.ids do
        for _, id in ipairs(rs.ids[e]) do
            if is_epoch(memory, id) then
                rs.pending = id
                return
            end
        end
    end
end

-- IsWanted: no epoch or unit tech, researched at a producer that is no citizen and not made by an epoch
local function is_wanted(t)
    if t == nil or t.id <= 0 or t.makes ~= nil then
        return false
    end
    return t.plain_producer == true
end

local function tech(view, id)
    return U.tree(view).byId[id]
end

-- Research(id): a wanted tech into its epoch's list (an epoch first), its producer ordered when none stands, its cost
-- into the needs (an epoch's too unless the epochs cheat makes it free)
function P.request_research(view, memory, id)
    local rs = RS.state(memory)
    -- An age change can put a pending mining order back on the ordinary
    -- research list. Keep that list's shuffle intact and reject a repeat here.
    if rs.mining_request and rs.mining_request[id] then return end
    local t = tech(view, id)
    if is_epoch(memory, id) then
        -- Advances are always first in their own age's list.
        if rs.ids[id] and rs.ids[id][1] == id then return end
        local e = ai.epoch(id)
        if e == nil then
            return
        end
        t = {id = id, epoch = id - 1, producers = {C.town_center, C.capitol}, cost = e.cost}
    elseif not is_wanted(t) then
        return
    end
    local done = false
    for _, p in ipairs(t.producers or {}) do
        if U.count(p) > 0 then
            done = true
            break
        end
    end
    if not done then
        for _, p in ipairs(t.producers or {}) do
            if p ~= C.town_center and p ~= C.capitol then
                if R.class_of(p).building then
                    P.request_building(view, memory, p, false, false)
                else
                    P.request_unit(view, memory, p, 1)
                end
                done = true
                break
            end
        end
        if not done then
            return
        end
    end
    local e = t.epoch + 1
    if is_epoch(memory, id) then
        table.insert(rs.ids[e], 1, id)
    else
        rs.ids[e][#rs.ids[e] + 1] = id
    end
    if not is_epoch(memory, id) or not T.cheat(memory, "epochs") then
        P.add_costs(memory, t.data_cost or t.cost or {}, 1)
    end
    update_pending(memory, rs)
end

-- Move only paid entries that have not started. For an age, move
-- waiting citizens and leave the dog or technology in place. For an
-- upgrade, require the entire waiting list to be from that line.
-- A cancel receipt counts selected buildings. Check the actual change
-- to the queue before placing the orders again.
local function move_waiting(view, uid, name)
    local site = R.unit(uid)
    if not site or not site.queued or #site.queued == 0 then return 0 end
    local trainee = U.class_tech(view, name)
    if not trainee then return 0 end
    local before, cancel = #site.queued, name
    if name ~= C.citizen then
        if trainee.obsolete or not trainee.producible then return 0 end
        for _, id in ipairs(site.queued) do
            if id ~= trainee.id then return 0 end
        end
        cancel = trainee.id
    end
    for _, id in ipairs(site.queued) do
        if id == trainee.id and issue(view, "refund", ai.cancel, uid, cancel) ~= "ok" then break end
    end
    R.touch(uid)
    local live = R.unit(uid)
    return live and math.max(0, before - #(live.queued or {})) or 0
end

-- A new recruit can wait one research cycle. Everyone in the field
-- would have to wait for the whole queue if the upgrade went last.
function P.converting(view, memory, t)
    local line = lines[view.era]
    if not line or not t.conversions or not U.hire_for_jobs(memory) then return end
    for _, pair in ipairs(t.conversions) do
        if pair.to == line[1] then return pair.from end
    end
end

local function order(view, id, uid, epoch, from)
    local name = epoch and C.citizen or from
    local moved = name and move_waiting(view, uid, name) or 0
    local code = issue(view, "research", ai.research, uid, id)
    -- A rejected research order still owes every refunded recruit.
    local left = moved
    while left > 0 do
        local status, _, restored = issue(view, "restore", ai.train, uid, name, math.min(left, 5))
        if status ~= "ok" or not restored or restored == 0 then break end
        left = left - restored
    end
    R.touch(uid)
    if from and moved > 0 then
        local fresh = R.unit(uid) or {}
        print(string.format("classic_lua line.front id=%d site=%d n=%d left=%d now=%d next=%d q=%d code=%s",
            id, uid, moved, left, fresh.producing or 0, (fresh.queued or {})[1] or 0, fresh.queue or 0, code))
    end
    return code == "ok"
end
-- Keep some wood for buildings and food for new workers. A building order can spend the surplus
-- between choosing a mining upgrade and finding a free producer for it.
local function mining_surplus(stock, cost)
    return stock ~= nil and stock.food >= (cost.food or 0) + 150 and stock.wood >= (cost.wood or 0) + 100
end

-- One barracks order converts the whole line. Saving the last iron
-- for the next age can leave the army a full generation behind.
local function upgrades_guns(view, memory, t)
    if not t.conversions or not view.era or view.era < ERA.imperial or view.era > ERA.industrial
            or not U.hire_for_jobs(memory) then return false end
    for _, pair in ipairs(t.conversions) do
        if (pair.to == lines[ERA.imperial][1] or pair.to == lines[ERA.industrial][1])
                and #R.of_type(pair.from) > 0 then return true end
    end
    return false
end

-- One research order converts the whole line, including units on a
-- march. Only draw from the age reserve for troops already present.
-- The regular budget checked stock and higher-priority commitments.
local function middle_conversion(view, memory, t, why)
    if view.era ~= ERA.middle or not t.conversions or not view.income
            or not U.hire_for_jobs(memory) then return false end
    local income = view.income
    for _, pair in ipairs(t.conversions) do
        if why == "reserve_gold" and pair.to == lines[ERA.middle][3]
                and (income.gold or 0) >= (t.cost.gold or 0) then
            local count = #R.of_type(pair.from)
            if count >= 2 then
                print(string.format("classic_lua siege.convert tech=%d have=%d price=%d rate=%d",
                    t.id, count, t.cost.gold, income.gold))
                return true
            end
        elseif (why == "reserve_food" or why == "reserve_iron") and pair.to == lines[ERA.middle][1]
                and (income.food or 0) >= (t.cost.food or 0)
                and (income.iron or 0) >= (t.cost.iron or 0) then
            local count = #R.of_type(pair.from)
            if count >= 8 then
                print(string.format("classic_lua escort.convert tech=%d have=%d iron=%d food=%d",
                    t.id, count, income.iron or 0, income.food or 0))
                return true
            end
        end
    end
    return false
end

-- One upgrade benefits every existing bowman on the line. Count
-- the whole roster when the alarm sounds, including troops away.
-- Only the gold saved for the next age can yield to this line order.
local function protect_bows(view, memory, t)
    if not t.conversions or (view.era ~= ERA.dark and view.era ~= ERA.middle)
            or not U.hire_for_jobs(memory) or not D.home_under_attack(memory) then return false end
    for _, pair in ipairs(t.conversions) do
        if pair.to == "arch05_composite_bow" or pair.to == "arch05_composite_bow_flaming"
                or pair.to == "arch06_long_bow" or pair.to == "arch06_long_bow_flaming" then
            local count = #R.of_type(pair.from)
            if count >= 4 then
                print(string.format("classic_lua bow.convert tech=%d have=%d gold=%d need=%d",
                    t.id, count, view.stock.gold, t.cost.gold or 0))
                return true
            end
        end
    end
    return false
end

local function research_budget(view, memory, t, epoch, investment)
    local ok, why = P.can_afford(view, memory, t.cost or {}, 1, nil, epoch)
    if investment and why == "reserve_gold" and protect_bows(view, memory, t) then return true end
    if not ok and investment and middle_conversion(view, memory, t, why) then return true end
    if investment and (why == "reserve_iron" or why == "reserve_food")
            and upgrades_guns(view, memory, t) then return true end
    if ok or not investment or not view.income or (why ~= "reserve_food" and why ~= "reserve_wood") then
        return ok
    end
    -- A two-minute bottleneck leaves enough time to replace these
    -- costs and keep the usual full minute of slack.
    local _, goal = P.reserve_share(view, memory)
    local wait = P.reserve_deadline(view, goal)
    return wait >= 120 and P.can_refill(view, goal, t.cost, wait)
end

-- Losing a researching town destroys a paid advance. Only move the
-- order when the normal town is damaged and enemy influence reaches
-- it. Keep its place in the queue if no intact idle refuge exists.
local function epoch_town(memory, producers, uid, u)
    if not u.hp_max or not u.hp or u.hp >= u.hp_max or not R.enemy_near(u.x, u.y) then
        return uid
    end
    for _, class in ipairs(producers) do
        for _, id in ipairs(R.of_type(class)) do
            local town = R.unit(id)
            if town and town.built and town.action == "idle" and town.hp_max and town.hp == town.hp_max
                and D.in_core(memory, town.x, town.y) and not R.enemy_near(town.x, town.y) then
                print(string.format("classic_lua epoch.shelter from=%d to=%d", uid, id))
                return id
            end
        end
    end
    return uid
end

local function try_research(view, memory, id, investment)
    local t
    local epoch = is_epoch(memory, id)
    if epoch then
        local e = ai.epoch(id)
        if e == nil or not e.available then
            return false
        end
        t = {id = id, producers = {C.town_center, C.capitol}, cost = e.cost, available = true}
    else
        t = tech(view, id)
        local mining = RS.state(memory).mining_request
        -- The tree refreshes on a timer. A queued upgrade can still
        -- appear available until the next refresh.
        if t == nil or not t.available
            or ((t.kind == 7 or t.kind == 9 or mining and mining[id]) and not ai.tech_allowed(id)) then
            return false
        end
        -- Earlier commands may already have spent some of the opening balance.
        if mining and mining[id] and not mining_surplus(ai.stock(), t.cost) then return false end
    end
    for _, p in ipairs(t.producers or {}) do
        if p ~= C.citizen and p ~= C.female_citizen then
            local units = R.of_type(p)
            if #units == 0 then
                -- (a class never had: skipped, as GetUnits' NULL; the epoch's lost producer: civ.lua)
            elseif #units > 1 then
                local busy
                for _, uid in ipairs(units) do
                    local u = R.unit(uid)
                    if u ~= nil and u.built and u.action == "idle" then
                        if not research_budget(view, memory, t, epoch, investment) then
                            return false
                        end
                        local site = epoch and epoch_town(memory, t.producers, uid, u) or uid
                        return order(view, id, site, epoch)
                    elseif u and u.built and u.queue and u.queue > 0 and (not busy or u.queue < busy.queue) then
                        busy = u
                    end
                end
                -- Two working barracks can keep training phalanxes
                -- indefinitely. Give the shortest queue the upgrade
                -- once it will convert a squad already on the field.
                if busy and investment and view.era == ERA.middle then
                    local from = P.converting(view, memory, t)
                    if from and #R.of_type(from) >= 4 and research_budget(view, memory, t, epoch, investment) then
                        return order(view, id, busy.id, epoch, from)
                    end
                end
            else
                local u = R.unit(units[1])
                if u ~= nil and u.built then
                    if not research_budget(view, memory, t, epoch, investment) then
                        return false
                    end
                    local uid = epoch and epoch_town(memory, t.producers, units[1], u) or units[1]
                    return order(view, id, uid, epoch, investment and P.converting(view, memory, t))
                end
            end
        elseif t.makes ~= nil then
            P.request_building(view, memory, t.makes, false, false)
            return true
        end
    end
    return false
end

-- BuildCandidates: the wanted techs of the current and earlier epochs not yet researched
local function refresh_candidates(view, rs)
    if rs.epoch == view.epoch then return end
    rs.epoch = view.epoch
    rs.next_crew = nil
    rs.candidates = {}
    for _, t in ipairs(ai.techs{epoch = view.epoch}) do
        if is_wanted(t) and not t.researched and t.name ~= "irrigation" and not (t.kind == 7 and t.conversions) then
            rs.candidates[#rs.candidates + 1] = t.id
        end
    end
end

-- Mining upgrades cost food and wood. A shortage of gold can disable the research manager
-- precisely when a town would benefit most from faster miners. Leave the epoch budget intact.
local MINING = {
    metal_working_tech = "gold", hardened_chisel_tech = "iron",
    amalgamation_tech = "gold", shaft_mining_tech = "iron",
    steam_engine_tech = "gold", mining_explosives_tech = "iron",
    hydraulic_mining_tech = "gold", oxygen_furnace_tech = "iron",
    atom_manipulation_tech = "gold", core_mining_tech = "iron",
}

local function queued(rs, t)
    for i, id in ipairs(rs.ids[t.epoch + 1]) do
        if id == t.id then return i end
    end
end

-- Rank the conversions in the installed data by troops already fielded.
-- Tower and wall research also unlocks new defenses after a loss.
local function planned_lines(view, memory, upgrades)
    local wanted = {}
    for _, name in ipairs(lines[view.era] or {}) do wanted[name] = true end
    for _, list in ipairs(U.state(memory).req) do
        for _, item in ipairs(list) do
            if item.n > 0 then wanted[item.class] = true end
        end
    end
    -- The tree starts at the newest epoch. A requested Pikeman can need the
    -- Phalanx upgrade first even with no Spearmen in the field.
    for _, t in ipairs(upgrades) do
        if t.epoch <= view.epoch and not t.researched then
            for _, pair in ipairs(t.conversions) do
                if wanted[pair.to] then wanted[pair.from] = true end
            end
        end
    end
    return wanted
end

local function line_value(wanted, t)
    local count, defense, needed = 0, false, false
    for _, pair in ipairs(t.conversions) do
        count = count + #R.of_type(pair.from)
        if pair.to:match("^b_guard_tower_") then defense = true end
        if wanted[pair.to] or wanted[pair.from] then needed = true end
    end
    if defense then return 3, count end
    if count > 0 then return 2, count end
    if needed then return 1, count end
end

-- A single order strengthens every standing tower and wall. Keep the
-- stone through a home alert so a new foundation cannot take it first.
-- A paid gun conversion also improves the soldiers already fighting.
-- Keep its short wait during an alarm. Other lines wait in peacetime.
local function save_for_line(view, memory, rs, item)
    local t = item.t
    local defense = item.rank == 3 and item.count > 0 and (t.cost.stone or 0) > 0
    local seconds = defense and 480 or 90
    local protect = defense or upgrades_guns(view, memory, t)
    if not protect and D.home_under_attack(memory) then return end
    -- Estimate once. A quiet minute between two deliveries can show
    -- zero income while the last load is already on the way.
    local deadline = rs.line_deadline and rs.line_deadline[t.id]
    if not deadline and P.reserve_deadline(view, t.cost) > seconds then return end
    if deadline and view.time >= deadline then return end
    for _, producer in ipairs(t.producers) do
        for _, uid in ipairs(R.of_type(producer)) do
            local u = R.unit(uid)
            if u and u.built then
                rs.line_deadline = rs.line_deadline or {}
                rs.line_deadline[t.id] = deadline or (view.time + seconds * 1000)
                rs.line, rs.line_defense, view.line_cost = t.id, protect, t.cost
                return
            end
        end
    end
end

-- One live order per check. Other buildings can keep working while
-- a producer is unavailable. Save briefly for an active line, then
-- release the money even if an order never found a place in the queue.
function P.upgrade_lines(view, memory)
    if view.era < ERA.copper then return end
    local rs = RS.state(memory)
    local tree = U.tree(view)
    if view.time >= (rs.line_check or 0) or rs.line_epoch ~= view.epoch then
        rs.line_epoch, rs.line_check = view.epoch, view.time + 5000
        local choices = {}
        local wanted = planned_lines(view, memory, tree.lines)
        for _, t in ipairs(tree.lines) do
            if t.epoch <= view.epoch and t.available and not t.researched and not t.obsolete and t.producible
                    and not queued(rs, t) and ai.tech_allowed(t.id) then
                local rank, count = line_value(wanted, t)
                if rank then choices[#choices + 1] = {t=t, rank=rank, count=count} end
            end
        end
        table.sort(choices, function(a, b)
            if a.rank ~= b.rank then return a.rank > b.rank end
            if a.count ~= b.count then return a.count > b.count end
            return a.t.id < b.t.id
        end)
        rs.line, rs.line_defense = nil, nil
        for _, item in ipairs(choices) do
            local t = item.t
            if try_research(view, memory, t.id, true) then
                P.add_costs(memory, t.data_cost or t.cost, 1)
                print(string.format("classic_lua line.paid id=%d name=%s epoch=%d units=%d", t.id, t.name, view.epoch, item.count))
                break
            elseif not rs.line and item.rank >= 2 and view.income then
                save_for_line(view, memory, rs, item)
            end
        end
    end
    local t = rs.line and tree.byId[rs.line]
    if t and view.time < rs.line_deadline[t.id] and (rs.line_defense or not D.home_under_attack(memory)) then
        view.line_cost = t.cost
    end
end

-- When the first granary is ready, take the live price before hiring or
-- expanding. The request survives refusals and loss of a producer. Only
-- completed research retires it.
local IRRIGATION_WINDOW = 90000

local function buy_irrigation(view, memory, rs, t, id)
    if not rs.irrigation_ready then
        rs.irrigation_ready = view.time
        print(string.format("classic_lua irrigation.ready food=%d wood=%d cost=%d/%d",
            view.stock.food, view.stock.wood, t.cost.food or 0, t.cost.wood or 0))
    end
    for _, r in ipairs(RES) do
        if view.stock[r] < (t.cost[r] or 0) then
            view.irrigation_cost = t.cost
            -- Food is checked first. Leave new plots alone only when
            -- the town already has the food for the upgrade.
            view.hold_plots = r == "wood" and view.time < rs.irrigation_ready + IRRIGATION_WINDOW
            return false
        end
    end
    if not order(view, t.id, id, false) then return false end
    -- An older save can already account for this in its demand ledger.
    local index = queued(rs, t)
    if index then
        table.remove(rs.ids[t.epoch + 1], index)
    else
        P.add_costs(memory, t.data_cost or t.cost, 1)
    end
    print(string.format("classic_lua irrigation.paid id=%d wait=%d", t.id, view.time - rs.irrigation_ready))
    rs.irrigation_ready = nil
    return true
end

-- The advance has already been paid. Leave room for the granary and
-- its first technology until work starts. A lost town or canceled
-- advance must release the money even if a granary never appears.
local function plan_granary(view, memory, rs, epoch)
    if view.era ~= ERA.stone or not memory.spears or not U.hire_for_jobs(memory) then return end
    local t = ai.techs{name="irrigation"}[1]
    if t and t.epoch == epoch and not t.researched then
        rs.farm_budget = {food=t.cost.food, wood=(t.cost.wood or 0) + (U.cost(C.granary).wood or 0),
                          granary=true, until_ms=view.time + 2 * IRRIGATION_WINDOW}
    end
end

function P.irrigate(view, memory)
    local rs = memory.rs
    if rs and rs.farm_budget and view.time >= rs.farm_budget.until_ms then rs.farm_budget = nil end
    if view.era < ERA.copper then
        view.irrigation_cost = rs and rs.farm_budget
        return
    end
    rs = rs or RS.state(memory)
    if rs.irrigated then return end
    local t = ai.techs{name="irrigation"}[1]
    if not t then return end
    if t.researched then rs.irrigated = true; return end
    if not t.available or t.obsolete or not ai.tech_allowed(t.id) then return end
    local building, ready
    for _, class in ipairs(t.producers) do
        for _, id in ipairs(R.of_type(class)) do
            local u = R.unit(id)
            if u and u.built then
                rs.farm_budget, rs.irrigation_until = nil, nil
                ready = true
                if buy_irrigation(view, memory, rs, t, id) or view.irrigation_cost then return end
            elseif u then
                building = true
            end
        end
    end
    if not ready then rs.irrigation_ready = nil end
    -- Abandoned work must never hold the price indefinitely.
    if building and not ready then
        rs.farm_budget = nil
        rs.irrigation_until = rs.irrigation_until or view.time + IRRIGATION_WINDOW
        if view.time < rs.irrigation_until then view.irrigation_cost = t.cost end
    else
        rs.irrigation_until = nil
        view.irrigation_cost = rs.farm_budget
    end
end

local CREWS = {
    wheeled_drawn_plow="fields", enclosure="fields", chemical_pesticides="fields", hydroponics="fields",
    hand_axe_tech_from_town_center="wood", saw_tech="wood", forestry_tech="wood", mechanized_logging_tech="wood",
    hafts_tech="stone", windlass_tech="stone", hammer_drilling_rigs_tech="stone",
    fine_flaked_tools="forage", falconry_tech="forage", land_conservation_tech="forage",
    enviromental_law_tech="forage", self_sufficiency_tech="forage",
    oil_lamp="town", bulls_eye_lantern="town", gas_lamp="town",
    pully="town", concrete="town", building_codes="town",
    philosophy="town", law_schools="town", scientific_method="town", civil_liberty="town", digital_library="town",
}
for name, kind in pairs(MINING) do CREWS[name] = kind end
local CREW_MINIMUM = 12
local MINE_MINIMUM = 6

local function receiving(memory, crew)
    -- Use the university after all qualifying productive crews.
    if crew == "town" then return 0 end
    if crew == "forage" then
        local count = 0
        for _, id in ipairs(R.state(memory).lists.food) do
            local u = R.unit(id)
            local t = u and u.target and R.unit(u.target)
            if t and (t.type == C.forage_bush or R.is_animal(t.id)) then count = count + 1 end
        end
        return count
    end
    if crew ~= "fields" then return #R.state(memory).lists[crew] end
    if R.automatic_fields(memory) then return 0 end
    local count = 0
    for _, id in ipairs(ai.units{type=C.farm, built=true}) do
        if R.gatherers(id) > 0 then count = count + 1 end
    end
    return count
end

local function has_store(t)
    for _, producer in ipairs(t.producers) do
        for _, id in ipairs(R.of_type(producer)) do
            local u = R.unit(id)
            if u and u.built then return true end
        end
    end
    return false
end

-- A second full mine can justify protecting a Bronze tool beyond the
-- initial upgrade window. Ordinary purchases may wait only while the
-- town can replace the whole price with one minute of deposits.
local function mining_income(view, cost, miners)
    return miners >= 2 * MINE_MINIMUM and view.income
        and (view.income.food or 0) >= (cost.food or 0)
        and (view.income.wood or 0) >= (cost.wood or 0)
end

-- Protect at most one new mining tool. Release its price during an alert.
function P.improve_crews(view, memory)
    view.mining_cost = nil
    -- A staffed island mine benefits from tools before the town
    -- starts counting late-game jobs. Keep the same payment checks.
    if not memory.spears or view.era < ERA.copper
            or not (U.hire_for_jobs(memory) or P.island_opening(memory)) then return end
    local alert = D.home_under_attack(memory)
    if alert and view.army_count < 12 then return end
    local rs = RS.state(memory)
    -- The first payment in an age can use the newly unlocked technologies.
    refresh_candidates(view, rs)
    local arrival = memory.civ and memory.civ.epoch_t
    local burst = arrival and view.time < arrival + 120000
    local working = not burst and not alert and view.era == ERA.bronze and not rs.pending
        and view.army_count >= 12
    if view.time < (rs.next_crew or 0) then
        if burst and not alert and not rs.working_mine then
            view.mining_cost = rs.mining_cost
        elseif working and rs.mining_cost and rs.working_mine then
            local t = U.tree(view).byId[rs.working_mine]
            if t and t.epoch == view.epoch and t.available and t.producible
                    and not t.researched and not t.obsolete and not queued(rs, t)
                    and mining_income(view, t.cost, receiving(memory, MINING[t.name]))
                    and ai.tech_allowed(t.id) and has_store(t) then
                view.mining_cost = t.cost
            end
        end
        return
    end
    rs.working_mine = nil
    rs.mining_cost = nil
    rs.next_crew = view.time + (burst and 5000 or 15000)
    local by_id = U.tree(view).byId
    local ranked, workers, saving = {}, {}, 0
    for i, id in ipairs(rs.candidates) do
        local t = by_id[id]
        local crew = t and CREWS[t.name]
        local mining = crew and MINING[t.name] ~= nil
        if crew and (not alert or mining and burst) and t.available and t.producible
                and not t.researched and not t.obsolete and not queued(rs, t) and ai.tech_allowed(id) then
            workers[crew] = workers[crew] or receiving(memory, crew)
            local count = workers[crew]
            -- Hafts benefits one full quarry. A town waiting for its
            -- first guard may have no second stone deposit to staff.
            -- Keep the budget and priority for gold and iron separate.
            local one_mine = mining or t.name == "hafts_tech"
            local useful = crew == "town" or count >= (one_mine and MINE_MINIMUM or CREW_MINIMUM)
            local sustain = working and mining and mining_income(view, t.cost, count)
            if useful and mining and (burst or sustain) and not alert and t.epoch == view.epoch
                    and count > saving and has_store(t) then
                if sustain then rs.working_mine = id end
                rs.mining_cost, saving = t.cost, count
            end
            if useful and research_budget(view, memory, t, false, true) then
                ranked[#ranked+1] = {i=i, count=count, mining=mining}
            end
        end
    end
    if rs.working_mine then
        print(string.format("classic_lua crew.save id=%d miners=%d income=%d/%d food=%d wood=%d",
            rs.working_mine, saving, view.income.food, view.income.wood, view.stock.food, view.stock.wood))
    end
    table.sort(ranked, function(a,b)
        if a.mining ~= b.mining then return a.mining end
        if a.count ~= b.count then return a.count > b.count end
        return a.i < b.i
    end)
    for _, choice in ipairs(ranked) do
        local id = rs.candidates[choice.i]
        local t = by_id[id]
        if not (rs.mining_cost and not choice.mining and draws_on(view.stock, t.cost, 1, rs.mining_cost, 1000))
                and try_research(view, memory, id, true) then
            table.remove(rs.candidates, choice.i)
            if choice.mining then rs.mining_cost, rs.working_mine = nil, nil end
            view.mining_cost = rs.mining_cost
            P.add_costs(memory, t.data_cost or t.cost, 1)
            if choice.count == 0 then
                print(string.format("classic_lua town.paid id=%d name=%s", id, t.name))
            else
                print(string.format("classic_lua crew.paid id=%d workers=%d", id, choice.count))
            end
            return
        end
    end
    view.mining_cost = rs.mining_cost
end

local function choose_mining(view, memory, rs)
    local lists = R.state(memory).lists
    local by_id = U.tree(view).byId
    local best, workers = nil, 0
    for k, id in ipairs(rs.candidates) do
        local t = by_id[id]
        local resource = t and MINING[t.name]
        local n = resource and #lists[resource] or 0
        if n >= 8 and n > workers and not t.researched and t.producible and not queued(rs, t)
            and mining_surplus(view.stock, t.cost) and ai.tech_allowed(id)
            and P.can_afford(view, memory, t.cost, 1, nil) then
            for _, p in ipairs(t.producers) do
                if U.count(p) > 0 then
                    best, workers = k, n
                    break
                end
            end
        end
    end
    if not best then return false end
    local id = table.remove(rs.candidates, best)
    P.request_research(view, memory, id)
    rs.mining_request = rs.mining_request or {}
    rs.mining_request[id] = true
    print(string.format("classic_lua mining.request id=%d workers=%d", id, workers))
    return true
end

-- ChooseResearch: a producible citizen upgrade, else a random wanted tech whose producer stands; started when its
-- cost is below the stock
local function choose_research(view, memory)
    local rs = RS.state(memory)
    if not rs.enabled then
        return
    end
    local found
    for _, id in ipairs(rs.candidates) do
        local t = tech(view, id)
        if t ~= nil and t.producible and t.citizen_upgrade
            and P.can_afford(view, memory, t.cost, 1, nil) then
            found = t
            break
        end
    end
    if found == nil then
        -- EEAIRandomShuffle (DEVIATION: the script's own stream)
        local c = rs.candidates
        for k = #c, 2, -1 do
            local j = ai.random(1, k)
            c[k], c[j] = c[j], c[k]
        end
        for _, id in ipairs(c) do
            local t = tech(view, id)
            if t ~= nil and t.producible and P.can_afford(view, memory, t.cost, 1, nil) then
                for _, p in ipairs(t.producers or {}) do
                    if U.count(p) > 0 then
                        found = t
                        break
                    end
                end
            end
            if found ~= nil then
                break
            end
        end
        if found == nil then
            return
        end
    end
    for _, r in ipairs(R.RES) do
        if (found.cost[r] or 0) >= view.stock[r] then
            return
        end
    end
    P.request_research(view, memory, found.id)
    for k, id in ipairs(rs.candidates) do
        if id == found.id then
            table.remove(rs.candidates, k)
            break
        end
    end
end

-- The simulation gives Fortresses their own class category. They
-- still need a citizen and a construction site to earn age credit.
local function built_by_citizens(t)
    for _, p in ipairs(t.producers or {}) do
        if p == C.citizen or p == C.female_citizen then return true end
    end
    return R.class_of(t.makes).building
end

-- ResearchCheapest(n): the cheapest affordable buildings that count toward the epoch and have a site (no town
-- centre, capitol, farm, settlement or granary; no dock without water), repeating the list when short; with none
-- affordable, the same without the cost. (With none at all the classic adds to the next epoch's SOL count itself:
-- not possible for a script, logged)
function P.meet_requirements(view, memory, n)
    local skip = {[C.town_center] = true, [C.capitol] = true, [C.farm] = true, [C.settlement] = true,
                  [C.granary] = true, [C.robotic_farm] = true}
    if memory.t.waterless then
        skip[C.dock] = true
        skip[C.navy_yard] = true
    end
    local list = ai.techs{epoch = view.epoch}
    local civ = CIV.state(memory)
    local first, stopped = 1, nil
    if civ.replace_sol and not P.temple_needed(memory) then
        -- The construction queue would immediately discard it again.
        skip[C.temple] = true
    end
    if civ.retry_sol and civ.sol_after then
        for i, t in ipairs(list) do
            if t.id == civ.sol_after then first = i + 1; break end
        end
    end
    civ.sol_after = nil
    local entries = {}
    local paused = false
    for pass = 1, 2 do
        for offset = 0, #list - 1 do
            local t = list[(first + offset - 1) % #list + 1]
            if t.makes ~= nil and not skip[t.makes] and t.counts_toward_epoch and t.kind ~= 4 and t.kind ~= 6
                and t.producible then   -- (ResearchManager::CanAfford adds the cost to the stock first)
                -- Shore and wall searches can spend a turn without a
                -- single find_site probe. Leave room for purchases and
                -- combat. Resume with this candidate if none fit yet.
                if G.over_share(780) then
                    stopped = list[(first + offset - 2) % #list + 1].id
                    paused = true
                    break
                end
                local x = B.find_site(view, memory, t.makes)
                if not stopped and R.site_budget_spent() then stopped = t.id end
                if x ~= nil then
                    local total = 0
                    if pass == 1 then
                        for _, r in ipairs(R.RES) do
                            total = total + (t.cost[r] or 0)
                        end
                    end
                    entries[#entries + 1] = {total = total, t = t}
                end
            end
        end
        if #entries > 0 or paused then
            break
        end
    end
    if #entries == 0 then
        -- A blocked site can use every probe on each review. Start
        -- after that candidate next time, wrapping to retry it too.
        civ.sol_after = stopped
        print(string.format("classic_lua sol none epoch=%d n=%d budget=%d after=%d", view.epoch, n,
            (paused or R.site_budget_spent()) and 1 or 0, stopped or -1))
        return false
    end
    table.sort(entries, function(a, b)
        if a.total ~= b.total then
            return a.total < b.total
        end
        return a.t.id < b.t.id
    end)
    local chosen, again = {}, false
    for _, e in ipairs(entries) do
        if #chosen >= n then
            break
        end
        if not e.t.researched then
            chosen[#chosen + 1] = e.t
        end
    end
    local m = 1
    while #chosen < n do
        chosen[#chosen + 1] = entries[m].t
        again = true
        m = m + 1
        if m > #entries then
            m = 1
        end
    end
    for _, t in ipairs(chosen) do
        if built_by_citizens(t) then
            local req = P.request_building(view, memory, t.makes, again, false)
            if req and view.era >= ERA.copper and advances_on_state(memory) then
                req.for_advance, req.sol_id = view.epoch + 1, t.id
            end
        else
            P.request_unit(view, memory, t.makes, 1)
        end
    end
    return true
end

function P.future_research(view, memory)
    local rs = RS.state(memory)
    for e = rs.epoch + 2, #rs.ids do
        if #rs.ids[e] > 0 then
            return true
        end
    end
    return false
end

-- Update: the first queued tech that starts (the candidates rebuilt on a new epoch); the random research when due
function P.research(view, memory)
    local rs = RS.state(memory)
    if not rs.started then
        local f = T.b(memory, "research_frequency") * T.research_frequency_modifier_k(memory) // 1000
        rs.next_time = view.time + f * 1000
        rs.started = true
    end
    refresh_candidates(view, rs)
    local done = false
    for e = 1, rs.epoch + 1 do
        if done then
            break
        end
        local list = rs.ids[e]
        for k = 1, #list do
            if try_research(view, memory, list[k]) then
                if is_epoch(memory, list[k]) then plan_granary(view, memory, rs, list[k]) end
                if rs.mining_request then rs.mining_request[list[k]] = nil end
                table.remove(list, k)
                done = true
                break
            end
        end
    end
    update_pending(memory, rs)
    if view.era >= ERA.bronze and view.time >= (rs.next_mining or 0) and U.hire_for_jobs(memory) then
        -- Check once per technology refresh. Leave five minutes between mining requests.
        local selected = choose_mining(view, memory, rs)
        rs.next_mining = view.time + (selected and 300000 or 30000)
    end
    if view.time > rs.next_time then
        choose_research(view, memory)
        local f = T.b(memory, "research_frequency") * T.research_frequency_modifier_k(memory) // 1000
        rs.next_time = view.time + f * 1000
    end
end

-- Civilization priorities
----------------------------------------------------------------------------------

-- ---------------------------------------------------------------------------------------------------------------
-- the epoch timer

-- the human players' latest epoch (GetMaxEpoch; ai.players shows the epoch where the UI does: the view's enemies
-- carry it). DEVIATION: the view's enemies' epochs stand for every human's
local function max_human_epoch(view)
    local m = 0
    local humans = {}
    for _, p in ipairs(ai.players()) do
        if p.human then
            humans[p.id] = true
        end
    end
    for _, e in ipairs(view.enemies or {}) do
        if humans[e.player] and (e.epoch or 0) > m then
            m = e.epoch
        end
    end
    return m
end

-- SetNextEpochAdvanceTime(t, actual): t itself, else a random delay of the epoch frequency (minutes) x its modifier,
-- with the catchup cheat lengthened when ahead of the humans and shortened behind (a quarter 3+ epochs behind)
function P.set_next_advance(view, memory, t, actual)
    local civ = CIV.state(memory)
    if actual then
        civ.next_advance = advances_on_state(memory) and 0 or t
        return
    end
    -- The original schedule shared a random stream with scouting,
    -- the opening and combat. Keep their draw order on existing maps.
    local b = memory.t.behavior
    local minutes_k = T.random(b.epoch_frequency_min * 1000, b.epoch_frequency_max * 1000)
    if advances_on_state(memory) then
        civ.next_advance = 0
        return
    end
    minutes_k = minutes_k * T.epoch_frequency_modifier_k(memory) // 1000
    if T.cheat(memory, "catchup") then
        local scale = b.epoch_advance_time_scale_k
        local m = max_human_epoch(view)
        if scale > 0 then
            if view.epoch > m then
                minutes_k = minutes_k * scale // 1000
            elseif view.epoch < m then
                minutes_k = minutes_k * 1000 // scale
            end
        end
        if m - view.era >= ERA.bronze then
            minutes_k = minutes_k // 4
        end
    end
    civ.next_advance = t + minutes_k * 60
end

-- New (AI_RESEARCH 8.85): the personality's epoch_pressure.safe_bonus is not applied. It brought the next advance
-- forward by 11 minutes whenever no stronger army was near; at a Stone Age start the port then held its food for the
-- Copper Age from minute 5 (2-46 on land, where the C++, under the port's first explorer, mostly ran without it)
local SAFE_BONUS = false

-- New (AI_RESEARCH 8.88): an enemy a whole epoch ahead makes the advance due now (the catchup cheat's rule, without
-- the cheat: the advance still pays its full cost). The owner reached the Bronze Age at 99 minutes; the port, at the
-- Copper Age since 71, waited for its epoch timer and stood in the Copper Age to the end
local CATCH_UP = true

-- AI_RESEARCH 8.98 lets a full army request the next epoch after ORDER_AFTER_MS.
-- The Prehistoric land opening uses town_ready instead.
-- The original trial used the shortcut from Stone onward. The epoch timer's early
-- start alone made it 6-21 minutes on Hard (measured: 16.9 to the Copper order, 15.6 to the Bronze one), while the
-- save itself, the whole cost kept once ordered (FULL_ONCE_ORDERED), took 10-11. Without the army rule the
-- epochs came as early but the army at the end was a third smaller and more games were close
local ORDER_AFTER_MS = 300000

function P.enemy_ahead(view)
    for _, e in ipairs(view.enemies or {}) do
        if (e.epoch or 0) > view.epoch then
            return true
        end
    end
    return false
end

-- EECPEpochPressure in thousandths: the Prehistoric's schedule (the game time over stone_span minutes), else the
-- elapsed share of the epoch timer; plus the safe bonus from the Stone Age while no stronger army is near (SAFE_BONUS)
function P.epoch_pressure_k(view, memory)
    local civ = CIV.state(memory)
    local p = memory.t.personality
    local bonus = 0
    if SAFE_BONUS and (p.safe_bonus_k or 0) > 0 and view.era >= ERA.stone and not P.army_threat(view, memory) then
        bonus = p.safe_bonus_k
    end
    if view.era <= ERA.prehistoric and (p.stone_span_k or 0) > 0 then
        return view.time * 1000 // (p.stone_span_k * 60) + bonus
    end
    local span = T.epoch_timer_span(memory)
    local left = civ.next_advance - view.time
    local pressure = 1000 - left * 1000 // span + bonus
    return pressure < 0 and 0 or pressure
end

-- The opening needs fishing in Stone and farms in Copper. A town
-- short on food jobs can start saving with fewer workers. The upper
-- thresholds keep a large town from waiting on a missing mine or an
-- army it is already struggling to replace.
function P.town_ready(view, memory, cost)
    if P.enemy_ahead(view) then return true, "behind" end
    local funded = true
    for _, r in ipairs(RES) do
        if view.stock[r] < (cost[r] or 0) then funded = false; break end
    end
    if funded then return true, "funded" end
    local land = U.workers(view, memory) - view.boats
    if view.era >= ERA.bronze then
        if D.home_under_attack(memory) then return false end
        -- An island can save while the last outposts are still hiring.
        -- Require two crews per metal, three on food and half the guard.
        if P.island_opening(memory) and view.era <= ERA.industrial then
            local crew = R.state(memory).lists
            local limit = T.b(memory, "mining_limit")
            if limit > 0 and #crew.gold >= 2 * limit and #crew.iron >= 2 * limit
                    and #crew.food >= 3 * limit
                    and view.army_count >= P.army_limit(view.population_cap, view.era) // 2 then
                return true, "island_mines"
            end
        end
        -- Staff productive jobs before banking the price. Leave room
        -- to hire spare builders while saving. With enough troops for
        -- a second force the town can save even when a mine goes quiet.
        -- A smaller army needs the income to cover every shortage.
        local target = P.land_target(P.wanted_citizens(view, memory), view.boats)
        if land < target - SPARE_CITIZENS then return false end
        local guard = P.army_limit(view.population_cap, view.era)
        if view.army_count >= 2 * guard then return true, "army" end
        if 2 * view.army_count < guard then return false end
        local minutes = T.by_difficulty(memory, 7, 10, 12)
        for _, r in ipairs(RES) do
            if view.stock[r] + minutes * (view.income[r] or 0) < (cost[r] or 0) then return false end
        end
        return true, "income"
    end
    local crew = R.state(memory).lists
    if view.era == ERA.prehistoric then
        return land >= math.min(P.free_workers(view, memory), T.by_difficulty(memory, 26, 22, 18)), "forage"
    end
    local miners = (view.stock.gold >= (cost.gold or 0) or #crew.gold >= 6)
        and (view.stock.iron >= (cost.iron or 0) or #crew.iron >= 6)
    -- Fishing supports a smaller land crew. Keep the ordinary
    -- escape conditions for a town that cannot fill its mines.
    if P.island_opening(memory) and not D.home_under_attack(memory) then
        if view.era == ERA.stone and land >= 32 and (view.boats >= 6 or land >= 44) then
            return true, "fish"
        end
        if view.era == ERA.copper and miners and land >= 54 and view.army_count >= 12 then
            return true, "island_guard"
        end
    end
    if view.era == ERA.stone then
        if land >= 32 and #crew.food <= R.OPENING_FOOD_WORKERS then return true, "food" end
        if land >= 72 then return true, "workers" end
        return land >= T.by_difficulty(memory, 64, 54, 48) and miners and view.army_count >= 10, "guard"
    end
    if land >= 115 then return true, "workers" end
    return land >= T.by_difficulty(memory, 95, 85, 75) and miners and view.army_count >= 22, "guard"
end

local function has_epoch_producer()
    return #R.of_type(C.town_center) > 0 or #R.of_type(C.capitol) > 0
end

local function still_advancing(id)
    for _, class in ipairs({C.town_center, C.capitol}) do
        for _, uid in ipairs(R.of_type(class)) do
            local u = R.unit(uid)
            if u then
                if u.producing == id then return true end
                for _, item in ipairs(u.queued or {}) do
                    if item == id then return true end
                end
            end
        end
    end
    return false
end

-- An interrupted order can finish after a replacement is requested.
-- Retire the unpaid copy and any duplicate age requests in old saves.
-- Leave ordinary research and the engine's paid queue alone.
local function clear_finished_advances(view, memory, rs)
    if not rs or not rs.pending then return end
    if rs.pending > view.epoch then
        local active = rs.ids and rs.ids[rs.pending]
        if not active or active[2] ~= rs.pending then return end
    end
    for age, list in ipairs(rs.ids) do
        if list[1] == age then
            local keep = age > view.epoch and 1 or 0
            local n = keep
            while list[n + 1] == age do n = n + 1 end
            local drop = n - keep
            if drop > 0 then
                local last = #list
                for i = keep + 1, last - drop do list[i] = list[i + drop] end
                for i = last, last - drop + 1, -1 do list[i] = nil end
                local e = ai.epoch(age)
                if e and not T.cheat(memory, "epochs") then P.remove_costs(memory, e.cost, drop) end
                print(string.format("classic_lua epoch.retired to=%d removed=%d", age, drop))
            end
        end
    end
    update_pending(memory, rs)
end

-- Other openings still use the personality's clock.
local function advance_due(view, memory, civ)
    local t = memory.t
    local due = civ.next_advance
    if not T.cheat(memory, "epochs") then
        local p = t.personality
        local early = (1000 - p.epoch_pressure_start_k) * T.epoch_timer_span(memory) // 1000
        due = due > early and due - early or 0
        if view.era <= ERA.prehistoric and (p.stone_span_k or 0) > 0 then
            due = p.epoch_pressure_start_k * p.stone_span_k * 60 // 1000
        end
        local bonus = 0
        if SAFE_BONUS and (p.safe_bonus_k or 0) > 0 and view.era >= ERA.stone and not P.army_threat(view, memory) then
            bonus = p.safe_bonus_k
        end
        if bonus > 0 then
            local sooner = bonus * ((view.era <= ERA.prehistoric and (p.stone_span_k or 0) > 0) and p.stone_span_k * 60
                or T.epoch_timer_span(memory) // 1000)
            due = due > sooner and due - sooner or 0
        end
    end
    if view.era >= ERA.stone and civ.epoch_t ~= nil and due > civ.epoch_t + ORDER_AFTER_MS
            and U.military(view, memory, false) * 1000 >= t.personality.standing_army_k * U.workers(view, memory) then
        -- A newly trained Stone party can briefly meet the army target
        -- before the first fight. Locking up the full Copper cost then
        -- can stop replacements through the entire next raid. Keep
        -- the normal timetable and enemy catch-up for this opening.
        if view.era ~= ERA.stone or not memory.spears or not U.hire_for_jobs(memory) then
            due = civ.epoch_t + ORDER_AFTER_MS
        end
    end
    return view.time >= due or CATCH_UP and P.enemy_ahead(view)
end

-- A ready town can commission missing buildings before requesting the
-- advance. The research queue still has to pay the actual price.
local function attempt_advance(view, memory)
    if view.epoch >= memory.t.epoch_end then return end
    local nxt = view.epoch + 1
    local e = ai.epoch(nxt)
    if not e then return end
    local civ = CIV.state(memory)
    local by_state = advances_on_state(memory)
    local ready, reason
    if by_state then
        ready, reason = P.town_ready(view, memory, e.cost)
        if not ready then return end
    elseif not advance_due(view, memory, civ) then
        return
    end
    local missing = e.required_sol - e.current_sol
    if missing > 0 then
        if memory.spears and view.era == ERA.copper then
            P.prepare_bronze(view, memory)
        end
        -- A site search may have exhausted this step's work allowance
        -- before reaching an available building. Resume on a fresh
        -- building review. Do not duplicate a successful request.
        if not civ.sol_requested and (by_state or civ.enabled_advance)
                and (not civ.retry_sol or civ.counts_checked) then
            local count = math.min(missing, civ.replace_sol or missing)
            local found = P.meet_requirements(view, memory, count)
            if found then civ.replace_sol = nil end
            if found and civ.retry_sol then
                print(string.format("classic_lua sol retry epoch=%d n=%d", view.epoch, count))
            end
            civ.sol_requested = found or not by_state
            civ.retry_sol = not civ.sol_requested or nil
        end
    elseif has_epoch_producer() then
        civ.sol_requested, civ.retry_sol, civ.sol_after = false, nil, nil
        civ.replace_sol = nil
        P.drop_units(view, memory, nxt)
        P.drop_buildings(view, memory, nxt)
        if T.cheat(memory, "catchup") and view.epoch > max_human_epoch(view) then
            P.set_next_advance(view, memory, view.time + 60000, true)
        else
            P.request_research(view, memory, e.id)
            civ.advancing = true
            if by_state then
                if view.era == ERA.stone and view.income_total then
                    -- Borrow for one round of replacement income per
                    -- resource. A food drought must not fund an endless
                    -- queue of fresh soldiers at the expense of farms.
                    local limit = {}
                    for _, r in ipairs(RES) do
                        limit[r] = view.income_total[r] + (e.cost[r] or 0)
                    end
                    memory.spears.save_at = limit
                end
                local crew = R.state(memory).lists
                print(string.format("classic_lua epoch.ready why=%s land=%d army=%d food=%d gold=%d iron=%d",
                    reason, U.workers(view, memory) - view.boats, view.army_count, #crew.food, #crew.gold, #crew.iron))
            end
            print(string.format("classic_lua epoch.advance from=%d to=%d t=%d", view.epoch, nxt, view.time // 1000))
        end
    end
end

-- CatchUpEpoch (the catchup cheat; the engine calls it when a human reaches an epoch): the next advance pulled
-- forward to now + a random 1-2 minutes (WW1) or the catch-up minutes, when the human is ahead
local function catch_up(view, memory)
    local civ = CIV.state(memory)
    if not T.cheat(memory, "catchup") then
        return
    end
    local m = max_human_epoch(view)
    if civ.human_epoch == nil then
        civ.human_epoch = m
    end
    if m <= civ.human_epoch then
        return
    end
    civ.human_epoch = m
    local b = memory.t.behavior
    local lo, hi
    if m == 9 then
        lo, hi = 60000, 120000
    else
        hi = b.epoch_catch_up_max * 60000
        lo = b.epoch_catch_up_min * 60000
        if memory.t.deathmatch then
            hi = hi * b.epoch_catch_up_deathmatch_k // 1000
        elseif memory.t.difficulty == 0 then
            hi = hi * b.epoch_catch_up_easy_k // 1000
        elseif memory.t.difficulty == 2 then
            hi = hi * b.epoch_catch_up_hard_k // 1000
        end
    end
    local at = T.random(lo, hi) + view.time
    if m > view.epoch and (civ.next_advance < view.time or civ.next_advance > at) then
        P.set_next_advance(view, memory, at, true)
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- CheckBuildingCounts: one building per units-per share of the units it serves, up to the maximum; military
-- buildings the difficulty's first count; no docks without water, no space docks off space maps, no airport before
-- the attacks started; the farms through their granary

-- the counts (AdjustUnitCount over the own units): a non-building counts for the farm, university, temple, hospital,
-- tower, space turret and priest tower; a non-citizen non-building for the building that trains it; a building (not
-- a farm or anti-air) for the anti-air
local function unit_counts(view, farm_type)
    local counts = {}
    for _, e in ipairs(T.COUNTED) do
        counts[e.key] = 0
    end
    local tree = U.tree(view)
    local population = {b_farm = true, b_university = true, b_temple = true, b_hospital = true, tower = true,
                        space_turret = true, b_priest_tower = true}
    -- Read the roster once. Scanning the whole player for each
    -- building class can exhaust the turn in a large town.
    local byType, plots = {}, 0
    for _, id in ipairs(ai.units{}) do
        local u = R.unit(id)
        if u ~= nil then
            byType[u.type] = (byType[u.type] or 0) + 1
            if u.type == farm_type and not u.built then plots = plots + 1 end
        end
    end
    for ty, n in pairs(byType) do
        local c = R.class_of(ty)
        if c.building then
            if ty ~= C.farm and ty ~= C.robotic_farm and ty ~= "b_aa10_gun_88mm" and ty ~= "b_aa13_missile_tower"
                and ty ~= "b_aa15_missile_tower" then
                counts.anti_air = counts.anti_air + n
            end
        else
            for k in pairs(population) do
                counts[k] = counts[k] + n
            end
            if ty ~= C.citizen and ty ~= C.female_citizen then
                local t = tree.byClass[ty]
                for _, p in ipairs(t ~= nil and t.producers or {}) do
                    if counts[p] ~= nil and R.class_of(p).building then
                        counts[p] = counts[p] + n
                    end
                end
            end
        end
    end
    return counts, byType, plots
end

local function check_building_counts(view, memory)
    local civ = CIV.state(memory)
    local t = memory.t
    if not civ.counts_enabled then
        return
    end
    local counts, owned, unfinished = unit_counts(view, civ.farm_type)
    local d = t.difficulty
    local b = t.behavior
    for _, e in ipairs(T.COUNTED) do
        local class = e.key
        if e.tower then
            class = T.guard(view)
        elseif e.anti_air then
            class = T.anti_air_class(view.era)
        elseif e.farm then
            class = civ.farm_type
        elseif e.space_turret then
            class = "b_space_turret"
        end
        local tech = class ~= nil and U.class_tech(view, class) or nil
        if tech ~= nil and not tech.obsolete and view.epoch >= tech.epoch and tech.available then
            local per = e.per ~= nil and b[e.per] or e.per_value
            local max = e.max ~= nil and b[e.max] or e.max_value
            if per ~= nil and per > 0 then
                local count = counts[e.key] or 0
                local wanted = (count + per - 1) // per
                if max > 0 and wanted > max then
                    wanted = max
                end
                if class == C.hospital and not t.deathmatch and wanted > 1 then
                    wanted = 1
                end
                if class == C.temple and wanted > 1 and not P.temple_needed(memory) then
                    wanted = 1
                end
                if class == C.dock and wanted > 2 and t.personality.coast_fishing then
                    wanted = 2
                end
                local have, other = owned[class] or 0, 0
                if e.farm then
                    if R.state(memory).uses_fishing then
                        have = wanted
                    else
                        have, other = have - unfinished, unfinished
                    end
                end
                local build = 0
                if e.military then
                    local first
                    if t.deathmatch then
                        first = T.by_difficulty(memory, b.min_military_buildings_easy_dm, b.min_military_buildings_medium_dm,
                            b.min_military_buildings_hard_dm)
                    else
                        first = T.by_difficulty(memory, b.min_military_buildings_easy, b.min_military_buildings_medium,
                            b.min_military_buildings_hard)
                    end
                    if have == 0 then
                        build = first
                    elseif have < wanted then
                        build = t.deathmatch and wanted - have or 1
                    end
                    if t.waterless and (class == C.dock or class == C.navy_yard) then
                        build = 0
                    end
                    if not t.space and class == C.space_dock then
                        build = 0
                    end
                    if class == C.airport and not memory.cp.attack_started then
                        build = 0
                    end
                else
                    if wanted > 0 and have < wanted then
                        build = 1
                    end
                    if not t.space and class == "b_space_turret" then
                        build = 0
                    end
                end
                -- New (AI_RESEARCH 8.99): only when the stock pays for it (the manager runs on wood or stone alone now:
                -- main.lua enable_managers); the farms' request is the granary
                if build > 0 then
                    local cost = U.cost(e.farm and other == 0 and C.granary or class)
                    for _, r in ipairs(R.RES) do
                        if (cost[r] or 0) > view.stock[r] then
                            build = 0
                        end
                    end
                end
                if build > 0 and not B.is_queued(memory, class) then
                    if e.farm and other == 0 then
                        if not B.is_queued(memory, C.granary) then
                            P.request_building(view, memory, C.granary, true, false)
                        end
                    else
                        for _ = 1, build do
                            P.request_building(view, memory, class, true, false)
                        end
                    end
                end
            end
        end
    end
    civ.counts_checked = true
end

-- ---------------------------------------------------------------------------------------------------------------

-- A recently hit tower may have nobody idle nearby. Give one local
-- worker a chance to repair it once the approach is clear. A death
-- ends that crew's job for this attack, even under continuous fire.
function P.repair_tower(view, memory, hit)
    local job = memory.tower_repair
    local b = job and R.unit(job.id)
    if job and (not b or b.player ~= memory.me or b.hp * 10 > b.hp_max * 9 or view.time - job.hit >= 90000) then
        memory.tower_repair, job = nil, nil
    end
    if hit and hit.hp * 10 <= hit.hp_max * 9 then
        if not job then
            b, job = hit, {id=hit.id}
            memory.tower_repair = job
        end
        if job.id == hit.id then job.hit = view.time end
    end
    if not job then return end
    if view.time < (job.check or 0) or b.hp * 5 < b.hp_max or G.over_share(820) then return end
    job.check = view.time + 8000
    local w = job.worker and R.unit(job.worker)
    if job.worker and (not w or w.player ~= memory.me) then return end
    local nearby = {}
    local scouts = memory.dispatch and memory.dispatch.scouts
    local boarding = require("classic_lua.ferry").busy_now
    for _, id in ipairs(ai.units{category="citizen", near={b.x,b.y,8}}) do
        local u = R.unit(id)
        if u and u.player == memory.me and not u.inside and d2(u.x,u.y,b.x,b.y) <= 8^2 then
            if u.target == b.id and (u.action == "build" or u.action == "move") then return end
            if (u.action == "gather" or u.action == "idle") and u.hp * 2 >= u.hp_max
                    and (not w or w.id == u.id) and not R.builder_busy(memory, u)
                    and not boarding[id] and not (scouts and scouts[id]) then
                nearby[#nearby+1] = u
            end
        end
    end
    local best = B.find_builder(memory, b.x, b.y, b.type, b, nearby)
    if best and P.send_crew(view, memory, {best.id}, ai.repair, b.id) == "ok" then
        job.worker, job.check = best.id, view.time + 20000
        B.used(best.id)
        print(string.format("classic_lua guard.mend tower=%d hp=%d worker=%d walk2=%d old=%s",
            b.id, b.hp, best.id, d2(best.x,best.y,b.x,b.y), best.action))
    end
end

-- Send idle citizens to damaged buildings on the same land. A guard
-- tower with an active repair request already has a local search.
local function repair_buildings(view, memory)
    local damaged = {}
    for _, id in ipairs(ai.units{category = "building"}) do
        local u = R.unit(id)
        if u ~= nil and u.hp_max ~= nil and u.hp_max > 0 and u.hp * 10 < u.hp_max * 8 and u.type ~= C.farm
            and u.type ~= C.robotic_farm and not u.pending then
            damaged[#damaged + 1] = u
        end
    end
    if #damaged == 0 then
        return
    end
    local workers = {}
    for _, id in ipairs(ai.units{category = "citizen", idle = true}) do
        local u = R.unit(id)
        if u ~= nil and u.inside == nil then
            workers[#workers + 1] = u
        end
    end
    for _, b in ipairs(damaged) do
        if #workers == 0 then
            break
        end
        local best, index = B.find_builder(memory, b.x, b.y, b.type, b, workers)
        if best and b.built and b.type:find("^b_guard_tower_")
                and (d2(best.x,best.y,b.x,b.y) > 16^2 or memory.tower_repair and memory.tower_repair.id == b.id) then
            best = nil
        end
        if best and P.send_crew(view, memory, {best.id}, ai.repair, b.id) == "ok" then
            table.remove(workers, index)
        end
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- the garrison and the fortress (ChooseGarrison / ChooseFortress / FillGarrison): a random settlement connected to the
-- town (early_town_centers limits promotions before Bronze except at active mines) filled with idle
-- citizens, its upgrade to a town centre; a random town centre into a capitol (not before the Bronze Age with
-- early_town_centers). On island and planets maps a town centre hires its garrison (citizens trained for the room)
-- and any available citizen fills it, a gatherer too

-- Repeated orders can strand most of a crew outside one blocked
-- entrance. Track each upgrade separately and reset on any progress.
local function promotion_trip(view, memory, u, room)
    if view.era < ERA.copper or not U.hire_for_jobs(memory) then return end
    local civ = CIV.state(memory)
    local key = u.type == C.town_center and "fortress_trip" or "settlement_trip"
    local trip = civ[key]
    if not trip or trip.id ~= u.id or trip.room ~= room then
        trip = {id = u.id, room = room, orders = 0, near = 0}
        civ[key] = trip
    end
    -- A distant crew can still be walking. Count only orders that
    -- start near the entrance as evidence of a blocked approach.
    if trip.near < 20 or view.time - trip.first < 120000 then return trip end
    -- Even a long walk to the only possible town takes priority.
    if u.type ~= C.town_center and #ai.units{type = C.town_center, built = true, limit = 1} == 0
            and #ai.units{type = C.capitol, built = true, limit = 1} == 0 then return trip end
    if not trip.retry then
        print(string.format("classic_lua promote.wait id=%d room=%d orders=%d first=%d", u.id, room, trip.orders, trip.first))
        trip.retry = view.time + 60000
    end
    return trip, view.time < trip.retry
end

local function exposed(memory, u)
    return R.danger_at(memory, u.x, u.y) or R.enemy_near(u.x, u.y)
end

local function release_settlement(civ)
    civ.garrison, civ.garrison_t, civ.settlement_crew = nil, nil, nil
end

-- Standard island openings must send real workers for every seat.
-- The legacy manifest permission is separate from difficulty cheats.
function P.garrison_grants(memory)
    return memory.t.fills_garrison and not P.island_opening(memory)
end

-- A grant can leave just one vacancy. Count accepted orders still
-- walking to this settlement before sending replacements. The goal
-- reports "garrison" without a target id, so keep the selected ids.
local function settlement_crew(civ, id, time)
    local crew = civ.settlement_crew
    if not crew or crew.site ~= id then return {site = id, ids = {}} end
    if crew.sent == time then return end
    for k = #crew.ids, 1, -1 do
        local c = R.unit(crew.ids[k])
        if not c or c.action ~= "garrison" then table.remove(crew.ids, k) end
    end
    return crew
end

-- Use the same route for reserving a mine and sending the actual
-- crew. A rejected dispatch can also cancel an existing reservation.
local function garrison_route(memory, c, u, id)
    if not D.can_join(c.id, "garrison", id) or R.clearing_exit(memory.rm, c)
            or not ai.reach(c.x, c.y, u.x, u.y) then return false end
    if not R.travel_clear(memory, c, u, "garrison", true) then return false, true end
    return true
end

local function local_crew(memory, u, id, room)
    local need = math.min(3, room)
    for _, worker in ipairs(ai.units{category="citizen", near={u.x, u.y, 16}}) do
        local c = R.unit(worker)
        if c and not c.inside and (c.action == "idle" or c.action == "gather" and (c.waiting or P.island_opening(memory)))
                and garrison_route(memory, c, u, id) then
            need = need - 1
            if need == 0 then return true end
        end
    end
    return false
end

local function fill_garrison(view, memory, id)
    local u = R.unit(id)
    if u == nil then
        return
    end
    local cls = R.class_of(u.type)
    local vacancies = (cls.garrison or 0) - (u.garrisoned or 0)
    local room = vacancies
    local crew
    if u.type == C.settlement then
        local civ = CIV.state(memory)
        if exposed(memory, u) then
            -- The two-second routing pass can outlive a safe choice.
            -- Release the hold on citizen training along with the site.
            release_settlement(civ)
            return
        end
        crew = settlement_crew(civ, id, view.time)
        if not crew then return end
        room = room - #crew.ids
    end
    if room <= 0 then
        return
    end
    local island = memory.t.island or memory.t.planets
    if island and u.type == C.town_center then
        -- (island and planets maps: a town centre hires its garrison - the citizens trained for the free room,
        -- at once when affordable, else requested; they fill it as they come out)
        if P.can_afford(view, memory, U.cost(C.citizen), room, C.citizen) then
            if issue(view, "promotion", ai.train, id, C.citizen, math.min(room, 5)) == "ok" then R.touch(id) end
        elseif not U.is_requested(memory, C.citizen) then
            P.request_unit(view, memory, C.citizen, room)
        end
    end
    local ids, blocked = {}, false
    local function can_enter(c)
        local ok, unsafe = garrison_route(memory, c, u, id)
        if unsafe then blocked = true end
        return ok
    end
    for _, cid in ipairs(ai.units{category = "citizen", near = {u.x, u.y, 60}}) do
        if #ids >= room then
            break
        end
        local c = R.unit(cid)
        -- (idle, or a gatherer waiting for room at its resource: kActionWaitForOpenPosition; on island and planets
        -- maps any available citizen, a gatherer too: IsCitizenAvailable)
        if c ~= nil and (c.action == "idle" or (c.action == "gather" and (c.waiting or island))) and c.inside == nil
                and can_enter(c) then
            ids[#ids + 1] = cid
        end
    end
    -- New (AI_RESEARCH 8.78): with the garrison cheat and no idle citizen, the nearest gatherer goes in, so the rest is
    -- topped up and the settlement becomes a town centre now. The C++'s gatherers often stand idle (its resource
    -- manager's free citizens), the port's seldom: it waited 5 more minutes for its second centre at late starts
    local grant_allowed = P.garrison_grants(memory) and ai.garrison_fill ~= nil
    if #ids == 0 and grant_allowed then
        for _, cid in ipairs(ai.units{category = "citizen", near = {u.x, u.y, 60}, limit = 8}) do
            local c = R.unit(cid)
            if c ~= nil and c.action == "gather" and c.inside == nil and can_enter(c) then
                ids[1] = cid
                break
            end
        end
    end
    if #ids == 0 and crew and blocked then release_settlement(memory.civ) end
    if #ids > 0 then
        -- Orders in flight reserve seats, but only arrivals count as
        -- progress. Otherwise each failed trip restarts the timeout.
        local trip, wait = promotion_trip(view, memory, u, vacancies)
        if wait then return end
        local status, reason, sent = P.send_crew(view, memory, ids, ai.garrison, id)
        if crew and reason == "unsafe_dispatch" then release_settlement(memory.civ) end
        if status ~= "ok" or sent == 0 then return end
        if crew then
            crew.sent = view.time
            for _, cid in ipairs(ids) do crew.ids[#crew.ids + 1] = cid end
            memory.civ.settlement_crew = crew
        end
        if trip then
            local lead = R.unit(ids[1])
            if lead and R.d2(lead.x, lead.y, u.x, u.y) <= 10 * 10 then
                trip.near = trip.near + 1
            end
            trip.orders = trip.orders + 1
            trip.first = trip.first or view.time
            if trip.retry then trip.retry = view.time + 60000 end
        end
        -- A partial receipt cannot identify who left their job. The
        -- next pass checks their live goals before reserving more room.
        if sent ~= #ids then return end
        local rm = R.state(memory)
        for _, cid in ipairs(ids) do
            R.remove_gatherer(rm, cid)
        end
    end
    -- the room left: AddGarrison(count + room) with no citizens (the classic's garrison cheat: the manifest's
    -- "fills_garrison"); a settlement filled becomes a town centre
    -- (only with citizens on their way: their arrival fills the garrison and starts the upgrade; with none the
    -- garrison would stand full with no one to finish it)
    if #ids > 0 and room > #ids and grant_allowed then
        -- The grant adds the existing count again. Leave space for
        -- the approaching citizens to trigger the upgrade.
        if (u.garrisoned or 0) > 0 and u.type == C.town_center and view.era >= ERA.bronze
                and U.hire_for_jobs(memory) then return end
        local grant = room - #ids
        if crew then grant = grant - (u.garrisoned or 0) end
        if grant > 0 then issue(view, "promotion", ai.garrison_fill, id, grant) end
    end
end

-- A Town Center pays a bonus on deliveries. Prefer a reachable
-- settlement beside the most active gold and iron miners. Keep the
-- usual random draw if its site ties for first, including no miners.
-- The search includes a mine two tiles across and four along.
local MINE_RANGE_SQ = 20 * 100 * 100  -- positions in hundredths of a tile

local function mine_site(view, candidates, original, minimum)
    if view.era < ERA.copper and not (minimum and view.era == ERA.stone) then return original end
    if #candidates < 2 and not minimum then return original end
    local mines = {}
    for _, kind in ipairs({"gold", "iron"}) do
        for _, id in ipairs(ai.resources{kind=kind}) do
            local n = R.gatherers(id)
            if n > 0 then
                local u = R.unit(id)
                if u and (u.amount or 0) > 0 then
                    mines[#mines + 1] = {x=u.px or u.x*100, y=u.py or u.y*100, miners=n}
                end
            end
        end
    end
    if #mines == 0 then return original end
    local best, score = original, 0
    for _, id in ipairs(candidates) do
        local u = R.unit(id)
        if u then
            local x, y = u.px or u.x*100, u.py or u.y*100
            local n = 0
            for _, mine in ipairs(mines) do
                if R.d2(x, y, mine.x, mine.y) <= MINE_RANGE_SQ then
                    n = n + mine.miners
                end
            end
            if n > score or (n == score and id == original) then best, score = id, n end
        end
    end
    if minimum then
        if not best or score < minimum then return end
        print(string.format("classic_lua town.copper store=%d workers=%d", best, score))
    elseif best ~= original then
        print(string.format("classic_lua town.mine store=%d workers=%d original=%d", best, score, original))
    end
    return best
end

local function choose_garrison(view, memory)
    local civ = CIV.state(memory)
    local previous = civ.garrison
    if civ.garrison ~= nil then
        local g = R.unit(civ.garrison)
        if g == nil or g.type ~= C.settlement then
            release_settlement(civ)
        else
            fill_garrison(view, memory, civ.garrison)
            if civ.garrison then return end
        end
    end
    -- a nomad/no-capitol start's only town is a settlement: fill it even while citizens are queued and without the
    -- workers a second centre would need (the settlement becomes the seat's town centre)
    local no_town = #ai.units{type = C.town_center, built = true} + #ai.units{type = C.capitol, built = true} == 0
    -- A paid promotion takes five workers off food just as we start
    -- saving for Stone. Never delay a townless player's only center.
    local grants = P.garrison_grants(memory)
    if memory.spears and not no_town and not grants and view.era == ERA.prehistoric then return end
    -- Requests include future ages. A job in that list can otherwise
    -- postpone every mine promotion while the town is growing.
    local hiring = not no_town and (U.is_requested(memory, C.citizen) or U.is_requested(memory, C.female_citizen))
    -- A working mine can take a real crew even with new hires due.
    -- Count workers on land. The normal routing checks still apply
    -- and only citizens who arrive contribute to a paid promotion.
    local grant = grants and ai.garrison_fill
    -- Don't empty the first island food crews for mining bonuses.
    -- The larger workforce also has to cover fishing losses and repairs.
    local islands = P.island_opening(memory)
    local ready = (hiring or not grants) and memory.spears and not no_town
        and view.era >= (islands and ERA.copper or ERA.stone) and view.era <= ERA.bronze
        and (islands or U.hire_for_jobs(memory)) and not D.home_under_attack(memory)
        and U.workers(view, memory) - view.boats >= (islands and 85 or 44)
    local paid = not grants and ready
    if hiring and not (ready and (paid or grant)) then return end
    local early = memory.t.personality.early_town_centers or 0
    local extra
    if early > 0 and view.era < ERA.bronze then
        local count = #ai.units{type = C.town_center} + #ai.units{type = C.capitol}
        if count >= early then
            -- In this opening each full mining crew can earn its own
            -- drop-off. Other starts can still earn one extra in Copper.
            local opening = memory.spears and (islands or U.hire_for_jobs(memory))
            if (count > early and not opening) or (view.era ~= ERA.copper and not (opening and view.era == ERA.stone))
                    or memory.t.deathmatch or D.home_under_attack(memory) then return end
            if not (paid or grant) then return end
            extra = T.b(memory, "mining_limit")
            if extra < 1 then return end
        end
    end
    local tx, ty = R.town(view)
    if tx == nil then
        -- the placement's town tile can stay unset after a landing: a settlement of its own is the town then
        local first = ai.units{type = C.settlement, built = true}[1]
        local u = first ~= nil and R.unit(first) or nil
        if u == nil then
            return
        end
        tx, ty = u.x, u.y
    end
    local candidates = {}
    for _, id in ipairs(ai.units{type = C.settlement, built = true}) do
        local u = R.unit(id)
        if id ~= previous and u ~= nil and ai.reach(u.x, u.y, tx, ty) and not exposed(memory, u) then
            candidates[#candidates + 1] = id
        end
    end
    if #candidates == 0 then
        return
    end
    -- Try the usual choice first. If the crew cannot approach safely,
    -- try the other sites without drawing again or rescanning the mines.
    local first
    if hiring and not extra then
        extra = T.b(memory, "mining_limit")
        if extra < 1 then return end
    end
    if extra then
        first = mine_site(view, candidates, nil, extra)
        if not first then return end
        candidates = {first}
    else
        first = mine_site(view, candidates, candidates[ai.random(1, #candidates)])
    end
    for k, id in ipairs(candidates) do
        if id == first then
            candidates[1], candidates[k] = id, candidates[1]
            break
        end
    end
    for k, id in ipairs(candidates) do
        if k > 1 and require("lib.groups").over_share(700) then return end
        local u = R.unit(id)
        local room = (R.class_of(C.settlement).garrison or 0) - (u.garrisoned or 0)
        -- A reservation pauses hiring. Require spare workers nearby
        -- before taking that pause for an additional paid promotion.
        if paid and extra and room > 0 and not local_crew(memory, u, id, room) then return end
        local needed = room * 5 // 2
        if not no_town and U.workers(view, memory) < needed
                and not P.can_afford(view, memory, U.cost(C.citizen), room, C.citizen) then
            return
        end
        civ.garrison = id
        civ.garrison_t = view.time
        fill_garrison(view, memory, id)
        if civ.garrison then return end
    end
end

local function choose_fortress(view, memory)
    local civ = CIV.state(memory)
    if civ.fortress ~= nil then
        local f = R.unit(civ.fortress)
        if f == nil or f.type ~= C.town_center then
            civ.fortress = nil
        else
            fill_garrison(view, memory, civ.fortress)
            return
        end
    end
    if U.is_requested(memory, C.citizen) or U.is_requested(memory, C.female_citizen) then
        return
    end
    if (memory.t.personality.early_town_centers or 0) > 0 and view.era < ERA.bronze then
        return
    end
    local candidates = ai.units{type = C.town_center, built = true}
    if #candidates == 0 then
        return
    end
    local id = candidates[ai.random(1, #candidates)]
    local u = R.unit(id)
    local room = (R.class_of(C.town_center).garrison or 0) - (u.garrisoned or 0)
    local needed = room * 5 // 2
    if U.workers(view, memory) < needed and not P.can_afford(view, memory, U.cost(C.citizen), room, C.citizen) then
        return
    end
    civ.fortress = id
    fill_garrison(view, memory, id)
end

-- QueueMoraleBuilding: a house by the first drop site whose morale is not full. DEVIATION: the morale effect's fill
-- is not readable; a drop site with fewer than 4 houses within 8 tiles counts as not full
local function queue_morale_building(view, memory)
    if B.is_queued(memory, C.house) then
        return
    end
    -- GetMoraleFill: the drop site's EEAEMoraleFromBuildings effect, (its level + the unfinished houses in its square)
    -- over its maximum level; only the town centre (dbareaeffect tc_morale_bonus_rng_10: 2 houses within 10 tiles)
    -- and the capitol (capitol_morale_bonus_rng_10: 4) carry one, so a settlement wants no houses. DEVIATION: the
    -- effect is not readable; the port counts the houses in the square (the level) from the data's numbers
    local MORALE = {[C.town_center] = 2, [C.capitol] = 4}
    for _, d in ipairs(R.drops(false)) do
        local du = R.unit(d.id)
        local max = du ~= nil and MORALE[du.type] or nil
        if d.built and max ~= nil then
            local houses = 0
            for _, id in ipairs(ai.units{type = C.house, near = {d.x, d.y, 15}}) do
                local h = R.unit(id)
                if h ~= nil and math.abs(h.x - d.x) <= 10 and math.abs(h.y - d.y) <= 10 then
                    houses = houses + 1
                end
            end
            if houses < max then
                local x, y = B.house_site(memory, d)
                if x ~= nil then
                    P.request_building(view, memory, C.house, true, false, x, y)
                    return
                end
            end
        end
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- Update

-- A single improvement covers every guard tower and follows the class
-- through paid line upgrades. The quote gives the next level,
-- including queued orders. Recheck it in case a purchase was cancelled.
function P.tower_range(view, civ)
    if view.time % 5000 >= 1000 then return end
    local class = T.guard(view)
    if not class then return end
    -- Low starts can pay for three towers or two towers and range.
    -- Protect the first three sites. Stop waiting in Copper or after
    -- 30 minutes so a town with few sites can improve the towers it has.
    -- Keep checking a purchase even if the player loses another tower.
    local need = not civ.tower_class and view.era < ERA.copper and view.time < 30 * 60000 and 3 or 1
    local towers = ai.units{type = class, built = true, limit = need}
    if #towers < need then return end
    local id = towers[1]
    local quote = ai.improve_cost(class, "range")
    if not quote then return end
    local available = quote.level >= 1 and quote.level <= quote.max
    if available then
        if view.line_cost and draws_on(view.stock, quote, 1, view.line_cost, 1000) then return end
        for _, res in ipairs(R.RES) do
            if view.stock[res] < quote[res] then return end
        end
    end
    local tower = R.unit(id)
    if not tower then return end
    if available or civ.tower_class ~= class or civ.tower_range ~= tower.range then
        civ.tower_class, civ.tower_range = class, tower.range
        print(string.format("classic_lua tower.stats class=%s id=%d range=%d level=%d max=%d",
            class, id, tower.range, quote.level, quote.max))
    end
    if available and issue(view, "tower", ai.improve, id, RANGE) == "ok" then
        print(string.format("classic_lua tower.range class=%s id=%d level=%d price=%d/%d/%d/%d/%d",
            class, id, quote.level, quote.food, quote.wood, quote.stone, quote.gold, quote.iron))
    end
end

-- Budget one Granary or one of its plots at a time. Count completed
-- jobs towards four full rings. Give the builders a turn before
-- spending the timber on the next military order.
local OPENING_PLOTS = 32
local function next_plot(view, memory, civ)
    if not memory.spears or view.era < ERA.copper or R.automatic_fields(memory)
            or not U.hire_for_jobs(memory) or R.state(memory).uses_fishing then return end
    if view.time >= (civ.next_plot or 0) then
        civ.next_plot = view.time + 15000
        local previous = civ.plot
        civ.plot = nil
        local count = #ai.units{type=C.farm, built=true, limit=OPENING_PLOTS}
        if count >= OPENING_PLOTS then return end
        local plots = R.farms(memory, false, 8)
        local class
        for _, f in ipairs(plots) do
            if f.hp == 1 then class = C.farm; break end
        end
        if not class and #plots == 0 and not U.has_unfinished(C.granary) then class = C.granary end
        local tech = class and U.class_tech(view, class)
        if not tech or not tech.producible or tech.obsolete then return end
        if not B.is_queued(memory, class) then P.request_building(view, memory, class, false, true) end
        if B.is_queued(memory, class) then
            civ.plot = class
            -- A blocked site or an unreachable builder cannot tie up
            -- the timber indefinitely. Only progress renews the hold.
            if previous ~= class or civ.plot_count ~= count then
                civ.plot_until = view.time + FIELD_BUDGET_MS
                civ.plot_count = count
            end
        end
    end
    if civ.plot and view.time < civ.plot_until and B.is_queued(memory, civ.plot) then
        return civ.plot, U.cost(civ.plot).wood or 0
    end
end

function P.prepare_age(view, memory, needs)
    if needs.stone then P.stone(view, memory) end
    local civ = CIV.state(memory)
    if not civ.first_done then
        -- the future research sentinel (dbtechtree 15020, the last epoch's): queued or requested at the start, it
        -- keeps a later epoch's request standing, which lets AttemptEpochAdvance run. Without the Space Age it is the
        -- time machine (14020), as in the original Empire Earth
        local s = ai.techs{id = 15020}[1] or ai.techs{id = 14020}[1]
        if s ~= nil then
            if s.makes ~= nil then
                if R.class_of(s.makes).building then
                    P.request_building(view, memory, s.makes, false, false)
                else
                    P.request_unit(view, memory, s.makes, 1)
                end
            else
                P.request_research(view, memory, s.id)
            end
        end
        local wanted = P.wanted_citizens(view, memory)
        P.add_costs(memory, U.ledger_cost(C.citizen), wanted)
        civ.first_done = true
    end
    view.granary_wood = granary_budget(view, memory, civ)
    view.field_class, view.field_wood = next_plot(view, memory, civ)
    if civ.schedule_advance then
        P.set_next_advance(view, memory, view.time, false)
        civ.epoch_t = view.time   -- The first wave of upgrades uses the time of arrival.
        civ.schedule_advance = false
    end
    catch_up(view, memory)
    clear_finished_advances(view, memory, memory.rs)
    -- An unpaid advance survives loss of the town. The research pass
    -- can start it at a new producer without reserving its cost again.
    -- Permission can reopen while a town is still producing the age.
    -- Retry only when no producer has the order left.
    if memory.rs and memory.rs.pending == view.epoch + 1 then
        civ.advancing = true
    elseif civ.advancing and (not has_epoch_producer() or ai.tech_allowed(view.epoch + 1)
            and not still_advancing(view.epoch + 1)) then
        print(string.format("classic_lua epoch.interrupted to=%d", view.epoch + 1))
        civ.advancing = false
        civ.schedule_advance = true
    end
end

function P.upkeep(view, memory)
    local civ = CIV.state(memory)
    if not civ.advancing and (advances_on_state(memory) or B.has_later_requests(view, memory) or P.future_research(view, memory)
            or P.future_units(view, memory) or view.epoch < max_human_epoch(view)) then
        attempt_advance(view, memory)
    end
    if civ.counts_checked then
        civ.counts_checked = false
        civ.last_count_check = view.time
    elseif civ.last_count_check == 0 or view.time - civ.last_count_check > 30000 then
        check_building_counts(view, memory)
    end
    if view.time >= civ.next_repair then
        repair_buildings(view, memory)
        civ.next_repair = view.time + 31000
    end
    local b = memory.t.behavior
    if view.time >= civ.next_garrison then
        if civ.next_garrison > 0 then
            choose_garrison(view, memory)
        end
        -- a nomad/no-capitol start's settlement is the only town: look again soon, not after the behaviour's five
        -- minutes (the first check runs before the bootstrap has built it)
        local no_town = #ai.units{type = C.town_center, built = true} + #ai.units{type = C.capitol, built = true} == 0
        -- A new mining crew can fill a site long before the ordinary
        -- promotion review. Keep any shorter scenario or first-town delay.
        local interval = no_town and 20000 or b.town_center_upgrade_timer * 60000
        if memory.spears and view.era >= ERA.stone and view.era < ERA.bronze
                and U.hire_for_jobs(memory) then
            interval = math.min(60000, interval)
        end
        civ.next_garrison = view.time + interval
    end
    -- UnitAdded: a new citizen heads for the garrison or the fortress being filled (DEVIATION: every 2 s the idle
    -- citizens go, as fill_garrison takes them)
    if (civ.garrison ~= nil or civ.fortress ~= nil) and view.time >= (civ.next_route or 0) then
        civ.next_route = view.time + 2000
        -- (ReleaseGarrison / ReleaseFortress: the building upgraded or gone)
        local g = civ.garrison ~= nil and R.unit(civ.garrison) or nil
        if g == nil or g.type ~= C.settlement then
            release_settlement(civ)
        end
        local f = civ.fortress ~= nil and R.unit(civ.fortress) or nil
        if f == nil or f.type ~= C.town_center then
            civ.fortress = nil
        end
        local held = civ.garrison ~= nil and civ.fortress ~= nil and (ai.random(0, 1) == 0 and civ.fortress or civ.garrison)
            or civ.garrison or civ.fortress
        if held ~= nil then
            fill_garrison(view, memory, held)
        end
    end
    if view.time >= civ.next_fortress then
        if civ.next_fortress > 0 then
            choose_fortress(view, memory)
        end
        civ.next_fortress = view.time + b.capitol_upgrade_timer * 60000
    end
    if civ.morale_enabled and view.time >= civ.next_morale then
        if civ.next_morale > 0 then
            queue_morale_building(view, memory)
        end
        civ.next_morale = view.time + 59000
    end
end

-- Slingers draw on wood and gold while the barracks spends food and
-- iron. Count fielded troops, paid trainees and unfilled requests once.
-- The normal purchase pass still protects buildings and the next age.
local function stone_support(view, memory, wanted)
    local sling = "arch02_slinger"
    local tech = U.class_tech(view, sling)
    if not tech or tech.obsolete or tech.epoch > view.epoch then return 0 end
    local cost = U.cost(sling)
    if view.stock.gold < (cost.gold or 0) or view.stock.wood < 60 + (cost.wood or 0) then return 0 end
    local waiting = U.state(memory).waiting
    local function ready(c)
        return U.count(c) + U.production(view, c) + (waiting[c] or 0)
    end
    local spears = ready(SPEAR)
    if spears < 4 then return 0 end
    local needed = math.min(wanted, spears // 2 - ready(sling))
    if needed <= 0 then return 0 end
    local before = waiting[sling] or 0
    P.request_unit(view, memory, sling, needed)
    -- A missing producer may have no available construction order.
    local added = (waiting[sling] or 0) - before
    if added > 0 then
        print(string.format("classic_lua stone.support spears=%d requested=%d slots=%d", spears, added, wanted))
    end
    return added
end

-- Keep the training queue supplied between strategic orders. A mission
-- or a paid trainee already satisfies one opening in this pipeline.
function P.replenish(view, memory)
    local name = memory.cp.favorite_land
    local ratio = memory.t.personality.standing_army_k or 0
    if not name or ratio <= 0 then return end
    local capacity = view.population_cap * (1000 - memory.t.behavior.citizen_percentage_k)
    local wanted = P.pipeline_need(U.workers(view, memory), ratio, (capacity + 999) // 1000,
        U.requested_military(memory), U.military_in_production_now(view))
    if wanted > 0 and name == SPEAR and view.era == ERA.stone
        and memory.spears and memory.spears.mixed and U.hire_for_jobs(memory) then
        wanted = wanted - stone_support(view, memory, wanted)
    end
    if wanted > 0 then P.request_unit(view, memory, name, wanted) end
end

-- Army improvements
----------------------------------------------------------------------------------

local ATTACK, HEALTH = 1, 9
local PRIMARY_STATS = {RANGE, ATTACK, HEALTH}

-- Buy at most one improvement per pass. The cost ceiling is 15% of
-- replacement cost, or 35% for the range of a siege battery.
function P.arm_main_force(view, memory, siege)
    local cp = memory.cp
    if not cp.improve_enabled or (memory.t.difficulty or 0) == 0 or view.era < ERA.copper
            or not U.hire_for_jobs(memory) or view.time < (cp.next_arm or 0) then return end
    cp.next_arm = view.time + 15000
    -- Catapults are soldiers too. Count the classes actually in service
    -- while a conversion is pending, separately from their escorts.
    local ids = ai.units{category="soldier"}
    if #ids < 3 then return end
    local types = ai.get(ids, {"type"}).type
    local counts, battery, line = {}, {n=0}, {n=0}
    for k, id in ipairs(ids) do
        local name = types[k]
        if name then
            counts[name] = (counts[name] or 0) + 1
            local group = siege[name] and battery or line
            if counts[name] > group.n then
                group.unit, group.class, group.n = id, name, counts[name]
            end
        end
    end
    local function improve(group)
        local unit, class, n = group.unit, group.class, group.n
        local value = sum_cost(U.cost(class)) * n
        local training = 2 * (U.cost(C.citizen).food or 0)
        for _, what in ipairs(PRIMARY_STATS) do
            local q = ai.improve_cost(class, what)
            local price = q and sum_cost(q) or 0
            local limit = group == battery and what == RANGE and 35 or 15
            if price > 0 and q.level >= 1 and q.level <= 2 and q.level <= q.max
                    and price * 100 <= value * limit and view.stock.food >= training + (q.food or 0)
                    and P.can_afford(view, memory, q, 1)
                    and issue(view, "upgrade", ai.improve, unit, what) == "ok" then
                print(string.format("classic_lua army.primary class=%s n=%d stat=%d level=%d cost=%d",
                    class, n, what, q.level, price))
                return true
            end
        end
    end
    if battery.n >= 3 and improve(battery) then return end
    if line.n >= 12 then improve(line) end
end

-- A class may have a quote for an attribute it cannot improve.
-- After a refusal with no price, try one first level of attack or
-- health. Value the improvement at 15% of the troops already fielded.
local function improve_line(view, unit, class, failed, list, count)
    local quote = ai.improve_cost(class, failed)
    if not quote or sum_cost(quote) ~= 0 then return false end
    local info = ai.class(class)
    if not info or info.category ~= "soldier" or not info.cost then return false end
    local used = {}
    for k = 1, count do used[list[k]] = true end
    local n = #ai.units{type = class}
    local limit = sum_cost(info.cost) * n * 15 // 100
    local citizen = ai.class(C.citizen)
    if not citizen or not citizen.cost then return false end
    for _, what in ipairs({ATTACK, HEALTH}) do
        local q = not used[what] and ai.improve_cost(class, what)
        if q and q.level == 1 and q.max >= 1 and sum_cost(q) > 0 and sum_cost(q) <= limit
                and view.stock.food >= 2 * citizen.cost.food + q.food then
            if issue(view, "upgrade", ai.improve, unit, what) ~= "ok" then return false end
            print(string.format("classic_lua army.upgrade class=%s units=%d attribute=%d replaced=%d price=%d limit=%d",
                class, n, what, failed, sum_cost(q), limit))
            return true
        end
    end
    return false
end

-- CreateGroup (MakePlan, PlaceSubGroups): a sub-group of the selection, its held units taken, its slots requested
-- through Personnel. Returns the group, or nil
-- GiveImprovements (MakePlan, with the improvements enabled, not on Easy): num_improved_unit_types random classes of
-- the selection, each with num_improved_attributes random improvements it can buy (the i-th bought up to i times).
-- DEVIATION: an improvement is ordered through an own unit of the class (ai.improve), so a class with none yet is
-- skipped
function P.improve_army(view, memory, sel)
    local b = memory.t.behavior
    if not memory.cp.improve_enabled or (memory.t.difficulty or 0) == 0 then
        return
    end
    local classes, seen, kept = {}, {}, 0
    for i, original in ipairs(sel.slots) do
        local counter = sel.counter_picks and sel.counter_picks[i] == original
        local name
        name, kept = line_slot(view, original, counter, kept)
        if not seen[name] then
            seen[name] = true
            classes[#classes + 1] = name
        end
    end
    for _, c in ipairs(sel.held) do
        if not seen[c.type] then
            seen[c.type] = true
            classes[#classes + 1] = c.type
        end
    end
    T.shuffle(classes)
    local bought = 0
    for j = 1, math.min(b.num_improved_unit_types or 0, #classes) do
        local unit = ai.units{type = classes[j], limit = 1}[1]
        if unit ~= nil then
            local list = {}
            for what = 0, 15 do
                if ai.improve_cost(classes[j], what) ~= nil then
                    list[#list + 1] = what
                end
            end
            T.shuffle(list)
            local count = math.min(b.num_improved_attributes or 0, #list)
            local extra = false
            for i = 1, count do
                for attempt = 1, i do
                    if issue(view, "upgrade", ai.improve, unit, list[i]) ~= "ok" then
                        if attempt == 1 and not extra and view.era >= ERA.copper and U.hire_for_jobs(memory)
                                and improve_line(view, unit, classes[j], list[i], list, count) then
                            extra = true
                            bought = bought + 1
                        end
                        break
                    end
                    bought = bought + 1
                end
            end
        end
    end
    if bought > 0 then
        print(string.format("classic_lua army.improve bought=%d", bought))
    end
end

-- Defense against artillery
----------------------------------------------------------------------------------

local MOUNTED, RANGED_REACH, SIEGE_RANGE = T.mounted, T.ranged_reach, T.siege_range
local SWORD_LINE = 4

local function near(u, x, y, r)
    return R.d2(u.x, u.y, x, y) <= r * r
end

local function siege_weapon(u)
    if u.category == "siege" then return true end
    if u.category ~= "soldier" then return false end
    local kind = R.class_of(u.type).ai_kind
    return kind == 0x14 or kind == 0x10
end

-- Prefer any normal replacement over drawing on the next age. If
-- artillery is already at home, allow one pair of melee riders per
-- epoch and leave enough food to replace two citizens.
local function relief_rank(view, memory, target, ranged, class, name)
    local cost = U.cost(name)
    if P.can_afford(view, memory, cost, 1, name) then
        return MOUNTED[class.family] and 3 or class.ai_kind == SWORD_LINE and 2 or 1
    end
    if ranged or view.era < ERA.bronze or memory.siege_pair_epoch == view.epoch
            or not MOUNTED[class.family] or (class.range or 0) >= RANGED_REACH
            or (target.range or 0) < RANGED_REACH or not near(target, view.town_x, view.town_y, 16) then return end
    local share, reserve = P.reserve_share(view, memory)
    if not reserve or share <= 0 then return end
    local stock = ai.stock()
    if stock.food < 100 + 2*(cost.food or 0) or stock.wood < 2*(cost.wood or 0)
            or stock.stone < 2*(cost.stone or 0) or stock.gold < 2*(cost.gold or 0)
            or stock.iron < 2*(cost.iron or 0) then return end
    return 0
end

-- At most two replacements and one ranged specialist every
-- 90 seconds, from idle producers within reach of the gun.
local function reinforce(view, memory, target, ranged)
    local timer = ranged and "siege_ranged" or "siege_relief"
    if view.time < (memory[timer] or 0) then return end
    memory[timer] = view.time + 6000
    local best, producer, priority, power
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k, tech = ai.class(c.type), U.class_tech(view, c.type)
            if k and k.domain == "land" and k.category == "soldier" and (k.speed or 0) > 0 and (k.attack or 0) > 0
                and (not ranged or (k.range or 0) >= RANGED_REACH)
                and (k.family == LANCER or not replace_line(view, c.type))
                and not siege_weapon(k) and not k.converts and not k.medic and tech and tech.producible and not tech.obsolete
                and ai.can_hurt(c.type, target.type) then
                local rank = relief_rank(view, memory, target, ranged, k, c.type)
                local score = k.attack * k.speed
                if rank and (not best or rank > priority or (rank == priority and score > power)) then
                    for _, b in ipairs(U.producers(view, c.type, true)) do
                        if b.queue == 0 and near(b, target.x, target.y, SIEGE_RANGE)
                                and ai.reach(b.x, b.y, target.x, target.y) then
                            best, producer, priority, power = c.type, b.id, rank, score
                            break
                        end
                    end
                end
            end
        end
    end
    if not best then return end
    local pair = priority == 0
    local count = (pair or not ranged and P.can_afford(view, memory, U.cost(best), 2, best)) and 2 or 1
    local code, _, n = issue(view, "emergency", ai.train, producer, best, count)
    if code == "ok" and (n or 0) > 0 then
        R.touch(producer)
        memory[timer] = view.time + 90000
        if pair then
            memory.siege_pair_epoch = view.epoch
            print(string.format("classic_lua siege.pair target=%d age=%d type=%s stable=%d n=%d",
                target.id, view.epoch, best, producer, n))
        else
            print(string.format("classic_lua siege.relief type=%s sent=%d", best, n))
        end
    end
end

function P.emergency(view, memory, needs)
    local hit = needs.artillery
    if not hit then return end
    if hit.ranged then
        if hit.unanswered then reinforce(view, memory, hit.target, true) end
    elseif hit.nearby < 4 then
        reinforce(view, memory, hit.target, false)
    end
end

-- Scouting
----------------------------------------------------------------------------------

local function scout_dog(view, memory)
    local ex, dog = memory.ex, "domestic_wolf"
    -- Pay for one scout per opening. A slow training queue must not
    -- trigger another order, and a dead dog should not drain the town.
    if ex.dog_time then return view.time - ex.dog_time < 120000 end
    local tech = U.class_tech(view, dog)
    if not tech or not tech.producible or tech.obsolete then return false end
    if U.in_production(view, dog) then return true end
    -- Keep enough food for the first batch of ten citizens and a
    -- replacement. A poorer start buys its scout after that batch.
    local food = U.cost(T.C.citizen).food or 0
    local price = U.cost(dog).food or 0
    if view.stock.food < price then return true end
    if view.stock.food < price + 11 * food and #ai.units{category = "citizen"} < 15 then return true end
    local towns = ai.units{type = {T.C.capitol, T.C.town_center}, built = true, limit = 1}
    if #towns == 0 then return false end
    local code, _, n = issue(view, "scout", ai.train, towns, dog, 1)
    if code == "ok" and (n or 0) > 0 then
        R.touch(towns[1])
        ex.dog_time = view.time
        print("classic_lua scout.train domestic_wolf")
        return true
    end
    return false
end

local function one_missing(view, memory, class)
    if class and not U.is_requested(memory, class) and not U.in_production(view, class) then
        P.request_unit(view, memory, class, 1)
        return true
    end
end

function P.scouting(view, memory, needs)
    if needs.opening_scout then scout_dog(view, memory) end
    for _, class in ipairs(needs.scouts or {}) do
        if one_missing(view, memory, class) then
            print(string.format("classic_lua explore.request %s", class))
        end
    end
end

-- Transport and naval support
----------------------------------------------------------------------------------

local function warship_class(view, empty_fleet)
    -- Comparing the fleet needs the live combat stats of every
    -- recruitable class. Leave the request open if the turn is full.
    if G.over_share(900) then return end
    local best, bs
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k = ai.class(c.type)
            if k ~= nil and k.domain == "sea" and k.category == "ship" and not k.is_transport and (k.attack or 0) > 0
                    and (k.speed or 0) > 0 then
                if empty_fleet and (U.is_requested(empty_fleet, c.type) or U.in_production(view, c.type)) then
                    return nil
                end
                local cost = 0
                for _, v in pairs(k.cost or {}) do
                    cost = cost + v
                end
                local score = (k.attack or 0) * (k.hp or 1) * 1000 // math.max(1, cost)
                if bs == nil or score > bs or (score == bs and c.type < best) then
                    best, bs = c.type, score
                end
            end
        end
    end
    return best
end

-- With no fleet there will never be a spare hull. Use a working
-- dock and the normal purchasing queue. A scout or fleet request
-- for another warship already covers this need.
local function search_ship(view, memory)
    if #ai.units{category="ship",limit=1} > 0 then return end
    local name = warship_class(view, memory)
    if not name or #U.producers(view, name, true) == 0 then return end
    P.request_unit(view, memory, name, 1)
    if U.is_requested(memory, name) then
        memory.ex.patrol = name
        print(string.format("classic_lua sweep.order class=%s", name))
    end
end

-- Air cover for carriers, independent of transport demand.
local FIGHTERS = {"a_carrierfighter11_corsair1", "a_carrierfighter12_f_14", "a_carrierfighter13_avenger"}

local function carrier_fighters(view, memory, capacity)
    local t, b = memory.t, memory.t.behavior
    if view.era >= ERA.atomic_ww2 and capacity > 0 then
        local wanted
        if t.deathmatch then
            wanted = T.by_difficulty(memory, b.carrier_fighters_dm_easy, b.carrier_fighters_dm_medium,
                b.carrier_fighters_dm_hard)
        else
            wanted = T.by_difficulty(memory, b.carrier_fighters_easy, b.carrier_fighters_medium,
                b.carrier_fighters_hard)
        end
        -- All three carrier fighters take one berth. Hard Deathmatch asks
        -- for twenty aircraft even when the only carrier can hold fifteen.
        wanted = math.min(wanted or 0, capacity) - #ai.units{type = FIGHTERS}
        for _, name in ipairs(FIGHTERS) do
            wanted = wanted - (U.state(memory).waiting[name] or 0) - U.production(view, name)
        end
        if wanted > 0 then
            local class = view.era == ERA.atomic_ww2 and "a_carrierfighter11_corsair1"
                or view.era == ERA.atomic_modern and "a_carrierfighter12_f_14" or "a_carrierfighter13_avenger"
            P.request_unit(view, memory, class, wanted)
        end
    end
end

function P.shipping(view, memory, needs)
    if needs.water_scout then search_ship(view, memory) end
    -- One transport can satisfy several reports. Never issue a separate
    -- order from each group, raid or worker stranded this step.
    if needs.crossing or needs.stranded or needs.landing then
        local class = require("classic_lua.ferry").transport_class(view)
        local limit = needs.crossing and math.huge or needs.stranded and 4 or 3
        if class and #ai.units{type=class} < limit then one_missing(view, memory, class) end
    end
    local f = needs.fleet
    if f and f.have < f.size and view.time - (f.state.req_t or 0) >= 20000 then
        if one_missing(view, memory, warship_class(view)) then f.state.req_t = view.time end
    end
    if needs.deck_capacity then carrier_fighters(view, memory, needs.deck_capacity) end
    if needs.space_docks then
        local name = C.space_carrier
        local carriers = U.count(name) + (U.state(memory).waiting[name] or 0) + U.production(view, name)
        if carriers < math.min(4, needs.space_docks) then P.request_unit(view, memory, name, 1) end
    end
end

local ICBM = "cp_icbm"                      -- kUnitTypeCpICBM: it sits in its missile base
local AMB = "n14_anti_missile_battery"      -- kUnitType14AntiMissileBattery

function P.missile_defense(view, memory, needs)
    if not needs.missiles then return end
    local waiting = U.state(memory).waiting
    local t = U.class_tech(view, AMB)
    if t ~= nil and t.available and not t.obsolete and view.epoch >= (t.epoch or 0) then
        local towns = #ai.units{type = C.settlement} + #ai.units{type = C.town_center} + #ai.units{type = "b_capitol"}
        local n = #ai.units{type = AMB} + (waiting[AMB] or 0)
        if n > 10 then
            -- EEAIFOAMBToKill: the batteries past 10, those with the most batteries and fewest town centres within
            -- 4 tiles first
            local list = {}
            for _, id in ipairs(ai.units{type = AMB}) do
                local u = R.unit(id)
                if u ~= nil then
                    local score = #ai.units{type = AMB, near = {u.x, u.y, 4}} - 1
                        - #ai.units{type = C.town_center, near = {u.x, u.y, 4}}
                    list[#list + 1] = {id = id, score = score}
                end
            end
            table.sort(list, function(p, q)
                if p.score ~= q.score then
                    return p.score > q.score
                end
                return p.id < q.id
            end)
            local kill = {}
            for k = 1, math.min(n - 10, #list) do
                kill[#kill + 1] = list[k].id
            end
            if #kill > 0 then
                issue(view, "retire", ai.delete, kill)
            end
        elseif n == 0 or (n < towns and n + 1 < 10) then
            P.request_unit(view, memory, AMB, 1)
        end
    end
    local it = U.class_tech(view, ICBM)
    if it ~= nil and it.available and not it.obsolete and view.epoch >= (it.epoch or 0) then
        if needs.missiles + (waiting[ICBM] or 0) < 1 and not U.in_production(view, ICBM) then
            P.request_unit(view, memory, ICBM, 1)
        end
    end
end

-- Population space
----------------------------------------------------------------------------------

-- KillUnitsForMilitary (EECPPersonnel::Update, every 30 s) through ChooseUnitsToKill: the citizens over the citizen
-- share of the population limit (GetCitizenSurplus: the citizens and boats, own and asked for, against
-- ceil(limit x citizen_percentage)) are deleted, the idle first (10070), then the waiting gatherers (10060) and the
-- gatherers (10000) by their resource (wood 40, stone 30, iron 20, gold 15, food 10). The transports' rule (5 more
-- at the limit with too few transports): NOT STARTED (the transports)
local KILL_MS = 30000
local KILL_SCORE = {wood = 40, stone = 30, iron = 20, gold = 15, food = 10}

local function kill_for_military(view, memory)
    local a = memory.army
    if view.time < (a.next_kill or 0) then
        return
    end
    a.next_kill = view.time + KILL_MS
    local cap = view.population_cap
    -- The worker share reserves room for the army. With empty
    -- population slots there is no reason to delete a worker.
    if cap <= 0 or (memory.t.personality.demand_split and view.population < cap) then
        return
    end
    local ids = ai.units{category = "citizen"}
    for _, id in ipairs(ai.units{category = "boat"}) do
        ids[#ids + 1] = id
    end
    local um = U.state(memory)
    local asked = 0
    for _, c in ipairs({C.citizen, C.female_citizen}) do
        asked = asked + (um.waiting[c] or 0)
    end
    local surplus = #ids + asked - (cap * worker_share(view, memory) + 999) // 1000
    if surplus <= 0 or #ids == 0 then
        return
    end
    local cols = ai.get(ids, {"action", "gathers", "waiting", "inside", "category"})
    local list = {}
    for k = 1, #ids do
        if cols.action[k] ~= nil and cols.inside[k] == nil then
            local score = 10000
            if cols.action[k] == "idle" then
                score = 10070
            elseif cols.action[k] == "gather" then
                if cols.waiting[k] then
                    score = 10060
                end
                score = score + (KILL_SCORE[cols.gathers[k] or ""] or 0)
            end
            list[#list + 1] = {id = ids[k], score = score}
        end
    end
    table.sort(list, function(p, q)
        if p.score ~= q.score then
            return p.score > q.score
        end
        return p.id < q.id
    end)
    local kill = {}
    for k = 1, math.min(surplus, #list) do
        kill[#kill + 1] = list[k].id
    end
    if #kill > 0 then
        issue(view, "retire", ai.delete, kill)
        print(string.format("classic_lua army.kill citizens=%d surplus=%d", #kill, surplus))
    end
end

function P.population(view, memory)
    if not memory.army then return end
    kill_for_military(view, memory)
end

return P
