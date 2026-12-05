-- Dedicated Lua tests for the Age of AI voice/persona modules. Run from the repository root:
--   lua tests/llm/voice_test.lua
-- The game's `ai` table is stubbed; no game or data files beyond data/ai are needed.
package.path = "data/ai/?.lua;data/ai/?/init.lua;" .. package.path

local said, moved, traded, asked = {}, {}, {}, {}
local stub_soldiers, stub_seen, stub_answer = {}, {}, "LLM line"
local stub_players = {}

ai = {
    say = function(text) said[#said + 1] = text; return true end,
    random = function(a, b) return a end,
    time = function() return 1000 end,
    me = function() return 1 end,
    players = function() return stub_players end,
    class = function(t)
        if t == "b_barracks" or t == "b_town_center" then return {category = "building"} end
        return {category = "soldier"}
    end,
    unit = function(id) return {type = id == 1 and "b_barracks" or "inf01_clubman"} end,
    units = function(f)
        if f ~= nil and f.category == "soldier" then return stub_soldiers end
        return {}
    end,
    seen = function(f) return stub_seen end,
    get = function(ids, fields) return {x = {5}, y = {6}} end,
    move = function(ids, x, y) moved[#moved + 1] = {#ids, x, y}; return #ids end,
    trade = function(r, way, n) traded[#traded + 1] = {r, way, n}; return "done", "ok" end,
    request_help = function(player, n) asked[#asked + 1] = {player, n}; return 1 end,
    llm = function(a, b)
        if type(a) == "string" then return 1 end
        return stub_answer, 1
    end,
}

local S = require("ageofai.settings")
local P = require("ageofai.personas")
local V = require("ageofai.voice")
local F = require("ageofai.flavour")
local T = require("ageofai.trade")

local function check(ok, what)
    if not ok then error(what, 2) end
end

-- titles: the generated .eeai expressions are functions over epoch, conquests, conquered
local baumeister = P.get("baumeister")
check(type(baumeister.title) == "function", "baumeister title")
check(baumeister.title(1, 0, 0) == "Master Builder", "early title")
check(baumeister.title(7, 0, 0) == "Grand Architect", "middle title")
check(baumeister.title(10, 0, 0) == "Chief Engineer", "late title")
local eroberer = P.get("eroberer")
check(eroberer.title(1, 5, 0) == "Great Khan", "conquest title")

-- predefined voice lines with the LLM off
S.llm_enabled = false
said = {}
local memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
check(V.say(memory, "under_attack") == true, "predefined line said")
check(#said == 1, "one predefined line")

-- LLM flavour: queued, then polled in step
S.llm_enabled = true
said = {}
stub_answer = "the enemy is at the gate"
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
check(V.say(memory, "under_attack") == true, "llm line queued")
check(#said == 0, "no line before the answer")
V.step({time = 1000, epoch = 0}, memory)
check(#said == 1 and said[1] == stub_answer, "llm line said")
check(memory.voice.flavour_history ~= nil and memory.voice.flavour_history[1] == stub_answer, "flavour memory")

-- fallback pause says nothing when the model is off
S.llm_enabled = false
S.llm_fallback = "pause"
said = {}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
check(V.say(memory, "under_attack") == false and #said == 0, "pause fallback")
S.llm_fallback = "rules"

-- tribute events are aggregated into one thanks/small line
S.llm_enabled = false
said = {}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
F.step({time = 1000, epoch = 0}, memory,
    {{kind = "tribute", player = 2, amount = 40}, {kind = "tribute", player = 2, amount = 60}})
check(#said == 1 and said[1] == "A generous gift. It will be remembered.", "aggregate tribute")

-- no soldier to help an ally
said = {}
stub_soldiers, stub_seen = {}, {10}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
F.step({time = 1000, epoch = 0, town_x = 1, town_y = 1}, memory, {{kind = "defend_player", player = 2}})
check(#said == 1 and said[1] == "We have no troops to spare.", "help_none")

-- soldiers move to the ally and come home
said, moved = {}, {}
stub_soldiers, stub_seen = {1, 2, 3}, {10}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
F.step({time = 1000, epoch = 0, town_x = 1, town_y = 1}, memory, {{kind = "defend_player", player = 2}})
check(#said == 1 and said[1] == "Help is on the way.", "help_land")
check(#moved == 1 and moved[1][2] == 5 and moved[1][3] == 6, "soldiers moved to the ally")
F.step({time = 62000, epoch = 0, town_x = 7, town_y = 8}, memory, {})
check(#moved == 2 and moved[2][2] == 7 and moved[2][3] == 8, "soldiers came home")

-- a help_request event is the same response
said, moved = {}, {}
stub_soldiers, stub_seen = {1, 2, 3}, {10}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
F.step({time = 1000, epoch = 0, town_x = 1, town_y = 1}, memory, {{kind = "help_request", player = 2, count = 3}})
check(#said == 1 and said[1] == "Help is on the way.", "help_request")
check(#moved == 1, "help_request moved soldiers")

-- an attacked building asks allied AIs for help
said, moved, asked = {}, {}, {}
stub_players = {{id = 2, ally = true, alive = true, me = false}}
stub_soldiers = {}
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
F.step({time = 1000, epoch = 0, town_x = 1, town_y = 1}, memory, {{kind = "attacked", unit = 1}})
check(#asked == 1 and asked[1][1] == 2 and asked[1][2] == 3, "asked an ally for help")
stub_players = {}

-- trading: the model's yes buys the short resource; no means no trade
S.llm_enabled, S.llm_decide, S.llm_trade = true, true, true
said, traded = {}, {}
stub_answer = "ACCEPT"
memory = {persona = {id = "balanced", name = "Balanced", trait = {}}}
local view = {
    time = 1000000, epoch = 0,
    stock = {food = 500, wood = 10, stone = 500, gold = 500, iron = 500},
    reserve = {food = 0, wood = 100, stone = 0, gold = 0, iron = 0},
}
T.step(view, memory)
view.time = 2000000
memory.trade.t = 0
T.step(view, memory)
check(#traded == 1 and traded[1][1] == "wood" and traded[1][2] == "buy", "trading buy")

-- decide: the rule default stands when the model is off
S.llm_decide = false
check(V.decide(memory, "k", "question", false) == false, "decide default off")

print("VOICE TESTS PASS")
