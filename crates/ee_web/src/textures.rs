//! Keep originals resident during a 4x request. Limit concurrent decodes,
//! uploads per animation frame and memory retained for off-screen materials.
use crate::{
    assets::Assets,
    download::{self, Decoded},
    gpu::{Gpu, Image},
    scene::DrawList,
    stream::{Request, Stream, Tier},
};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
};
use wasm_bindgen_futures::spawn_local;
use web_sys::AbortController;

const MAX_IN_FLIGHT: usize = 4;
const BUDGET: usize = 192 << 20;
const UPLOAD: usize = 8 << 20;

struct Slot {
    stream: Stream<Image>,
    pending: Option<(Request, AbortController)>,
    last: u64,
    bytes: usize,
    high: usize,
}

struct Delivery {
    name: String,
    request: Request,
    image: Option<Decoded>,
}

pub struct Textures {
    slots: HashMap<String, Slot>,
    incoming: Rc<RefCell<VecDeque<Delivery>>>,
    decode: js_sys::Function,
    pub high: bool,
    pub root: String,
    pub generation: u64,
}

impl Textures {
    pub fn new(decode: js_sys::Function, high: bool, root: String) -> Self {
        Self { slots: HashMap::new(), incoming: Default::default(), decode, high, root, generation: 0 }
    }
    pub fn get(&self, name: &str) -> Option<&Image> {
        self.slots.get(name)?.stream.current()
    }
    pub fn select(&mut self, high: bool) {
        self.high = high;
        for slot in self.slots.values_mut() {
            if slot.stream.select(high) {
                if let Some((_, abort)) = slot.pending.take() {
                    abort.abort()
                }
            }
            if !high {
                slot.high = 0
            }
        }
    }

    fn queue(&mut self, assets: &Rc<Assets>, key: &str, high: bool, remaining: usize) -> usize {
        let Some(entry) = assets.images.get(key) else { return 0 };
        let slot = self.slots.entry(key.to_string()).or_insert_with(|| Slot {
            stream: Stream::new(self.high, entry.upscale.is_some()),
            pending: None,
            last: 0,
            bytes: 0,
            high: 0,
        });
        slot.last = self.generation;
        let cost = entry.width as usize * entry.height as usize * if high { 64 } else { 4 };
        if slot.pending.is_some() || high != slot.stream.current().is_some() || high && cost > remaining {
            return 0;
        }
        let Ok(controller) = AbortController::new() else { return 0 };
        let Some(request) = slot.stream.request() else { return 0 };
        let signal = controller.signal();
        slot.pending = Some((request, controller));
        let name = key.to_string();
        let root = self.root.clone();
        let incoming = self.incoming.clone();
        let source = assets.clone();
        let decode = self.decode.clone();
        spawn_local(async move {
            let image = download::fetch(&root, &source.images[&name], request.tier, signal.clone(), decode).await;
            if !signal.aborted() {
                if let Err(reason) = &image {
                    web_sys::console::warn_2(&format!("Texture unavailable: {name}").into(), reason);
                }
                incoming.borrow_mut().push_back(Delivery { name, request, image: image.ok() });
            }
        });
        cost
    }

    pub fn prioritize(&mut self, assets: &Rc<Assets>, visible: &DrawList) {
        self.generation += 1;
        for (_, name) in visible.keys() {
            if let Some(slot) = self.slots.get_mut(name) {
                slot.last = self.generation
            }
        }
        let mut resident = self.resident();
        if resident > BUDGET * 3 / 4 {
            let mut cold = self
                .slots
                .iter()
                .filter(|(_, s)| s.last != self.generation && s.pending.is_none())
                .map(|(name, s)| (s.last, name.clone(), s.bytes + s.high))
                .collect::<Vec<_>>();
            cold.sort_unstable();
            for (_, name, n) in cold {
                if resident <= BUDGET / 2 {
                    break;
                }
                self.slots.remove(&name);
                resident -= n;
            }
        }
        let mut busy = 0;
        for (key, s) in &self.slots {
            if let Some((request, _)) = &s.pending {
                busy += 1;
                let entry = &assets.images[key];
                resident +=
                    entry.width as usize * entry.height as usize * if request.tier == Tier::Original { 4 } else { 64 };
            }
        }
        for high in [false, true] {
            if high && !self.high {
                break;
            }
            for (_, name) in visible.keys() {
                if busy >= MAX_IN_FLIGHT {
                    return;
                }
                let bytes = self.queue(assets, name, high, BUDGET.saturating_sub(resident));
                if bytes > 0 {
                    busy += 1;
                    resident += bytes
                }
            }
        }
    }

    pub fn upload(&mut self, gpu: &Gpu) -> bool {
        let mut bytes = 0;
        let mut changed = false;
        let mut items = self.incoming.borrow_mut();
        while let Some(next) = items.front() {
            let cost = next.image.as_ref().map_or(0, |pic| pic.rgba.length() as usize);
            if bytes > 0 && bytes + cost > UPLOAD {
                break;
            }
            let Some(Delivery { name, request, image }) = items.pop_front() else { break };
            let Some(slot) = self.slots.get_mut(&name) else { continue };
            if slot.pending.as_ref().map(|(r, _)| *r) != Some(request) {
                continue;
            }
            slot.pending = None;
            let image = image.map(|pic| gpu.image(pic.width, pic.height, &pic.rgba.to_vec()));
            if slot.stream.complete(request, image) {
                if request.tier == Tier::Original {
                    slot.bytes = cost
                } else {
                    slot.high = cost
                }
                bytes += cost;
                changed = true;
            }
        }
        changed
    }

    fn resident(&self) -> usize {
        self.slots.values().map(|s| s.bytes + s.high).sum()
    }

    pub fn stats(&self) -> [u32; 5] {
        let (mut loaded, mut high, mut active, mut failed) = (0, 0, 0, 0);
        for s in self.slots.values() {
            loaded += u32::from(s.bytes > 0);
            high += u32::from(s.high > 0);
            active += u32::from(s.pending.is_some());
            failed += u32::from(matches!(s.stream.status(), "failed" | "fallback"));
        }
        [loaded, high, active, failed, self.resident() as u32]
    }
}

impl Drop for Textures {
    fn drop(&mut self) {
        for s in self.slots.values() {
            if let Some((_, abort)) = &s.pending {
                abort.abort()
            }
        }
    }
}
