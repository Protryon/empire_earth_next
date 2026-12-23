-- The owner's build order for boom (2026-11-11, docs/Ai/AI_RESEARCH.md §8.51; "if it does any more or less than this,
-- it's a failure"): the phases, each phase's exact gatherer targets and buildings, when the next epoch is saved for,
-- and the phase signal the army reads (memory.phase; the raid answers in memory.raid.state, lib.raid).
--
--   pre              12 on the forage patches, settlements by them at once; 3-6 hunting, 5-8 on wood, then 2 each on
--                    iron, gold and stone; 1 barracks, 2-4 towers; no army; 400-500 wood banked at the advance
--   stone_start      a dock and 10 fishing boats (on top of the food citizens), a range; 5-10 soldiers (the army's)
--   stone_grow       the citizens to 12-18 iron, 12-18 gold, 6 stone, 10-15 wood, food unchanged; iron and gold
--                    only near home
--   stone_developed  (latched) the raid of ~20 goes out, ~20 more train at home, then the Copper Age is saved for
--   copper           3 granaries, farmed by the patch workers and hunters and a few more; a stable economy
--
-- The plan of the epoch (boom's PLAN) is overlaid with PHASE[phase]; the soldier fields of a phase belong to the
-- army (boom-defence), the rest to the economy.
local ERA = require("lib.era")
local M = {}

local RESOURCES = {"food", "wood", "stone", "gold", "iron"}

-- the parts added after O3 (AI_RESEARCH §8.51), each switchable for the bisect of O8's slower Copper Age
M.OPT = {
    place = true,           -- settlements touching their resource (lib.place), home sites included
    techs = true,           -- the town centre's gathering techs
    stone_uncap = true,     -- no citizen cap at the places' work in the Stone Age
    claim_target = true,    -- the mines claimed for the phase's whole target
    food_reach = false,     -- the Stone claim reaches claim_dry while the food places are short (off: the owner's playtest,
                            -- "unpopulated food settlement near my base"; the bisect: no gain)
    boat_wood = false,      -- (on in boom_order, §8.51) in stone_start, until the boats are out, the settlements wait
                            -- too: the bank's wood pays the dock and the boats first
    shore_scout = false,    -- (off until benched) one wood gatherer walks the shore round home before the advance
    lua_farms = false,      -- (on in boom_order, §8.51) the Copper Age's 3 granaries sited by lib.place one after
                            -- another, and the engine builds no granary's fields (gather granary_farms = 0) until all
                            -- stand, then 8 each
    soldiers_after_boats = false, -- (on in boom_order) stone_start trains no soldier before 10 boats, unless threatened
    settle_afford = false,  -- (off until benched) a settlement is placed only with its whole cost in hand, and one refused
                            -- for its cost tries again in 20 s, not 5 minutes
    builder_pool = false,   -- (off until benched) the Stone Age's citizens: the fill's places plus those building (at most
                            -- BUILDER_POOL), never past STONE_MOST; none for a resource past its most
    blocked_skip = false,   -- (on in boom_order) a foundation lost on a blocked tile passes over every tile it covered
    mines_early = false,    -- (off until benched) from the advance the gold and iron mines are claimed for stone_grow's
                            -- target and their settlements pass the boat hold once the dock stands; lib.place retries a
                            -- cost refusal in 20 s
    boats_then_mines = false, -- (off until benched) past 10 boats, no more in the Stone Age while a kept mine waits for
                            -- its settlement
    owner_mines = false,    -- (off until benched) the owner's mines (his answers, 2026-11-13): the second gold and iron
                            -- mines claimed and settled in the Prehistoric (touching, no food gatherers building); a
                            -- third mine of a resource only past 12 on it; wood 7 until Stone +12; the bank 575
    pre_mines = false,      -- (off until benched) the Prehistoric part of owner_mines alone
    pre_lean = false,       -- (off until benched) the owner's Prehistoric settlements: two patches while two home patches
                            -- stand, one settlement a site (any kind touched), none for wood
    mines_after_barracks = false, -- (off until benched) a Prehistoric mine settlement waits for the barracks and a tower
    owner_barracks = false, -- (on in boom_order) the Prehistoric barracks at OWNER_BARRACKS_AT citizens (his: 2.4 min)
    pre_hunt_patch = false, -- (off until benched) with pre_lean, the third patch when the game near home holds fewer than
                            -- PRE_HUNT_MIN hunters
    pre_wood_cap = false,   -- (off until benched) the Prehistoric wood at most PRE_WOOD_MOST, its leftover idle (exact = 2)
    early_towers = false,   -- (on in boom_order) the Prehistoric towers from EARLY_TOWERS_AT citizens (his: 1.1 min)
    save_retarget = false,  -- (off until benched) while saving from Copper, banked resources' gatherers to the short ones
    iron_recover = false,   -- (off until benched) lost gold and iron sites retaken (all-in under 2 working), or replaced
    metal_parity = false,   -- (off until benched) with iron_recover: behind the enemy's known metal sites, a loss takes
                            -- the whole army, and without one the army takes an enemy or contested site
    copper_mines = false,   -- (off until benched) from Copper a third gold and iron site claimed at once, further out if
                            -- the claim range holds none
    stone_mines = false,    -- (off until benched) copper_mines from the Stone Age's growth (stone_grow on)
    save_developed = false, -- (off until benched) the Copper Age saved for once developed, the raid not waited for
    stone_metal_keep = false,   -- (off until benched) the Copper Age's gold and iron kept from stone_grow, before the save
    recover_cap = false,    -- (off until benched) lib.recover's urgent army only to its need, released once it goes
    cit_parity = false,     -- (off until benched) from stone_grow the citizen target follows the biggest enemy town seen
    army_parity = false,    -- (off until benched) from Stone the army follows the largest enemy army seen
    cit_grow = false,       -- (off until benched) the developed Stone and the Copper town grow on to CIT_GROW
    overrun_spend = false,  -- (off until benched) a threat OVERRUN_PCT of the army and towers spends the save too
    raid_towers = false,    -- (off until benched) from Stone a tower more per RAID_TOWER_PER raiders of the largest raid
    recover_raids = false,  -- (off until benched) lib.recover's force check counts the raids near the site
    grow_always = false,    -- (off until benched) citizens trained out of income at all times, up to GROW_FLOOR / pop cap
    grow_pre = false,       -- (with grow_always) the Prehistoric too
    hunt_first = false,     -- (off until benched) every animal in reach takes its 3 hunters, no cap of 6
    mines_free = false,     -- (off until benched) from Stone the metal claimed for every gatherer, MINES_FREE_SITES sites
    pre_dock = false,       -- the dock built while the Stone Age is saved for (off: the fish verb refuses a Prehistoric
                            -- dock, not_in_epoch)
}

-- the gatherers, filled in this order as the citizens come (each step: a resource up to a count); food counts the
-- land gatherers only (the boats come on top)
M.FILL = {
    pre = {{"food", 12}, {"wood", 2}, {"stone", 2}, {"gold", 2}, {"iron", 2}, {"food", 16}, {"wood", 6}, {"food", 18},
           {"wood", 8}},
    stone_start = {{"food", 18}, {"wood", 12}, {"stone", 2}, {"gold", 2}, {"iron", 2}},
    stone_grow = {{"food", 18}, {"wood", 10}, {"stone", 2}, {"gold", 2}, {"iron", 2}, {"iron", 12}, {"gold", 12},
                  {"stone", 6}, {"iron", 15}, {"gold", 15}, {"wood", 12}, {"iron", 18}, {"gold", 18}, {"wood", 15}},
    -- (the owner's Copper town: 120-133 citizens, food 25-44 with 13 boats, wood 16-42; "not enough cits" at 80 min)
    copper = {{"food", 18}, {"wood", 15}, {"stone", 6}, {"gold", 18}, {"iron", 18}, {"food", 28}, {"wood", 20},
              {"food", 40}, {"wood", 30}},
}
M.FILL.stone_developed = M.FILL.stone_grow
-- (OPT.owner_mines: the citizens the early Stone wood leaves go to the Prehistoric's two settled mines, 6 each)
M.FILL_OWNER = {
    stone_start = {{"food", 18}, {"wood", 12}, {"stone", 2}, {"gold", 2}, {"iron", 2}, {"iron", 6}, {"gold", 6}},
}

-- the acceptance ranges of each phase (tools: the trace check, econ\order_check.py): gatherers [lo, hi]
M.RANGES = {
    pre = {food = {15, 21}, wood = {5, 8}, stone = {2, 2}, gold = {2, 2}, iron = {2, 2}},
    stone_developed = {food = {15, 21}, wood = {10, 15}, stone = {6, 6}, gold = {12, 18}, iron = {12, 18}},
}

-- the phase's fill (OPT.owner_mines: its own where it has one)
local function fill_of(phase)
    return (M.OPT.owner_mines and M.FILL_OWNER[phase]) or M.FILL[phase] or {}
end

-- the plan overlays (the economy's keys; the army adds its soldier fields here)
M.PHASE = {
    -- (patches 3: the start's 12 on two, the food past the game near home on a third; settlements 10: the patches,
    -- the forest edge, the three mines, and the touching ones by the home patches and mines the town centre served:
    -- at 7 the third patch stood claimed with no settlement in every game, food 15.9 on 18 wanted)
    pre = {citizens = 32, citizens_max = 32, patches = 3, hunt = 6, towers = 3, barracks = 1, ranges = 0,
           barracks_at = 24, settlements = 10},
    -- (from the Stone Age a second town centre: one trains about 2 citizens a minute, the owner's town grew by 3.4 a
    -- minute, 35 to 86 in 15 minutes)
    -- (one town centre until the boats and the soldiers: the second's 5 citizens garrisoned at the advance left the town
    -- at its weakest, boom-defence's seeds 4 and 24)
    stone_start = {citizens = 76, citizens_max = 76, boats = 13, docks = 1, barracks = 2, ranges = 1,
                   army_first = false, towers = 4, town_centers = 1, tc_at = 30, claim_dry = 45, settlements = 14,
                   soldiers = 8, soldiers_max = 50, army_per = 0, army_floor = 8},   -- (the army's: rs0, boom-defence)
    stone_grow = {citizens = 76, citizens_max = 76, boats = 13, docks = 1, barracks = 2, ranges = 1,
                  army_first = false, towers = 7, town_centers = 2, tc_at = 30, claim_dry = 45, settlements = 14,
                  soldiers = 8, soldiers_max = 50, army_per = 0, army_floor = 8},
    stone_developed = {citizens = 76, citizens_max = 76, boats = 13, docks = 1, barracks = 2, ranges = 1,
                       army_first = false, towers = 7, town_centers = 2, tc_at = 30, claim_dry = 45, settlements = 14,
                  soldiers = 8, soldiers_max = 50, army_per = 0, army_floor = 8},
    copper = {citizens = 120, citizens_max = 130, boats = 13, docks = 1, granaries = 3, settlements = 16, save_at = 75,
              save_after = 12},
}

M.START_MAX_MIN = 6        -- minutes: stone_start ends by then even without the boats (no water, no dock site)
M.GROW_MAX_MIN = 30        -- minutes into the Stone Age: developed by then whatever the gatherers (a safety only: the owner
                           -- saves once the town is developed, 32 -> 86 citizens in minutes 22-37.5, then Copper at 45)
M.RAID_WAIT_MIN = 15       -- minutes developed: the Copper Age is saved for even if the raid never went out
M.FOOD_BANK = 0            -- food kept past the Stone Age's cost at the advance: the 5-10 soldiers trained at once (8 x 30)
M.WOOD_BANK = 500          -- wood kept in the Prehistoric reserve while the Stone Age is saved for (the dock 175, ten
                           -- boats 500)
M.WOOD_BANK_OWNER = 575    -- (OPT.owner_mines) the owner's bank at the advance (his playtest logs: 575 wood)
M.STONE_WOOD = 7           -- (OPT.owner_mines) wood gatherers at most until STONE_WOOD_MIN into the Stone Age
M.STONE_WOOD_MIN = 12
M.wood_cap = nil           -- (set by boom each step)
M.OWNER_BARRACKS_AT = 6    -- (OPT.owner_barracks) citizens
M.EARLY_TOWERS_AT = 6      -- (OPT.early_towers) citizens
M.CIT_PARITY_MARGIN = 10   -- (OPT.cit_parity) citizens past the most of an enemy's seen at once
M.CIT_PARITY_MOST = 200    -- (OPT.cit_parity) the target at most
M.ARMY_PARITY_PCT = 80     -- (OPT.army_parity) percent of the largest enemy army seen
M.ARMY_PARITY_MOST = 80    -- (OPT.army_parity) soldiers at most
M.ARMY_PARITY_MS = 600000  -- (OPT.army_parity) a sighting counts this long
M.CIT_GROW = {stone_developed = 110, copper = 180}   -- (OPT.cit_grow) citizens_max
M.OVERRUN_PCT = 200        -- (OPT.overrun_spend) percent of the army's and towers' strength
M.RAID_TOWER_PER = 6       -- (OPT.raid_towers) raiders a tower
M.RAID_TOWER_MOST = 16     -- (OPT.raid_towers) towers at most
M.RAID_TOWER_MS = 600000   -- (OPT.raid_towers) a raid counts this long
M.GROW_FLOOR = {50, 80, 120}   -- (OPT.grow_always) citizens per age (1 Pre, 2 Stone, 3 Copper on) trained past the
                               -- save, as the Lua classic's worker floor (G4); nil: the pop cap (G1: the saves stalled)
M.MINES_FREE_SITES = 6      -- (OPT.mines_free) gold and iron sites at most
M.SAVE_BANK = 300          -- (OPT.save_retarget) a resource is banked past its cost by this much
M.SAVE_FLOOR = {food = 18, wood = 10, gold = 12, stone = 6}   -- (OPT.save_retarget) the gatherers a donor keeps
M.PRE_HUNT_MIN = 3         -- (OPT.pre_hunt_patch) the owner's 3-6 hunting
M.MINES_TOWER_MS = 60000   -- (OPT.mines_after_barracks) the tower waited for at most this long after the barracks
M.PRE_WOOD_MOST = 8        -- (OPT.pre_wood_cap) the owner's 5-8
M.BUILDER_POOL = 11        -- (OPT.builder_pool) the Stone Age's citizens building on top of the fill's places, at most
M.STONE_MOST = 86          -- ... and the Stone Age's citizens at most (the owner's 35 -> 86)
M.BUILDER_IDLE = 4         -- (OPT.builder_pool) no citizen trained while this many stand idle

local V = require("lib.view")

local function count(view, type, field)
    local b = V.buildings(view, type)
    if b == nil then
        return 0
    end
    return field == "total" and V.total(b) or b[field] or 0
end
M.count = count

-- the phase of this step (latched forward in memory.phase, its start in memory.phase_since)
function M.phase(view, memory)
    local old = memory.phase
    local p
    if view.era == ERA.prehistoric then
        p = "pre"
    elseif view.era >= ERA.copper then
        p = "copper"
    else
        local in_epoch = (view.time - view.epoch_start) // 60000
        p = old
        if p == nil or p == "pre" or p == "copper" then
            p = "stone_start"
        end
        if p == "stone_start" and ((count(view, "b_dock", "finished") >= 1 and view.boats >= 10)
                or in_epoch >= M.START_MAX_MIN) then
            p = "stone_grow"
        end
        if p == "stone_grow" then
            local g = view.gatherers
            -- (the targets, or the mines' places all worked: a map with one gold mine near home holds 6, never 12)
            local room = memory.order_room or {}
            local function met(r, n)
                return (g[r] or 0) >= math.min(n, math.max(room[r] or n, 1))
            end
            -- (the owner's targets only: 12+ gold, 12+ iron, 6 stone, 10+ wood, the boats; the timer is a safety)
            if ((g.iron or 0) >= 12 and (g.gold or 0) >= 12 and (g.stone or 0) >= 6 and (g.wood or 0) >= 10
                    and view.boats >= 10) or in_epoch >= M.GROW_MAX_MIN then
                p = "stone_developed"
            end
        end
    end
    if p ~= old then
        memory.phase_since = view.time
        print(string.format("order phase=%s from=%s t=%d", p, tostring(old), view.time // 1000))
    end
    memory.phase = p
    return p
end

-- the epoch's plan overlaid with the phase's (a copy)
function M.plan(plan, phase)
    local p = {}
    for k, v in pairs(plan) do
        p[k] = v
    end
    for k, v in pairs(M.PHASE[phase] or {}) do
        p[k] = v
    end
    -- (the spill and the citizens' work, boom: each resource's most is the fill's)
    local cap = {}
    for _, r in ipairs(RESOURCES) do
        cap[r] = 0
    end
    for _, s in ipairs(fill_of(phase)) do
        cap[s[1]] = math.max(cap[s[1]], s[2])
    end
    cap.food = nil
    p.cap = cap
    p.floor = {wood = 0, stone = 0, gold = 0, iron = 0}
    return p
end

-- the gatherers wanted of `land` citizens: the phase's fill in order, each resource within its `room` (the places it
-- has: the food places, the claimed mines' places; nil: no limit). A step a resource has no room for goes on to the
-- next steps; what the fill leaves goes to food, then wood, within their room (none is left over when the citizens
-- are capped at M.capacity)
function M.fill(phase, land, room, keep_left)
    room = room or {}
    local want = {food = 0, wood = 0, stone = 0, gold = 0, iron = 0}
    local left = land
    local function give(r, upto)
        local most = math.min(upto, room[r] or upto)
        if r == "wood" and M.wood_cap ~= nil then   -- (OPT.owner_mines: the early Stone wood, set by boom each step)
            most = math.min(most, M.wood_cap)
        end
        local n = math.max(math.min(most - want[r], left), 0)
        want[r] = want[r] + n
        left = left - n
    end
    for _, s in ipairs(fill_of(phase)) do
        give(s[1], s[2])
    end
    if keep_left then
        return want, left
    end
    give("food", want.food + left)
    -- (no room anywhere: on wood up to the phase's most, then wherever the engine sets them; the citizens are capped
    -- at M.capacity, so this is only the town that lost a site)
    give("wood", math.max(want.wood, M.most(phase, "wood")))
    return want, left
end

-- the citizens the phase's fill has work for within `room`
function M.capacity(phase, room)
    local _, left = M.fill(phase, 1000, room, true)
    return 1000 - left
end

-- the most the fill puts on a resource
function M.most(phase, resource)
    local n = 0
    for _, s in ipairs(fill_of(phase)) do
        if s[1] == resource then
            n = math.max(n, s[2])
        end
    end
    return n
end

-- whether the next epoch is saved for (`default`: the plan's save_at / save_after rule)
function M.saving(view, memory, phase, default)
    if phase == "pre" or phase == "copper" then
        return default
    end
    if phase ~= "stone_developed" then
        return false
    end
    if M.OPT.save_developed then
        return true
    end
    local raid = memory.raid ~= nil and memory.raid.state or nil
    if raid == nil or raid == "sent" or raid == "done" then
        return true
    end
    return view.time - (memory.phase_since or view.time) >= M.RAID_WAIT_MIN * 60000
end

-- the buildings that wait while the boats come (the bank pays for the dock and the boats first)
function M.holds_wood(view, phase)
    return phase == "stone_start" and view.boats < 10
end

-- the start patches' food left (the owner: "a failure if the initial patches run out before Copper"): the home forage
-- patches seen at the first step, their amounts now (0 once gone)
function M.start_patches(view, memory)
    if memory.start_patches == nil then
        memory.start_patches = {}
        for _, s in ipairs(view.sites) do
            if s.home and s.patch then
                memory.start_patches[#memory.start_patches + 1] = s.index
            end
        end
    end
    local left, alive = 0, 0
    for _, idx in ipairs(memory.start_patches) do
        for _, s in ipairs(view.sites) do
            if s.index == idx and s.patch and (s.amount or 0) > 0 then
                left = left + s.amount
                alive = alive + 1
            end
        end
    end
    return left, alive, #memory.start_patches
end

-- the trace line (once a minute): what the acceptance check reads
function M.trace(view, memory, phase, army)
    local g = view.gatherers
    local pleft, palive, pn = M.start_patches(view, memory)
    print(string.format("order line phase=%s gat=%d/%d/%d/%d/%d hunters=%d boats=%d cit=%d army=%d docks=%d barracks=%d "
        .. "ranges=%d towers=%d settlements=%d granaries=%d farms=%d raid=%s tplaces=%d/%d/%d startfood=%d/%d/%d", phase, g.food or 0, g.wood or 0, g.stone or 0,
        g.gold or 0, g.iron or 0, view.hunters or 0, view.boats, view.citizens, army, count(view, "b_dock", "finished"),
        count(view, "b_barracks", "finished"), count(view, "b_archery_range", "finished"), M.towers(view),
        count(view, "b_settlement", "finished"), count(view, "b_granary", "finished"), count(view, "b_farm", "finished"),
        memory.raid ~= nil and tostring(memory.raid.state) or "-", (memory.touched_room or {}).stone or 0,
        (memory.touched_room or {}).gold or 0, (memory.touched_room or {}).iron or 0, pleft, palive, pn))
end

-- the town centre's gathering techs (dbtechtree: kind 0, researched at b_town_center or b_capitol; the owner takes them at
-- once, epoch by epoch): {tech, its era}. Their events name what they raise (hafts: stone, hand axe and saw: wood,
-- metal working and amalgamation: gold, shaft mining: iron, windlass: stone, land conservation: farms ...)
M.TECHS = {
    {"hafts_tech", ERA.stone},
    {"hand_axe_tech_from_town_center", ERA.copper},
    {"fine_flaked_tools", ERA.copper},
    {"metal_working_tech", ERA.bronze},
    {"hardened_chisel_tech", ERA.bronze},
    {"falconry_tech", ERA.dark},
    {"saw_tech", ERA.dark},
    {"amalgamation_tech", ERA.middle},
    {"shaft_mining_tech", ERA.middle},
    {"windlass_tech", ERA.renaissance},
    {"land_conservation_tech", ERA.imperial},
    {"forestry_tech", ERA.imperial},
    {"steam_engine_tech", ERA.industrial},
    {"mining_explosives_tech", ERA.industrial},
    {"hammer_drilling_rigs_tech", ERA.atomic_ww2},
    {"enviromental_law_tech", ERA.atomic_ww2},
    {"mechanized_logging_tech", ERA.atomic_ww2},
    {"oxygen_furnace_tech", ERA.atomic_modern},
    {"hydraulic_mining_tech", ERA.atomic_modern},
    {"self_sufficiency_tech", ERA.digital},
    {"atom_manipulation_tech", ERA.nano},
    {"core_mining_tech", ERA.nano},
}

-- the next gathering tech to research now (nil: none due); memory.techs: the ones ordered
function M.next_tech(view, memory)
    memory.techs = memory.techs or {}
    for _, t in ipairs(M.TECHS) do
        if t[2] <= view.era and not memory.techs[t[1]] then
            return t[1]
        end
    end
    return nil
end

-- (BO.OPT.shore_scout) the shore by home seen before the advance: a building goes only on tiles in sight, and the
-- dock finder found 9-18 fish within 30 tiles but no shore tile for them on the seeds whose dock came 10-62 minutes
-- into Stone. While the Stone Age is saved for, one wood gatherer walks a ring of 8 points 16 tiles round the town
M.SCOUT_RING = 16
function M.shore_scout(view, memory, saving)
    local S = memory.shore_scout
    if S == nil then
        if not saving or view.era ~= ERA.prehistoric then
            return
        end
        local pick = nil
        for _, id in ipairs(ai.units{category = "citizen", held = "engine", near = {view.town_x, view.town_y, 30}, limit = 16}) do
            local u = ai.unit(id)
            if pick == nil and u ~= nil and u.gathers == "wood" then
                pick = id
            end
        end
        if pick == nil then
            return
        end
        ai.take({pick})
        memory.shore_scout = {id = pick, i = 0, t = 0}
        S = memory.shore_scout
    end
    if S.done then
        return
    end
    local u = ai.unit(S.id)
    if u == nil then
        S.done = true
        return
    end
    if view.time - S.t >= 20000 or (u.action ~= "move" and view.time - S.t >= 3000) then
        S.i = S.i + 1
        if S.i > 8 then
            ai.release({S.id})
            S.done = true
            return
        end
        -- (the 8 directions in tenths: no trigonometry in the sandbox)
        local d = ({{10, 0}, {7, 7}, {0, 10}, {-7, 7}, {-10, 0}, {-7, -7}, {0, -10}, {7, -7}})[S.i]
        local x = math.max(view.town_x + M.SCOUT_RING * d[1] // 10, 0)
        local y = math.max(view.town_y + M.SCOUT_RING * d[2] // 10, 0)
        ai.move({S.id}, x, y)
        S.t = view.time
    end
end

local TOWERS = {"b_guard_tower_paleo", "b_guard_tower_copper", "b_guard_tower_bronze", "b_guard_tower_middle"}
function M.towers(view)
    local n = 0
    for _, t in ipairs(TOWERS) do
        n = n + count(view, t, "finished")
    end
    return n
end

return M
