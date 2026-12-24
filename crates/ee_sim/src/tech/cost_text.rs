//! The text of what a node costs (was EETechTreeNode.cpp's `GetCostString`).

use crate::game_ids::ResourceType;
use ee_base::string_ids as ids;
use ee_base::util::strings::resource_string;

/// The resources of `GetCostString` in its order, with their names' string ids (`IDS_RESOURCE_NAME_*`).
const COST_RESOURCES: [(ResourceType, u32); 5] = [
    (ResourceType::FOOD, ids::IDS_RESOURCE_NAME_FOOD),
    (ResourceType::GOLD, ids::IDS_RESOURCE_NAME_GOLD),
    (ResourceType::IRON, ids::IDS_RESOURCE_NAME_IRON),
    (ResourceType::STONE, ids::IDS_RESOURCE_NAME_STONE),
    (ResourceType::WOOD, ids::IDS_RESOURCE_NAME_WOOD),
];

/// `EETechTreeNode::GetCostString`: "Food: n Gold: n Iron: n Stone: n Wood: n " of the resources the node costs (at
/// 1.0, each shown at `scale`), wood named carbon when `carbon`. A missing string keeps the name before it, as the
/// C++'s failed `GetString` left it.
pub fn cost_string(cost: &mut dyn FnMut(ResourceType, f32) -> i32, scale: f32, carbon: bool) -> String {
    let mut text = String::new();
    let mut name = String::new();
    for (resource, id) in COST_RESOURCES {
        if cost(resource, 1.0) <= 0 {
            continue;
        }
        let id = if resource == ResourceType::WOOD && carbon { ids::IDS_CARBON } else { id };
        if let Some(s) = resource_string(id as u16) {
            name = s.to_string();
        }
        text.push_str(&name);
        text.push_str(": ");
        text.push_str(&cost(resource, scale).to_string());
        text.push(' ');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_text() {
        let costs = [0, 0, 50, 0, 20, 0, 7];
        let mut cost = |r: ResourceType, s: f32| (costs[r.index()] as f32 * s) as i32;
        assert_eq!(cost_string(&mut cost, 2.0, false), "Food: 100 Iron: 14 Stone: 40 ");
        let mut wood = |r: ResourceType, _s: f32| if r == ResourceType::WOOD { 5 } else { 0 };
        assert_eq!(cost_string(&mut wood, 1.0, true), "Carbon: 5 ");
        assert_eq!(cost_string(&mut wood, 1.0, false), "Wood: 5 ");
        assert_eq!(cost_string(&mut |_, _| 0, 1.0, false), "");
    }
}
