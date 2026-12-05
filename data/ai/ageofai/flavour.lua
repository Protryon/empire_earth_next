-- Age of AI port: EVENT-DRIVEN FLAVOUR (the persona's lines for attacks, losses and the epochs; UPSTREAM has the map
-- and the licence, GPL-3.0, Grille and the Age of AI contributors). require("ageofai.flavour").
--
-- This module only says lines: it never issues an order and never changes the game. The situations are the .eeai
-- ones that the port can see from events: under_attack, building_lost, epoch_up, enemy_defeated and ally_defeated.
-- voice.lua decides whether the LLM or the persona table speaks (settings.ai_lines / llm_enabled).
local S = require("ageofai.settings")
local VC = require("ageofai.voice")

local M = {}

-- per situation, game ms between two lines (a busy event must not flood the chat)
local COOLDOWN = {
    under_attack = 240000,
    building_lost = 180000,
    epoch_up = 60000,
    enemy_defeated = 30000,
    ally_defeated = 30000,
    enemy_ahead = 600000,
    winning = 600000,
    losing = 600000,
    desperate = 600000,
    help_none = 30000,
    help_land = 30000,
    tribute_thanks = 20000,
    tribute_small = 60000,
}

local function category(t)
    if ai == nil or ai.class == nil or t == nil then
        return nil
    end
    local c = ai.class(t)
    return c ~= nil and c.category or nil
end

local function state(memory)
    memory.flavour = memory.flavour or {}
    local f = memory.flavour
    f.t = f.t or {}
    f.alive = f.alive or {}
    return f
end

local function say(memory, f, situation, now, them)
    if S.ai_lines == false then
        return
    end
    local every = COOLDOWN[situation] or 60000
    if f.t[situation] ~= nil and now - f.t[situation] < every then
        return
    end
    f.t[situation] = now
    VC.say(memory, situation, them)
end

-- a player's displayed name (`ai.players`' `name`: the persona's, the human's, the engine's)
local function player_name(id)
    if id == nil or ai == nil or ai.players == nil then
        return nil
    end
    for _, p in ipairs(ai.players()) do
        if p.id == id then
            return p.name
        end
    end
    return nil
end

-- the first sight of the game's players, and who has left it since
local function players(memory, f, now)
    if ai == nil or ai.players == nil then
        return
    end
    for _, p in ipairs(ai.players()) do
        if p.id ~= nil then
            local alive = p.alive and true or false
            local was = f.alive[p.id]
            if was == true and not alive and not p.me then
                say(memory, f, p.ally and "ally_defeated" or "enemy_defeated", now, p.name)
                if not p.ally and memory.persona ~= nil then
                    memory.persona.conquests = (memory.persona.conquests or 0) + 1
                end
            end
            f.alive[p.id] = alive
        end
    end
end

-- the war's balance from the enemy memory the view already carries: the strongest enemy seen against the own army
local function balance(view, memory, f, now)
    if now < 600000 then
        return
    end
    local mine = view.army_strength or 0
    local foe, ahead, ahead_player = 0, false, nil
    for _, e in ipairs(view.enemies or {}) do
        local s = e.seen_strength or 0
        if s > foe then
            foe = s
        end
        if (e.epoch or 0) > (view.epoch or 0) then
            ahead = true
            if ahead_player == nil then
                ahead_player = e.player
            end
        end
    end
    if ahead then
        say(memory, f, "enemy_ahead", now, player_name(ahead_player))
    end
    if mine <= 0 or foe <= 0 then
        return
    end
    if mine * 2 >= foe * 3 then
        say(memory, f, "winning", now)
    elseif mine * 3 <= foe then
        say(memory, f, "desperate", now)
    elseif mine * 3 <= foe * 2 then
        say(memory, f, "losing", now)
    end
end

local function ask_allies(f, now)
    if ai.players == nil or ai.request_help == nil then
        return
    end
    f.asked = f.asked or {}
    if f.asked.t ~= nil and now - f.asked.t < 300000 then
        return
    end
    f.asked.t = now
    for _, p in ipairs(ai.players()) do
        if p.ally and p.alive and not p.me then
            ai.request_help(p.id, 3)
        end
    end
end

local function help(memory, f, player, now)
    -- send up to three unheld soldiers to a building of theirs we can see, else say there is nobody to send
    local soldiers = ai.units ~= nil and ai.units{category = "soldier", held = "engine", limit = 3} or {}
    local seen = ai.seen ~= nil and ai.seen{player = player, category = "building", limit = 1} or {}
    if #soldiers > 0 and #seen > 0 then
        local cols = ai.get(seen, {"x", "y"})
        if cols ~= nil and cols.x ~= nil and cols.x[1] ~= nil then
            ai.move(soldiers, cols.x[1], cols.y[1])
            f.help = {ids = soldiers, t = now}
            say(memory, f, "help_land", now)
        else
            say(memory, f, "help_none", now)
        end
    else
        say(memory, f, "help_none", now)
    end
end

function M.step(view, memory, events)
    local f = state(memory)
    local now = view.time or 0

    -- the epoch line: only when the epoch actually changes, not on a loaded game's first step
    if f.epoch == nil then
        f.epoch = view.epoch
    elseif view.epoch ~= nil and view.epoch > f.epoch then
        f.epoch = view.epoch
        say(memory, f, "epoch_up", now)
    end

    players(memory, f, now)
    balance(view, memory, f, now)

    -- soldiers sent to an ally come home after a minute (or when they are gone)
    if f.help ~= nil and now - (f.help.t or 0) >= 60000 then
        local alive = {}
        for _, id in ipairs(f.help.ids or {}) do
            if ai.unit ~= nil and ai.unit(id) ~= nil then
                alive[#alive + 1] = id
            end
        end
        if #alive > 0 and view.town_x >= 0 then
            ai.move(alive, view.town_x, view.town_y)
        end
        f.help = nil
    end

    local tribute = 0
    for _, e in ipairs(events or {}) do
        if e.kind == "unit_lost" then
            if category(e.type) == "building" then
                say(memory, f, "building_lost", now)
            end
        elseif e.kind == "attacked" and e.unit ~= nil then
            local u = ai.unit ~= nil and ai.unit(e.unit) or nil
            if u ~= nil then
                local c = category(u.type)
                if c == "building" or c == "citizen" then
                    say(memory, f, "under_attack", now)
                    ask_allies(f, now)
                end
            end
        elseif (e.kind == "defend_player" or e.kind == "help_request") and e.player ~= nil then
            help(memory, f, e.player, now)
        elseif e.kind == "tribute" then
            tribute = tribute + (e.amount or 0)
        end
    end
    if tribute > 0 then
        say(memory, f, tribute >= 100 and "tribute_thanks" or "tribute_small", now)
    end
end

function M.clear(memory)
    if memory ~= nil then
        memory.flavour = nil
    end
end

return M
