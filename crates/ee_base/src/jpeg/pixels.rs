//! From coefficients to colours: the inverse transform, the wider chroma and the conversion.

use super::*;

/// jdcoefct.c `decompress_smooth_data`'s block (bx, by) of `c`: the coefficients AC01, AC10, AC20, AC11 and AC02,
/// where still zero and not known to be exact, estimated from the DC values of the block and its eight neighbours
/// (the edge blocks their own neighbours), per K.8 (INT32 arithmetic).
pub(super) fn smoothed(c: &Comp, q: &[u16; 64], bx: usize, by: usize) -> [i16; 64] {
    let dc = |x: usize, y: usize| c.coefs[y * c.bw + x][0] as i32;
    let (py, ny) = (by.saturating_sub(1), if by + 1 == c.hib { by } else { by + 1 });
    let (px, nx) = (bx.saturating_sub(1), if bx + 1 == c.wib { bx } else { bx + 1 });
    let (dc1, dc2, dc3) = (dc(px, py), dc(bx, py), dc(nx, py));
    let (dc4, dc5, dc6) = (dc(px, by), dc(bx, by), dc(nx, by));
    let (dc7, dc8, dc9) = (dc(px, ny), dc(bx, ny), dc(nx, ny));
    let q00 = q[0] as i32;
    let mut w = c.coefs[by * c.bw + bx];
    // (coefficient position, coef_bits index, quantizer, numerator factor and DC sum)
    let est = [
        (1, 1, 36, dc4.wrapping_sub(dc6)),
        (8, 2, 36, dc2.wrapping_sub(dc8)),
        (16, 3, 9, dc2.wrapping_add(dc8).wrapping_sub(dc5.wrapping_mul(2))),
        (9, 4, 5, dc1.wrapping_sub(dc3).wrapping_sub(dc7).wrapping_add(dc9)),
        (2, 5, 9, dc4.wrapping_add(dc6).wrapping_sub(dc5.wrapping_mul(2))),
    ];
    for (pos, bits, k, d) in est {
        let al = c.coef_bits[bits];
        if al == 0 || w[pos] != 0 {
            continue;
        }
        let qk = q[pos] as i32;
        let num = (k * q00).wrapping_mul(d);
        let clamp = |p: i32| if al > 0 && p >= (1 << al) { (1 << al) - 1 } else { p };
        let pred = if num >= 0 {
            clamp((qk << 7).wrapping_add(num) / (qk << 8))
        } else {
            -clamp((qk << 7).wrapping_sub(num) / (qk << 8))
        };
        w[pos] = pred as i16;
    }
    w
}

/// jdmaster.c `prepare_range_limit_table`: the table from `table - (MAXJSAMPLE+1)`; sample_range_limit is at 256,
/// the IDCT's at 256 + 128.
pub fn range_limit() -> Vec<u8> {
    let mut t = vec![0u8; 5 * 256 + 128];
    for i in 0..256 {
        t[256 + i] = i as u8;
    }
    let base = 256 + 128;
    for v in t.iter_mut().take(base + 512).skip(base + 128) {
        *v = 255;
    }
    for v in t.iter_mut().take(base + 896).skip(base + 512) {
        *v = 0;
    }
    for i in 0..128 {
        t[base + 896 + i] = t[256 + i];
    }
    t
}

/// jdcolor.c `build_ycc_rgb_table`.
pub struct YccTables {
    pub cr_r: [i32; 256],
    pub cb_b: [i32; 256],
    pub cr_g: [i32; 256],
    pub cb_g: [i32; 256],
}

impl YccTables {
    pub fn new() -> Self {
        let fix = |x: f64| (x * 65536.0 + 0.5) as i32;
        let half = 1i32 << 15;
        let mut t = YccTables { cr_r: [0; 256], cb_b: [0; 256], cr_g: [0; 256], cb_g: [0; 256] };
        for i in 0..256usize {
            let x = i as i32 - 128;
            t.cr_r[i] = (fix(1.40200).wrapping_mul(x).wrapping_add(half)) >> 16;
            t.cb_b[i] = (fix(1.77200).wrapping_mul(x).wrapping_add(half)) >> 16;
            t.cr_g[i] = (-fix(0.71414)).wrapping_mul(x);
            t.cb_g[i] = (-fix(0.34414)).wrapping_mul(x).wrapping_add(half);
        }
        t
    }
}

impl Default for YccTables {
    fn default() -> Self {
        Self::new()
    }
}

/// jdsample.c `h2v1_fancy_upsample` for one row (`ds_w` > 2).
pub fn fancy_h2v1(inp: &[u8], ds_w: usize, out: &mut [u8]) {
    let g = |i: usize| inp[i] as i32;
    let mut o = 0;
    out[o] = inp[0];
    out[o + 1] = ((g(0) * 3 + g(1) + 2) >> 2) as u8;
    o += 2;
    for i in 1..ds_w - 1 {
        let v = g(i) * 3;
        out[o] = ((v + g(i - 1) + 1) >> 2) as u8;
        out[o + 1] = ((v + g(i + 1) + 2) >> 2) as u8;
        o += 2;
    }
    let last = ds_w - 1;
    if o + 1 < out.len() {
        out[o] = ((g(last) * 3 + g(last - 1) + 1) >> 2) as u8;
        out[o + 1] = inp[last];
    }
}

/// jdsample.c `h2v2_fancy_upsample` for one output row: `near` the nearest input row, `far` the next nearest.
pub fn fancy_h2v2(near: &[u8], far: &[u8], ds_w: usize, out: &mut [u8]) {
    let col = |i: usize| near[i] as i32 * 3 + far[i] as i32;
    let mut this = col(0);
    let mut next = col(1);
    out[0] = ((this * 4 + 8) >> 4) as u8;
    out[1] = ((this * 3 + next + 7) >> 4) as u8;
    let mut last = this;
    this = next;
    let mut o = 2;
    for i in 2..ds_w {
        next = col(i);
        out[o] = ((this * 3 + last + 8) >> 4) as u8;
        out[o + 1] = ((this * 3 + next + 7) >> 4) as u8;
        last = this;
        this = next;
        o += 2;
    }
    if o + 1 < out.len() {
        out[o] = ((this * 3 + last + 8) >> 4) as u8;
        out[o + 1] = ((this * 4 + 7) >> 4) as u8;
    }
}

/// jidctint.c `jpeg_idct_islow` (INT32 is 32 bits, the Windows build's `long`): one block into 8 rows of `out`,
/// `pitch` apart. `range` is the IDCT range limit table.
pub fn idct_islow(coef: &[i16; 64], quant: &[u16; 64], range: &[u8], out: &mut [u8], pitch: usize) {
    const CB: u32 = 13;
    const P1: u32 = 2;
    let m = |a: i32, b: i32| a.wrapping_mul(b);
    let descale = |x: i32, n: u32| x.wrapping_add(1 << (n - 1)) >> n;
    let mut ws = [0i32; 64];
    for c in 0..8 {
        let dq = |r: usize| (coef[r * 8 + c] as i32).wrapping_mul(quant[r * 8 + c] as i32);
        if (1..8).all(|r| coef[r * 8 + c] == 0) {
            let dc = dq(0).wrapping_shl(P1);
            for r in 0..8 {
                ws[r * 8 + c] = dc;
            }
            continue;
        }
        let (z2, z3) = (dq(2), dq(6));
        let z1 = m(z2.wrapping_add(z3), 4433);
        let tmp2 = z1.wrapping_add(m(z3, -15137));
        let tmp3 = z1.wrapping_add(m(z2, 6270));
        let (z2, z3) = (dq(0), dq(4));
        let tmp0 = z2.wrapping_add(z3).wrapping_shl(CB);
        let tmp1 = z2.wrapping_sub(z3).wrapping_shl(CB);
        let (t10, t13, t11, t12) =
            (tmp0.wrapping_add(tmp3), tmp0.wrapping_sub(tmp3), tmp1.wrapping_add(tmp2), tmp1.wrapping_sub(tmp2));
        let (o0, o1, o2, o3) = odd(dq(7), dq(5), dq(3), dq(1));
        let d = |x: i32| descale(x, CB - P1);
        ws[c] = d(t10.wrapping_add(o3));
        ws[7 * 8 + c] = d(t10.wrapping_sub(o3));
        ws[8 + c] = d(t11.wrapping_add(o2));
        ws[6 * 8 + c] = d(t11.wrapping_sub(o2));
        ws[2 * 8 + c] = d(t12.wrapping_add(o1));
        ws[5 * 8 + c] = d(t12.wrapping_sub(o1));
        ws[3 * 8 + c] = d(t13.wrapping_add(o0));
        ws[4 * 8 + c] = d(t13.wrapping_sub(o0));
    }
    for r in 0..8 {
        let w = &ws[r * 8..r * 8 + 8];
        let o = &mut out[r * pitch..r * pitch + 8];
        let lim = |x: i32| range[(x & 1023) as usize];
        if w[1..].iter().all(|&v| v == 0) {
            let v = lim(descale(w[0], P1 + 3));
            o.fill(v);
            continue;
        }
        let (z2, z3) = (w[2], w[6]);
        let z1 = m(z2.wrapping_add(z3), 4433);
        let tmp2 = z1.wrapping_add(m(z3, -15137));
        let tmp3 = z1.wrapping_add(m(z2, 6270));
        let tmp0 = w[0].wrapping_add(w[4]).wrapping_shl(CB);
        let tmp1 = w[0].wrapping_sub(w[4]).wrapping_shl(CB);
        let (t10, t13, t11, t12) =
            (tmp0.wrapping_add(tmp3), tmp0.wrapping_sub(tmp3), tmp1.wrapping_add(tmp2), tmp1.wrapping_sub(tmp2));
        let (o0, o1, o2, o3) = odd(w[7], w[5], w[3], w[1]);
        let d = |x: i32| lim(descale(x, CB + P1 + 3));
        o[0] = d(t10.wrapping_add(o3));
        o[7] = d(t10.wrapping_sub(o3));
        o[1] = d(t11.wrapping_add(o2));
        o[6] = d(t11.wrapping_sub(o2));
        o[2] = d(t12.wrapping_add(o1));
        o[5] = d(t12.wrapping_sub(o1));
        o[3] = d(t13.wrapping_add(o0));
        o[4] = d(t13.wrapping_sub(o0));
    }
}

/// The odd part (figure 8 of the paper jidctint.c follows) -> tmp0..tmp3.
fn odd(t0: i32, t1: i32, t2: i32, t3: i32) -> (i32, i32, i32, i32) {
    let m = |a: i32, b: i32| a.wrapping_mul(b);
    let z1 = t0.wrapping_add(t3);
    let z2 = t1.wrapping_add(t2);
    let z3 = t0.wrapping_add(t2);
    let z4 = t1.wrapping_add(t3);
    let z5 = m(z3.wrapping_add(z4), 9633);
    let t0 = m(t0, 2446);
    let t1 = m(t1, 16819);
    let t2 = m(t2, 25172);
    let t3 = m(t3, 12299);
    let z1 = m(z1, -7373);
    let z2 = m(z2, -20995);
    let z3 = m(z3, -16069).wrapping_add(z5);
    let z4 = m(z4, -3196).wrapping_add(z5);
    (
        t0.wrapping_add(z1).wrapping_add(z3),
        t1.wrapping_add(z2).wrapping_add(z4),
        t2.wrapping_add(z2).wrapping_add(z3),
        t3.wrapping_add(z1).wrapping_add(z4),
    )
}
