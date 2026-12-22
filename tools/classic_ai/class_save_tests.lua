-- From the repository root: a reload keeps the class values a script first read (lib/classes.lua).
package.path = "data/ai/?.lua;" .. package.path
local attack = 10
ai = {
    class = function(t)
        if t == "nothing" then return nil end
        return {type = t, epoch = 3, hp = 50, attack = attack, cost = {food = 0, wood = attack, gold = 5}}
    end,
}
local function fresh()
    package.loaded["lib.classes"] = nil
    return require("lib.classes")
end
local memory = {}
local played = fresh()
local a, b = played.reader("a", {}), played.reader("b", false)
played.bind(memory)
assert(a("raft").attack == 10 and next(a("nothing")) == nil and b("nothing") == false)
attack = 12
-- Each reader keeps its own first look.
assert(a("raft").attack == 10 and b("raft").attack == 12)
local saved = {classes = {a = {raft = memory.classes.a.raft}, b = {raft = memory.classes.b.raft}}}
attack = 15
local loaded = fresh()
local la, lb, lc = loaded.reader("a", {}), loaded.reader("b", false), loaded.reader("c", {})
loaded.bind(saved)
for _, r in ipairs({{la, a}, {lb, b}}) do
    local new, old = r[1]("raft"), r[2]("raft")
    assert(new.attack == old.attack and new.cost.wood == old.cost.wood and new.cost.gold == 5 and new.hp == 50)
    assert(new.range == nil and new.cost.iron == nil and new.epoch == 3)
end
assert(lc("raft").attack == 15 and la("galley").attack == 15)
print("class save checks passed")
