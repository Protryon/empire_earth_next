-- TEST ONLY: a drop-off order to a gathering group, as a human's right click on the town centre sends it
-- (EEMDropoffResource; docs/Ai/AI_LUA_UNITS.md §3.3 ai.dropoff). Needs the test folder as EE_AI_SCRIPTS:
--   EE_AI_NEXT_SCRIPT=dropoff python3 -I tools/sim.py --ai-scripts tests/ai_units -- --seed 4 --engine next,next
--       --difficulty Hard --cheats none --game-seconds 130 --ai-trace --trace T
--
-- At 15 s three citizens are sent to the nearest forage bush (player 2 at once; player 3 queued behind a short move,
-- as after a build). 30 s later, some carrying part of a load and some waiting for a place at the bush, they are
-- ordered to the first building (the town centre or capitol). Each second `dropoff unit` lines give each citizen's
-- goal, target and place and the food stock. Expected: the carriers walk to the building, deposit (the stock rises)
-- and go back to the bush; the empty ones keep gathering. `dropoff verdict` 45 s after the order: deposited (the
-- stock rose) and returned (citizens gathering the bush again; 3/3 expected).
local P = {}

local function log(fmt, ...)
    print(string.format("dropoff " .. fmt, ...))
end

local function me()
    for _, p in ipairs(ai.players()) do
        if p.me then
            return p.id
        end
    end
    return 0
end

function P.step(view, mem)
    if view.town_x < 0 then
        return {}
    end
    local t = view.time
    if mem.ids == nil and t >= 15000 then
        local res = ai.resources{source = "bush", near = {view.town_x, view.town_y, 30}, limit = 1}[1]
        local cits = ai.units{category = "citizen"}
        if res == nil or #cits < 3 then
            return {}
        end
        mem.ids = {cits[1], cits[2], cits[3]}
        mem.res = res
        local queue = me() == 3
        if queue then
            local u = ai.unit(mem.ids[1])
            log("premove code=%s", tostring(ai.move(mem.ids, u.x + 2, u.y + 2)))
        end
        log("gather res=%d queued=%s code=%s", res, tostring(queue), tostring(ai.gather(mem.ids, res, {queue = queue})))
        mem.sent = t
    end
    if mem.ids == nil then
        return {}
    end
    local stock = view.stock.food
    if mem.ordered == nil and t >= mem.sent + 30000 then
        local tc = ai.units{category = "building"}[1]
        local code, reason, n = ai.dropoff(mem.ids, tc)
        log("order tc=%d type=%s code=%s reason=%s n=%s stock=%d", tc, tostring(ai.unit(tc).type), tostring(code),
            tostring(reason), tostring(n), stock)
        mem.ordered, mem.stock, mem.tc = t, stock, tc
    end
    for _, id in ipairs(mem.ids) do
        local u = ai.unit(id)
        if u ~= nil then
            log("unit t=%d id=%d action=%s target=%s tx=%s ty=%s x=%d y=%d gathers=%s stock=%d", t, id, tostring(u.action),
                tostring(u.target), tostring(u.tx), tostring(u.ty), u.x, u.y, tostring(u.gathers), stock)
        end
    end
    if mem.ordered ~= nil and mem.done == nil and t >= mem.ordered + 45000 then
        mem.done = true
        local back = 0
        for _, id in ipairs(mem.ids) do
            local u = ai.unit(id)
            if u ~= nil and u.action == "gather" and u.target == mem.res then
                back = back + 1
            end
        end
        log("verdict deposited=%s returned=%d/3", tostring(stock > mem.stock), back)
    end
    return {}
end

return P
