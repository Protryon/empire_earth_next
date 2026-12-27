-- Classic's Prehistoric land opening with either kind of drop site.
-- Start on two nearby patches, pay for Stone and leave wood for fishing.
-- Placement uses the seat's resource map. See docs/Ai/CLASSIC_SPEAR_OPENING.md.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = T.C
local M = {}

local SPEAR = "inf02_spearman"
local BOATS = 9

function M.start(view, memory)
    local t = memory.t
    if view.era ~= ERA.prehistoric or t.era_end < ERA.stone or t.island or t.planets or t.deathmatch or not t.personality.demand_split
        or #R.of_type(C.capitol) == 0 then
        return
    end
    -- Stone unlocks the Spearman. The normal production queue charges the
    -- player's actual price, with or without civilization bonuses.
    if U.class_tech(view, SPEAR) then
        memory.spears = {}
        print("classic_lua opening.spears")
    end
end

function M.stone(view, memory)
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
        local replaced = spare > 0 and U.cancel_request(memory, club, spare) or 0
        local count = math.max(3, replaced)
        U.request(view, memory, SPEAR, count)
        print(string.format("classic_lua stone.spears count=%d replaced=%d", count, replaced))
    end
end

-- Postpone requests that compete for the first two drop sites' builders
-- and wood. A tower still covers the opening workforce.
function M.defer(view, memory, class)
    if class == C.temple then return true end
    if class == C.barracks then return U.workers(view, memory) < 12 end
    if class == T.tower_class(view.era) then
        return U.workers(view, memory) < 10 or #ai.units{type = class} > 0
    end
    return false
end

-- Leave room for a dock and the first fleet while the coast is scouted.
-- Time out even without a viable fishing site.
function M.save_wood(view, memory, class)
    local stone = memory.spears.stone
    return stone and not memory.t.waterless and view.time - stone < 300000 and view.stock.wood < 650
        and (class == C.temple or class == C.archery_range or class == C.town_center or class == C.settlement or class == C.house)
end

function M.wanted(n)
    local wood = math.max(0, math.min(6, (n - 7) // 2))
    local iron = math.max(0, math.min(4, (n - 11) // 4))
    return {food = n - wood - iron, wood = wood, stone = 0, gold = 0, iron = iron}
end

-- With room for only one or two crews on food, extra citizens usually
-- end up cutting wood. Bank the food for Stone when wood is plentiful.
function M.free_workers(view, memory)
    if view.stock.wood >= 400 and #R.state(memory).lists.food <= 12 then return 20 end
    return 30
end

-- Once Bronze is due, a single missing building can leave the army
-- spending the wood it needs for many minutes. Give the university one
-- short opportunity, retaining the usual tech, site and budget checks.
function M.prepare_bronze(view, memory)
    local plan = memory.spears
    if plan.university_until or view.threat_strength ~= 0 or #R.of_type(C.university) > 0 then return end
    local tech = U.class_tech(view, C.university)
    if tech and tech.producible and not tech.researched and tech.counts_toward_epoch then
        require("classic_lua.build").queue(view, memory, C.university, false, true)
        plan.university_until = view.time + 300000
        print("classic_lua bronze.university")
    end
end

function M.save_materials(view, memory, class, cost, n)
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

-- Find the first two patches. Once the initial builders are working,
-- keep looking for a safe iron mine inside the claim.
local function scout(view, memory, idle)
    local plan = memory.spears
    if #idle == 0 or view.time >= 480000 or view.time < (plan.next_scout or 0) then return end
    local rm = R.state(memory)
    local patches = 0
    for _, c in ipairs(rm.centres) do
        local u = c.active and R.find_resource_unit(c, "food")
        if u and u.type == C.forage_bush then
            patches = patches + 1
            if patches >= 2 then
                if view.time < 150000 or #rm.lists.iron > 0
                    or R.find_resource_target(view, memory, "iron", idle[1], false, true) then return end
                break
            end
        end
    end
    local tx, ty = R.town(view)
    if not tx then return end
    local who = idle[1]
    local tile = ai.tile(who.x, who.y)
    local x, y = ai.unexplored(tx, ty, {land = tile and tile.continent or 0, grid = 4})
    if x and R.d2(x, y, tx, ty) <= 144 and not R.enemy_near(x, y) and not R.danger_at(memory, x, y)
        and (not memory.dispatch or not require("classic_lua.dispatch").home_under_attack(memory)
            and R.travel_clear(memory, who, {x=x,y=y}, "scout", true))
        and ai.move({who.id}, x, y) == "ok" then
        R.touch(who.id)
        who.action = "move"
        table.remove(idle, 1)
        plan.next_scout = view.time + 12000
        print(string.format("classic_lua home.scout x=%d y=%d", x, y))
    end
end

-- Hunters can follow the next animal after the first kill. A crew
-- that can handle a hippo cannot afford to provoke nearby elephants.
local HUNT_ATTACK = 8
local function dangerous_herd(target)
    for _, id in ipairs(ai.resources{kind = "food", near = {target.x, target.y, 6}}) do
        local u = R.unit(id)
        if u and (u.amount or 0) > 0 then
            local c = R.class_of(u.type)
            if c.family == 0x11 and (c.attack or 0) > HUNT_ATTACK then return true end
        end
    end
    return false
end

-- The ordinary lone hunter skips animals that can fight back. Only send
-- a full crew, near storage and within the home perimeter.
local function game_near_home(view, memory)
    local tx, ty = R.town(view)
    if not tx then return end
    local target, best
    for _, id in ipairs(ai.resources{kind = "food", near = {tx, ty, 12}}) do
        local u = R.unit(id)
        if u and u.type ~= C.forage_bush and u.type ~= C.fish and (u.amount or 0) >= 100 then
            local c = R.class_of(u.type)
            local d = R.d2(tx, ty, u.x, u.y)
            if c.family == 0x11 and (c.attack or 0) > 0 and c.attack <= HUNT_ATTACK and R.gatherers(id) == 0
                and d <= 144 and (not best or d < best or (d == best and id < target.id))
                and R.drop_near(u.x, u.y, 8, false) and not R.danger_at(memory, u.x, u.y)
                and not R.herd_banned(memory, u.x, u.y) and not R.enemy_near(u.x, u.y)
                and not dangerous_herd(u) then
                target, best = u, d
            end
        end
    end
    return target
end

local CREW = 6

function M.home(view, memory, ids, records, idle)
    scout(view, memory, idle)
    local plan = memory.spears
    if #ids < 18 or #R.state(memory).lists.food >= 21 or view.time < (plan.next_hunt or 0) then return end
    plan.next_hunt = view.time + 20000
    local target = game_near_home(view, memory)
    if not target then return end
    local crew = {}
    local ferry = require("classic_lua.ferry")
    for _, id in ipairs(ids) do
        local u = records[id]
        if u and u.category == "citizen" and not u.inside
            and (u.action == "idle" or (u.action == "gather" and u.gathers ~= "food"))
            and R.d2(u.x, u.y, target.x, target.y) < 18 * 18 and not ferry.busy(memory, id)
            and ai.reach(u.x, u.y, target.x, target.y) and not R.tower_risk(memory, u, target) then
            crew[#crew + 1] = u
        end
    end
    if #crew < CREW then return end
    table.sort(crew, function(a, b)
        local da, db = R.d2(a.x, a.y, target.x, target.y), R.d2(b.x, b.y, target.x, target.y)
        if da ~= db then return da < db end
        return a.id < b.id
    end)
    local sent, count = {}, 0
    for i = 1, CREW do
        local id = crew[i].id
        if R.send_to_gather(memory, id, target) then
            sent[id] = true
            count = count + 1
        end
    end
    for i = #idle, 1, -1 do
        if sent[idle[i].id] then table.remove(idle, i) end
    end
    plan.next_hunt = view.time + 60000
    print(string.format("classic_lua home.hunt kind=%s x=%d y=%d sent=%d", target.type, target.x, target.y, count))
end

-- A boat fishing beside its dock can occupy the only launch
-- channel. Let it explore briefly, once, if the next boat has
-- spent far longer in production than it should.
local function clear_launch(view, plan)
    local waiting = plan.launch
    if waiting and waiting.resume then return end
    plan.launch = nil
    if view.boats ~= 1 or view.population + 2 >= view.population_cap then return end
    local name = T.fishing_boat_class(view.era)
    local id = ai.units{type = name}[1]
    local boat = id and ai.unit(id)
    if not boat or boat.action ~= "gather" then return end
    local dock = R.nearest_dock(boat)
    if not dock or R.d2(boat.x, boat.y, dock.x, dock.y) > 36 then return end
    local tech = U.class_tech(view, name)
    if not tech or dock.producing ~= tech.id then return end
    if not waiting or waiting.dock ~= dock.id or waiting.boat ~= id then
        plan.launch = {dock = dock.id, boat = id, since = view.time}
        return
    end
    plan.launch = waiting
    if view.time - waiting.since < 180000 then return end
    print(string.format("classic_lua dock.berth dock=%d x=%d y=%d boat=%d bx=%d by=%d queue=%d target=%d since=%d",
        dock.id, dock.x, dock.y, id, boat.x, boat.y, dock.queue, boat.target or -1, waiting.since))
    if ai.explore({id}) == "ok" then
        waiting.resume = waiting.since + 195000
        R.touch(id)
    else
        waiting.resume = view.time
    end
end

-- Coast demand is two boats per known fish. Allow a third in the first
-- fleet, in batches of three even if there are no idle land workers.
function M.boats(view, memory, coast)
    local plan = memory.spears
    if view.time < (plan.next_boats or 0) then return end
    plan.next_boats = view.time + 10000
    clear_launch(view, plan)
    local wanted = math.min(BOATS, coast(view, memory) * 3 // 2)
    if wanted == 0 or #ai.units{type = C.dock, built = true} == 0 then return end
    local boat = T.fishing_boat_class(view.era)
    local n = wanted - view.boats
    if n > 0 and not U.is_requested(memory, boat) and not U.in_production(view, boat) then
        U.request(view, memory, boat, math.min(3, n))
    end
end

function M.first_boats(view, class)
    return class == T.fishing_boat_class(view.era) and view.boats < BOATS
end

return M
