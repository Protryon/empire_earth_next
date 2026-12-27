//! The page fetches and caches compressed bytes. The decoder worker verifies
//! their hash and runs the game's PNG reader in a separate WASM instance.
use ee_play::stream::{Asset, Entry, Tier};
use wasm_bindgen::{prelude::wasm_bindgen, JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, Cache, RequestInit, Response};

pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub rgba: js_sys::Uint8Array,
}

async fn open_cache(window: &web_sys::Window) -> Option<Cache> {
    let storage = window.caches().ok()?;
    // Keep the original cache name so existing installations reuse their verified PNGs.
    JsFuture::from(storage.open("ee-probe-png-v1")).await.ok()?.dyn_into().ok()
}

pub async fn fetch(
    root: &str,
    entry: &Entry,
    tier: Tier,
    signal: AbortSignal,
    decode: js_sys::Function,
) -> Result<Decoded, JsValue> {
    let (path, asset, scale) = match tier {
        Tier::Original => ("original", &entry.original, 1),
        Tier::Upscale => ("4x", entry.upscale.as_ref().ok_or("missing variant")?, 4),
    };
    let hash = &asset.sha256;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) || asset.bytes > 8 << 20 {
        return Err("bad texture manifest".into());
    }
    let dimensions = [
        entry.width.checked_mul(scale).ok_or("width overflow")?,
        entry.height.checked_mul(scale).ok_or("height overflow")?,
    ];
    if !dimensions.iter().all(|side| (1..=4096).contains(side)) {
        return Err("texture dimensions outside supported range".into());
    }

    let url = format!("{root}/{path}/{hash}.png");
    let window = web_sys::window().ok_or("no window")?;
    let cache = open_cache(&window).await;
    if let Some(store) = &cache {
        if let Ok(hit) = JsFuture::from(store.match_with_str(&url)).await {
            if let Ok(response) = hit.dyn_into::<Response>() {
                let result = unpack(response, asset, dimensions, &signal, &decode).await;
                if result.is_ok() || signal.aborted() {
                    return result;
                }
                // A broken local entry gets one repair attempt from the network.
                let _ = JsFuture::from(store.delete_with_str(&url)).await;
            }
        }
    }
    let options = RequestInit::new();
    options.set_signal(Some(&signal));
    let response: Response = JsFuture::from(window.fetch_with_str_and_init(&url, &options)).await?.dyn_into()?;
    if !response.ok() {
        return Err(format!("texture HTTP {}", response.status()).into());
    }
    let copy = cache.as_ref().and_then(|_| response.clone().ok());
    let picture = unpack(response, asset, dimensions, &signal, &decode).await?;
    if let (Some(store), Some(copy)) = (cache, copy) {
        // The player can still use the verified texture when storage is full.
        let _ = JsFuture::from(store.put_with_str(&url, &copy)).await;
    }
    Ok(picture)
}

async fn unpack(
    response: Response,
    asset: &Asset,
    dimensions: [u32; 2],
    signal: &AbortSignal,
    decode: &js_sys::Function,
) -> Result<Decoded, JsValue> {
    let buffer: js_sys::ArrayBuffer = JsFuture::from(response.array_buffer()?).await?.dyn_into()?;
    if signal.aborted() || buffer.byte_length() as usize != asset.bytes {
        return Err("bad texture size".into());
    }
    let size = js_sys::Uint32Array::from(dimensions.as_slice());
    let metadata = js_sys::Array::of3(&asset.sha256.as_str().into(), &asset.bytes.into(), &size);
    let promise = decode.call2(&JsValue::UNDEFINED, &buffer, &metadata)?;
    let rgba: js_sys::Uint8Array = JsFuture::from(promise.dyn_into::<js_sys::Promise>()?).await?.dyn_into()?;
    let [width, height] = dimensions;
    if signal.aborted() || rgba.length() != width * height * 4 {
        return Err("unexpected texture result".into());
    }
    Ok(Decoded { width, height, rgba })
}

#[wasm_bindgen]
pub fn decode_texture(data: Vec<u8>, sha256: String, bytes: usize, dimensions: &[u32]) -> Result<Vec<u8>, JsValue> {
    let &[width, height] = dimensions else {
        return Err("expected texture width and height".into());
    };
    let asset = Asset { sha256, bytes };
    if !asset.verify(&data)
        || data.get(16..20) != Some(&width.to_be_bytes())
        || data.get(20..24) != Some(&height.to_be_bytes())
    {
        return Err("texture checksum or dimensions mismatch".into());
    }
    let mut png = ee_base::png::png_to_texture(&[&data]).map_err(|e| String::from_utf8_lossy(&e.0).into_owned())?;
    let frame = png.frames.pop().ok_or("empty PNG")?;
    if (frame.width, frame.height) != (width, height) {
        return Err("unexpected decoded dimensions".into());
    }
    let rgba = match frame.channels {
        4 => frame.pixels,
        3 => frame.pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        _ => return Err("unexpected channels".into()),
    };
    Ok(rgba)
}
