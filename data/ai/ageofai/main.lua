-- Age of AI: a Lua port of Grille's "Empire Earth: Age of AI" (GPL-3.0; UPSTREAM in this folder names the upstream
-- commit, the per-file map and the licence; docs/AI_RESEARCH.md has the bench). require("ageofai.main").
--
-- The economy pays what a human pays and sees what a human sees: a budget with an epoch reserve and a military
-- account, worker targets by shortfall and the measured rates, towers by the town centre first and at the fronts
-- later, drop sites before gathering, the gathering upgrades; the land army is one force ordered as one through the
-- per-unit interface (ageofai.army); the navy, landings and other islands (ageofai.navy, fleet, towns); the
-- diplomacy (ageofai.diplo: war answered, opinions, peace, blocks, vassals, capitulation, surrender).
local E = require("ageofai.econ")
local A = require("ageofai.army")
local T = require("ageofai.tactics")
local TW = require("ageofai.towns")   -- [towns.c, expand.c]
local DP = require("ageofai.diplo")   -- [diplo.c]
local AIR = require("ageofai.air")   -- [airstrike.c]
local W = require("ageofai.walls")   -- [defence.c walls, enclose]
local SF = require("ageofai.safety")   -- [attack.c citizens_safety]
local FR = require("ageofai.fronts")   -- [fronts.c]
local MT = require("ageofai.metal")   -- [metal.c]
local RS = require("ageofai.research")   -- [research.c] the research by rank, the units' improvements
local PRD = require("ageofai.produce")   -- [produce.c] the production buildings by territory
local CL = require("ageofai.claims")     -- [claims.c] orders by priority
local EX = require("ageofai.explore")    -- [explore.c] the food search, the dog, the explorers
local AG = require("ageofai.airguard")   -- [airguard.c] the anti-air, the fighters, the sweeps
local ST = require("ageofai.storms")     -- [storms.c] the storms' danger zones, the ships out
local BD = require("ageofai.build")      -- [build.c] the buildings by territory (off unless S.build_by_territory)
local SN = require("ageofai.stations")   -- [stations.c] the force by territory (off unless S.stations)
local TV = require("ageofai.territories")   -- [territories.c] the territories as the AI sees them
local FY = require("ageofai.ferry")       -- [ferry.c] the ferry service (crossing.lua is its crossing)
local WT = require("ageofai.watch")      -- [watch.c] the patches out of sight, the patrols, the watch towers
local CR = require("ageofai.creep")      -- [creep.c] tower creep (off unless S.tower_creep)
local HL = require("ageofai.holy")       -- [holy.c] the priests' conversions, the prophets' calamities (off unless S.holy)
local PL = require("ageofai.plans")       -- [plans.c] the strategy plans (off unless S.strategy_plans)
local RT = require("ageofai.returns")     -- [returns.c] the returns, step 1 of the plans
local PS = require("ageofai.personas")    -- [persona.c] personas (traits + leanings), the Lua-side stand-in
local VO = require("ageofai.voice")       -- [voice/llm.c] the optional LLM voice (off unless S.llm_enabled)
local NW = require("ageofai.news")        -- [news.c] the lines the territories give the AI to say
local FL = require("ageofai.flavour")     -- event-driven persona lines (attacks, losses, epochs)
local TR = require("ageofai.trade")       -- optional LLM trading decisions
local V = require("lib.view")
local S = require("ageofai.settings")

local M = {}

function M.init(view, memory)
    memory.started = view.time
    if S.citizen_militia and ai.reflex ~= nil then
        ai.reflex{militia = false}   -- [defence.c citizen_militia] the script's militia instead of the engine's reflex
    end
    print(string.format("ageofai init epoch=%d cap=%d town=%d,%d", view.epoch, view.population_cap, view.town_x, view.town_y))
    return {}
end

local function nomad_needed(view)
    if view.town_x ~= nil and view.town_x >= 0 then
        return false
    end
    if #ai.units{type = "b_settlement"} > 0 then
        return false
    end
    if #ai.units{type = "b_town_center"} > 0 then
        return false
    end
    if #ai.units{type = "b_capitol"} > 0 then
        return false
    end
    return true
end

local function nomad_containers()
    local ids = {}
    for _, category in ipairs({"ship", "transport", "boat"}) do
        for _, id in ipairs(ai.units{category = category}) do
            ids[#ids + 1] = id
        end
    end
    return ids
end

local function nomad_bootstrap(view, memory)
    memory.nomad = memory.nomad or {}
    -- unload any citizens a ship, transport or boat carries onto the nearest shore
    if view.time >= (memory.nomad.unload_at or 0) then
        for _, id in ipairs(nomad_containers()) do
            local u = ai.unit(id)
            if u ~= nil and (u.cargo or 0) > 0 then
                local sx, sy = ai.shore(u.x, u.y, {max = 12})
                if sx ~= nil then
                    ai.unload({id}, sx, sy)
                else
                    ai.unload({id}, u.x, u.y)
                end
            end
        end
        memory.nomad.unload_at = view.time + 2000
    end
    -- anchor on the first landed citizen, else a shore/boat tile
    local ax, ay
    for _, id in ipairs(ai.units{category = "citizen"}) do
        local u = ai.unit(id)
        if u ~= nil then
            ax, ay = u.x, u.y
            break
        end
    end
    if ax == nil then
        for _, id in ipairs(nomad_containers()) do
            local u = ai.unit(id)
            if u ~= nil then
                local sx, sy = ai.shore(u.x, u.y, {max = 12})
                if sx ~= nil then
                    ax, ay = sx, sy
                else
                    ax, ay = u.x, u.y
                end
                break
            end
        end
    end
    if ax == nil then
        return
    end
    local x, y = ai.find_site("b_settlement", ax, ay, {min = 0, max = 8, margin = true})
    if x == nil then
        return
    end
    local avail = {}
    for _, id in ipairs(ai.units{category = "citizen"}) do
        local u = ai.unit(id)
        if u ~= nil and u.action ~= "build" then
            avail[#avail + 1] = id
        end
    end
    if #avail == 0 then
        return
    end
    ai.build({avail[1]}, "b_settlement", x, y)
end

function M.step(view, memory)
    local orders = {}
    if nomad_needed(view) then
        nomad_bootstrap(view, memory)
        return orders
    end
    -- the events: the micro step takes them every 250 ms and keeps the attacks for the step (memory.hits)
    local events = memory.hits or {}
    for _, e in ipairs(ai.events()) do
        events[#events + 1] = e
    end
    memory.hits = {}
    memory.epoch_now = view.epoch
    memory.town_x, memory.town_y = view.town_x, view.town_y   -- the micro modules' town (no view there)
    -- [persona.c] pick the persona (traits for diplo, leanings for the plans when persona_style is on)
    PS.step(memory, view)
    -- [voice/llm.c] the optional LLM voice: ask for a line now and then, print the answer into the trace
    VO.step(view, memory)
    -- [returns.c] track kills/losses/fielded from this step's died events, then [plans.c] pick/change the plan
    RT.step(view, memory, events)
    PL.step(view, memory)
    local budget = E.step(view, memory, orders, memory.army_plan)
    -- [territories.c] the territories as the AI sees them (chunked over steps): the holds, the fronts, the guard,
    -- the unsafe ground and its refuge, the seas' claims; the consumers are build.lua and the modules to come
    TV.step(view, memory)
    T.garrison(view, memory.eco, function(o) orders[#orders + 1] = o end, budget.citizens_wanted)
    -- [priority.c] a building sees the stock the list leaves a building (budget.build); the fortress asks the list
    -- (the army's memory exists before its first step: a game started in the Copper Age runs the fortress on the
    -- first step, before ageofai.army made memory.army)
    memory.army = memory.army or {}
    T.bunkers(view, memory.army, function(o) orders[#orders + 1] = o end, budget.build, memory)
    -- [explore.c] the citizens the food search sends, the Canine Scout, an explorer's next goal (the economy's plan)
    EX.step(view, memory)
    -- [fronts.c] the territory, the border and the fronts every 10 s; station 1 is the force's home (army.lua)
    FR.step(view, memory)
    -- [watch.c] the patches of its own ground out of sight, the patrols they want, the watch towers for them
    WT.step(view, memory)
    -- [metal.c] the 5-minute line of the metal plan (what it picked, cut and freed)
    MT.tick(view, memory)
    -- [towns.c, expand.c] the towns on the home continent and the outposts on other islands (ageofai.towns)
    -- [ferry.c] the soldiers and citizens across the water (off unless settings.ferry_service); before towns.lua's
    -- own outpost ferry, so the service's hulls are its own
    FY.step(view, memory, orders)
    TW.step(view, memory, orders, budget)
    -- [defence.c walls, enclose] the front walls and their gates, the ring round the town or the island's coast
    -- (ageofai.walls; econ.lua reads the stone it owes and the ring's tower spots from memory.eco)
    W.step(view, memory)
    -- [creep.c] tower creep: its own crew walks up and towers an unguarded enemy building (off unless S.tower_creep)
    CR.step(view, memory, orders)
    memory.army_plan = A.step(view, memory, orders, budget, events) or memory.army_plan
    -- [stations.c] the force by territory: the alternative land force (off as shipped). It takes every land soldier
    -- and siege weapon out of the force above at its look, and gives them back while the setting is off.
    if S.stations then
        SN.step(view, memory, orders, budget)
    else
        SN.release(view, memory)   -- a no-op unless the setting just turned off
    end
    -- [holy.c] the priests' conversions and the prophets' calamities (off unless S.holy)
    HL.step(view, memory, orders)
    -- [research.c] the research by rank: the economy's techs, then the units' improvements (every 5 s)
    RS.step(view, memory, orders)
    -- [produce.c] the production buildings by territory: the shares and the hub that builds (every 10 s)
    PRD.step(view, memory, orders)
    -- [build.c] the look's one building (fields, a granary, the research buildings, the mines, the claims, the
    -- sinks); off unless build_by_territory, when it lays what econ.lua's settlements/production/farms would
    BD.step(view, memory, orders, budget)
    -- [claims.c] the expired claims back to their stance, the minute line
    CL.sweep(view, memory)
    CL.log(view, memory)
    -- [storms.c] the enemy storms its ships see: out of them, whatever they were doing
    ST.step(view, memory)
    -- [news.c] a territory gained or lost: the persona's line
    NW.step(view, memory)
    -- event-driven flavour: under attack, a building lost, an epoch up, a player out
    FL.step(view, memory, events)
    -- optional LLM trading: a resource under its reserve, the bank's gold
    TR.step(view, memory)
    -- [diplo.c] the diplomacy (ageofai.diplo): every step (the stances and the pending answers), the blocks every
    -- 2 s, the world scan every 10 s, the initiative every 60 s from minute 10; the events for the hits and losses
    DP.step(view, memory, events)
    -- [airstrike.c] the air force: the shooters' spots from the step's attacked events, the bombers' wing every 5 s
    AIR.step(view, memory, orders, budget, events)
    -- [airguard.c] the anti-air buildings, its fighters (air_force_share), the intercepts and the sweeps
    AG.step(view, memory, orders, budget, events)
    if view.time % 60000 < 1000 then
        local t = budget.target or {}
        print(string.format("ageofai e=%d saving=%s cit=%d/%d army=%d/%d towers=%d want=%d/%d/%d/%d/%d stock=%d/%d/%d/%d/%d inc=%d/%d/%d/%d/%d next=%d/%d/%d/%d/%d sol=%d wild=%d places=%d acc=%d",
            view.epoch, tostring(budget.saving), view.citizens, budget.citizens_wanted or 0, view.army_count, view.army_strength,
            E.tower_count(view), t.food or 0, t.wood or 0, t.stone or 0, t.gold or 0, t.iron or 0, view.stock.food, view.stock.wood,
            view.stock.stone, view.stock.gold, view.stock.iron, view.income.food, view.income.wood, view.income.stone,
            view.income.gold, view.income.iron, view.next_epoch_cost.food, view.next_epoch_cost.wood,
            view.next_epoch_cost.stone, view.next_epoch_cost.gold, view.next_epoch_cost.iron, view.sol_missing,
            memory.eco.wild_food or -1, memory.eco.food_places or -1, (memory.eco.epoch_acc or {}).food or -1))
    end
    return orders
end

-- every 250 game ms: the counter-fire on the attacks since the last call; the attacked events are kept for the step
function M.micro(info, memory)
    memory.hits = memory.hits or {}
    local events = ai.events()
    for _, e in ipairs(events) do
        if e.kind == "attacked" then
            memory.hits[#memory.hits + 1] = e
        end
    end
    memory.army = memory.army or {}
    -- [attack.c citizens_safety] the hurt spots from the hits, the citizens sent back or fled every 4 s
    memory.safety = memory.safety or {}
    SF.note(memory.safety, events, info.time)
    SF.step(memory.safety, memory, info.time)
    T.counterfire(memory.army, events, info.time)
    T.militia(memory.army, events, info.time, memory.epoch_now)   -- [defence.c citizen_militia]
    T.bait(memory.army, events, info.time, memory.epoch_now, memory.town_x, memory.town_y)
    T.shelter(memory.army, events, info.time)
    return nil
end

return require("lib.verbs").wrap(M)
