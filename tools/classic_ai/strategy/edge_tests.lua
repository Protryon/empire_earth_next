-- Exercise the exact helper installed in a prepared edge_push overlay.
local f = assert(io.open(assert(arg[1]) .. "/classic_lua/army.lua"))
local text = f:read("*a")
f:close()
local function extract(from, to)
    local first = assert(text:find("local function " .. from .. "(", 1, true))
    local last = assert(text:find("local function " .. to .. "(", first, true))
    return text:sub(first, last - 1)
end
local hp, attack, ids = {}, {}, {}
local env = setmetatable({
    G = {role=function(a, role) return a[role] end},
    ai = {
        class=function() return {attack=4} end,
        get=function() return {hp=hp, attack=attack} end,
        keys=function(t) return t[1] and {1} or {} end,
    },
    print=function() end,
}, {__index=_G})
local source = extract("foe_strength", "push_candidates") .. extract("edge_push", "push_step")
local edge = assert(load(source .. "return edge_push", "edge", "t", env))()
local view = {time=60000, epoch=3, enemies={{}}, threat_strength=0}
local a = {hits={}}
local towers = {}
for _, v in ipairs({20,40,5,30,29}) do
    towers[#towers+1] = {type="tower", building=true, hp=v}
end
local function send(foe)
    return edge(view, a, ids, foe, towers, {max=48, min=20, tower_k=4, ratio=200})
end
for i=1,31 do ids[i],hp[i],attack[i] = i,10,1 end
assert(not send(0), "leave twelve at home")
ids[32],hp[32],attack[32] = 32,10000,100
assert(send(30)==20, "the two strongest buildings count regardless of order")
assert(not send(31), "troops left at home must not count")
view.epoch=2
assert(not send(0))
view.epoch,view.threat_strength=3,1
assert(not send(0))
view.threat_strength,a.raid=0,{}
assert(not send(0))
a.raid,a.hits[1]=nil,{t=30000}
assert(not send(0))
view.time=60001
assert(send(0)==20)
view.enemies[2]={}
assert(not send(0))
view.enemies[2]=nil
for i=33,84 do ids[i],hp[i],attack[i]=i,10,1 end
assert(send(0)==48)
print("edge push checks passed")
