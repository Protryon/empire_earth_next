-- Opening assignments, scouting and clearing the dock launch area.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = T.C
local M = {}

local SPEAR = "inf02_spearman"

function M.start(view, memory)
    local t = memory.t
    -- Island towns also need food to unlock the dock. Keep the
    -- island economy's own fishing, ferry and hiring rules.
    if view.era ~= ERA.prehistoric or t.era_end < ERA.stone or t.planets or t.deathmatch or not t.personality.demand_split
        or #R.of_type(C.capitol) == 0 then
        return
    end
    -- Stone unlocks the Spearman. The normal production queue charges the
    -- player's actual price, with or without civilization bonuses.
    if U.class_tech(view, SPEAR) then
        -- When wood is scarce, a range can compete with the first
        -- fishing boats. Keep the existing replenishment choice.
        memory.spears = {mixed = view.stock.wood >= T.FLEET_WOOD}
        print("classic_lua opening.spears")
    end
end

local CREW, HUNT_FOOD_LIMIT = 6, 21

function M.wanted(n, opening_food)
    -- A hunt still needs six non-food workers. Until the town can
    -- spare a crew alongside a full food shift, keep the usual split.
    local help = opening_food and n >= HUNT_FOOD_LIMIT + CREW
    local wood = math.max(0, math.min(help and 2 or 6, (n - 7) // 2))
    local iron = math.max(0, math.min(4, (n - 11) // 4))
    return {food = n - wood - iron, wood = wood, stone = 0, gold = 0, iron = iron}
end

-- After the normal iron search, try to get past two forage crews.
-- Track the stall even on reviews when everyone already has a job.
local function food_search(view, rm, plan)
    if not R.food_limited(view, rm) then
        plan.food_check = nil
        return false
    end
    plan.food_check = plan.food_check or view.time + 180000
    return view.time >= plan.food_check and #rm.lists.food == R.OPENING_FOOD_WORKERS
        and (plan.food_searches or 0) < 2
end

-- No berries in sight and nobody gathering food. Check different parts
-- of the fog once, keeping at least one idle worker for the town.
local function search_for_food(memory, idle, tx, ty, land, x, y)
    local D = require("classic_lua.dispatch")
    local skip = {{x, y}}
    while #skip < 4 and #idle > 1 do
        local worker = idle[1]
        if worker.action ~= "idle" or not D.can_join(worker.id, "scout") then break end
        local gx, gy = ai.unexplored(tx, ty, {land=land, grid=4, away=skip[1], skip=skip})
        if not gx or R.d2(gx, gy, tx, ty) > 144 or R.enemy_near(gx, gy)
            or R.danger_at(memory, gx, gy)
            or not R.travel_clear(memory, worker, {x=gx, y=gy}, "scout", true)
            or not ai.reach(worker.x, worker.y, gx, gy) then break end
        local ids = {worker.id}
        if ai.move(ids, gx, gy) ~= "ok" then break end
        D.claim_crew(ids, "scout")
        R.touch(worker.id)
        worker.action = "move"
        table.remove(idle, 1)
        skip[#skip + 1] = {gx, gy}
        print(string.format("classic_lua scout.split scout=%d x=%d y=%d", worker.id, gx, gy))
    end
end

-- Find the first two patches, then a safe iron mine inside the claim.
local function scout(view, memory, idle)
    local plan = memory.spears
    if view.time >= 900000 then return end
    local rm = R.state(memory)
    local food = view.time >= 480000
    if food and not food_search(view, rm, plan) then return end
    if #idle == 0 or view.time < (plan.next_scout or 0) then return end
    if food and #R.find_mines(view, memory, 1, true) > 0 then return end
    local patches = 0
    for _, c in ipairs(rm.centres) do
        local u = c.active and R.find_resource_unit(c, "food")
        if u and u.type == C.forage_bush then
            patches = patches + 1
            if food and patches >= 3 then return end
            if not food and patches >= 2 then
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
    if x and R.d2(x, y, tx, ty) <= (food and 256 or 144) and not R.enemy_near(x, y) and not R.danger_at(memory, x, y)
        and (not memory.dispatch or not require("classic_lua.dispatch").home_under_attack(memory)
            and R.travel_clear(memory, who, {x=x,y=y}, "scout", true))
        and ai.move({who.id}, x, y) == "ok" then
        R.touch(who.id)
        who.action = "move"
        table.remove(idle, 1)
        if food then plan.food_searches = (plan.food_searches or 0) + 1 end
        plan.next_scout = view.time + (food and 45000 or 12000)
        print(string.format("classic_lua home.scout x=%d y=%d", x, y))
        if not food and patches == 0 and #rm.lists.food == 0 and not plan.searched
            and #idle > 1 and U.hire_for_jobs(memory) then
            plan.searched = true
            search_for_food(memory, idle, tx, ty, tile and tile.continent or 0, x, y)
        end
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

function M.home(view, memory, ids, records, idle)
    scout(view, memory, idle)
    local plan = memory.spears
    if #ids < 18 or #R.state(memory).lists.food >= HUNT_FOOD_LIMIT or view.time < (plan.next_hunt or 0) then return end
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
    local name = T.boat(view)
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

M.clear_launch = clear_launch

return M
