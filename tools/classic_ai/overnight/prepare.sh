#!/usr/bin/env bash
# From the checkout root, create an overlay for copper.py --candidate DIR/classic_lua.
set -euo pipefail
out=${1:?supply a fresh relative directory}
shift
if [[ $# == 0 || "$out" == /* || -e "$out" ]]; then
    echo 'Expected a fresh relative directory and one or more policies' >&2
    exit 2
fi
patches=tools/classic_ai
mkdir -p "$out/classic_lua"
apply_policy() {
    local patch=$1 module
    module=$(awk '/^--- a\/classic_lua\// {sub(/^a\//, "", $2); print $2; exit}' "$patch")
    if [[ ! -e "$out/$module" ]]; then
        cp "data/ai/$module" "$out/$module"
    fi
    git apply --directory="$out" "$patch"
}
for policy in "$@"; do
    case "$policy" in
        solo40|solo50|cover|watch|responsive|solo_plain)
            for part in guard screen press; do
                apply_policy "$patches/hospital_$part.patch"
            done
            sed -i 's/^M.escort = true/M.escort = false/' "$out/classic_lua/army.lua"
            if [[ "$policy" != solo_plain ]]; then
                sed -i 's/^M.intercept = false/M.intercept = true/' "$out/classic_lua/army.lua"
            fi
            if [[ "$policy" == solo50 || "$policy" == cover ]]; then
                apply_policy "$patches/hospital_early.patch"
            fi
            if [[ "$policy" == watch || "$policy" == responsive ]]; then
                apply_policy "$patches/overnight/watch.patch"
            fi
            if [[ "$policy" == responsive ]]; then
                apply_policy "$patches/overnight/responsive.patch"
            fi
            if [[ "$policy" == cover ]]; then
                apply_policy "$patches/overnight/cover.patch"
            fi
            ;;
        safe_mine)
            apply_policy "$patches/pilots/mine.patch"
            apply_policy "$patches/pilots/safe_mine.patch"
            ;;
        edge_push) apply_policy "$patches/strategy/edge_push.patch" ;;
        fast_metals|metal_budget|metal_surplus|metal_hold)
            apply_policy "$patches/pilots/metals.patch"
            apply_policy "$patches/pilots/fast_metals.patch"
            if [[ "$policy" != fast_metals ]]; then
                apply_policy "$patches/pilots/metal_budget.patch"
            fi
            if [[ "$policy" == metal_surplus || "$policy" == metal_hold ]]; then
                apply_policy "$patches/pilots/metal_surplus.patch"
            fi
            if [[ "$policy" == metal_hold ]]; then
                apply_policy "$patches/pilots/metal_hold.patch"
            fi
            ;;
        retry|garrison_only|paid|mine|metals|stats|queued|probe|unfiltered|copper_only|worker_room|small_raid|recheck_site|tower_fire)
            apply_policy "$patches/pilots/$policy.patch"
            ;;
        shortage|drops|budget|reserve|flank|timber|cohort|buffer)
            apply_policy "$patches/overnight/$policy.patch"
            ;;
        *) echo "Unknown policy $policy" >&2; exit 2 ;;
    esac
done
