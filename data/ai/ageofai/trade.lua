-- Age of AI port: optional LLM trading. require("ageofai.trade").
--
-- Off unless settings.llm_trade and settings.llm_decide. Every few minutes, when a resource is under its reserve and
-- the bank has gold, the model is asked whether to buy one lot (100) of it. The rule-based answer is no; the module
-- never trades without an explicit yes.
local S = require("ageofai.settings")
local VC = require("ageofai.voice")

local M = {}
local EVERY = 300000
local GOLD_FLOOR = 200

function M.step(view, memory)
    if not S.llm_trade or not S.llm_decide then
        return
    end
    memory.trade = memory.trade or {t = 0}
    local t = memory.trade
    if view.time - (t.t or 0) < EVERY then
        return
    end
    t.t = view.time
    local best, short = nil, 0
    for _, r in ipairs({"wood", "stone", "iron"}) do
        local need = (view.reserve[r] or 0) - (view.stock[r] or 0)
        if need > short then
            best, short = r, need
        end
    end
    local gold = view.stock.gold or 0
    if gold < GOLD_FLOOR then
        -- low on gold: sell a lot of a resource well above its reserve
        local sell, most = nil, 0
        for _, r in ipairs({"food", "wood", "stone", "iron"}) do
            local over = (view.stock[r] or 0) - 2 * (view.reserve[r] or 0)
            if over > most then
                sell, most = r, over
            end
        end
        if sell ~= nil and VC.decide(memory, "trade_sell_" .. sell, "Sell 100 " .. sell .. " for gold?", false) == true then
            local code, reason = ai.trade(sell, "sell", 1)
            print(string.format("trade sell=%s result=%s reason=%s", sell, tostring(code), tostring(reason)))
        end
        return
    end
    if best == nil then
        return
    end
    if VC.decide(memory, "trade_" .. best, "Buy 100 " .. best .. " with gold?", false) == true then
        local code, reason = ai.trade(best, "buy", 1)
        print(string.format("trade buy=%s result=%s reason=%s", best, tostring(code), tostring(reason)))
    end
end

function M.clear(memory)
    if memory ~= nil then
        memory.trade = nil
    end
end

return M
