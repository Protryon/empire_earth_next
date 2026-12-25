//! The JPEG decoder (R6 WON round 41, moved here from ee_won_gui when libjpeg left the tree): libjpeg 6b's decode
//! in Rust, as WONGUI's JPGDecoder ran it, with JPGDecoder's settings: the default decompression parameters (the
//! slow integer IDCT, fancy upsampling, no scaling, no quantization, no block smoothing needed by complete files),
//! JPGDecoder's source manager (4 KB reads, a fake end of image after the data, a fatal error on an empty file, an
//! error for a skip past the end) and its error manager (a fatal error is [`JpegError::Malformed`]). Its users: the
//! lobby's and the scenario introduction's pictures.
//!
//! What is libjpeg's here, statement for statement where it decides the output: the marker reader (jdmarker.c:
//! SOI, SOF0/1/2/9/10, DHT, DQT, DRI, SOS, the JFIF APP0 and Adobe APP14 markers, the skipped APPn, COM, DNL and DAC
//! segments, the restart markers and their resync), the colour space choice (jdapimin.c), the frame checks and
//! block geometry (jdinput.c), the Huffman tables (jdhuff.c `jpeg_make_d_derived_tbl`) and the sequential and
//! progressive entropy decoders with their bit buffer, zero fill past a marker and insufficient-data rule (jdhuff.c,
//! jdphuff.c), the quantization tables latched at a component's first scan, the IDCT (jidctint.c with its zero
//! column and row shortcuts and 32-bit `INT32` arithmetic), the range limit table (jdmaster.c), the upsamplers
//! (jdsample.c: full size, h2v1 and h2v2 fancy, plain and integral) with jdmainct.c's context rows (the first row
//! above the top, the last real row below the bottom) and the colour converters (jdcolor.c: YCbCr, YCCK, null).
//!
//! A progressive file whose first coefficients are incomplete when it ends gets libjpeg's block smoothing
//! (jdcoefct.c `decompress_smooth_data`).
//!
//! Where it differs: a two-component image fails (JPGDecoder read three samples a pixel past the end of libjpeg's
//! row of two there). No file the lobby reads has two.
//!
//! FOLLOW-UP (the owner's decision, 2026-11-17): this hand port stays the decoder while the goldens depend on its
//! bit-exact output (ee_won_gui's golden_jpeg.txt, the lobby captures). Once the whole Rust port is done, replace
//! it with a maintained library decoder (e.g. the `zune-jpeg` crate) and re-record what depends on its pixels.

mod entropy;
mod markers;
mod pixels;

use pixels::smoothed;
pub use pixels::{fancy_h2v1, fancy_h2v2, idct_islow, range_limit, YccTables};

/// Why a file gives no picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JpegError {
    /// libjpeg's fatal error: not a JPEG, a damaged one, or a kind JPGDecoder does not read.
    Malformed,
    /// A segment longer than the file.
    PastEnd,
    /// More than [`MAX_SAMPLES`] samples, or far more than the file has bytes for.
    TooLarge,
}

impl std::fmt::Display for JpegError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            JpegError::Malformed => "not a JPEG file the game can read",
            JpegError::PastEnd => "a segment runs past the end of the file",
            JpegError::TooLarge => "too large",
        })
    }
}

impl std::error::Error for JpegError {}

type R<T> = Result<T, JpegError>;

/// The samples a picture may have: 2^30, as a PNG's (`png.rs`). A header of a few bytes can claim 65500 x 65500
/// pixels, and the planes are allocated from it before any of their data is read.
const MAX_SAMPLES: u64 = 1 << 30;

/// And more than so many for each byte of the file, past the first [`FREE_SAMPLES`]: a picture cut short is still shown,
/// but some hundred bytes may not claim gigabytes. Huffman coding takes a bit or more for each block of 64, one block
/// standing for up to 171 samples of a picture (4 x 4 luma, two colours), so a whole picture stays far below.
const SAMPLES_PER_BYTE: u64 = 4096;
const FREE_SAMPLES: u64 = 1 << 24;

/// The file's bytes and how far they are read.
pub struct SliceInput<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl SliceInput<'_> {
    fn read_max(&mut self, out: &mut [u8]) -> usize {
        let rest = self.data.get(self.pos..).unwrap_or_default();
        let n = out.len().min(rest.len());
        out[..n].copy_from_slice(&rest[..n]);
        self.pos += n;
        n
    }
    fn skip(&mut self, n: usize) -> R<()> {
        match self.pos.checked_add(n) {
            Some(end) if end <= self.data.len() => self.pos = end,
            _ => return Err(JpegError::PastEnd),
        }
        Ok(())
    }
}

/// jutils.c `jpeg_natural_order`, with its 16 extra entries for a corrupt run past the end.
pub const NATURAL_ORDER: [usize; 80] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21,
    28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54,
    47, 55, 62, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63, 63,
];

const M_SOF0: i32 = 0xc0;
const M_DHT: i32 = 0xc4;
const M_DAC: i32 = 0xcc;
const M_RST0: i32 = 0xd0;
const M_RST7: i32 = 0xd7;
const M_SOI: i32 = 0xd8;
const M_EOI: i32 = 0xd9;
const M_SOS: i32 = 0xda;
const M_DQT: i32 = 0xdb;
const M_DNL: i32 = 0xdc;
const M_DRI: i32 = 0xdd;
const M_APP0: i32 = 0xe0;
const M_APP14: i32 = 0xee;
const M_APP15: i32 = 0xef;
const M_COM: i32 = 0xfe;
const M_TEM: i32 = 0x01;

const MAX_COMPONENTS: usize = 10;
const MAX_COMPS_IN_SCAN: usize = 4;
const MAX_BLOCKS_IN_MCU: usize = 10;
const MAX_DIMENSION: u32 = 65500;
const MIN_GET_BITS: i32 = 25;
const LOOKAHEAD: i32 = 8;

/// jdhuff.h `d_derived_tbl`, with the table's values.
#[derive(Clone)]
struct Derived {
    maxcode: [i32; 18],
    valoffset: [i32; 17],
    look_nbits: [u8; 256],
    look_sym: [u8; 256],
    huffval: [u8; 256],
}

#[derive(Clone)]
struct HuffTbl {
    bits: [u8; 17],
    huffval: [u8; 256],
}

/// `jpeg_make_d_derived_tbl`: JERR_BAD_HUFF_TABLE as a failure.
fn derive(t: &HuffTbl, is_dc: bool) -> R<Derived> {
    let mut huffsize = [0u8; 257];
    let mut huffcode = [0u32; 257];
    let mut p = 0usize;
    for l in 1..=16 {
        let i = t.bits[l] as usize;
        if p + i > 256 {
            return Err(JpegError::Malformed);
        }
        for _ in 0..i {
            huffsize[p] = l as u8;
            p += 1;
        }
    }
    huffsize[p] = 0;
    let numsymbols = p;
    let mut code = 0u32;
    let mut si = huffsize[0] as u32;
    p = 0;
    while huffsize[p] != 0 {
        while huffsize[p] as u32 == si {
            huffcode[p] = code;
            p += 1;
            code = code.wrapping_add(1);
        }
        if (code as i32) >= (1i32 << si) {
            return Err(JpegError::Malformed);
        }
        code <<= 1;
        si += 1;
    }
    let mut d =
        Derived { maxcode: [0; 18], valoffset: [0; 17], look_nbits: [0; 256], look_sym: [0; 256], huffval: t.huffval };
    p = 0;
    for l in 1..=16 {
        if t.bits[l] != 0 {
            d.valoffset[l] = (p as i32).wrapping_sub(huffcode[p] as i32);
            p += t.bits[l] as usize;
            d.maxcode[l] = huffcode[p - 1] as i32;
        } else {
            d.maxcode[l] = -1;
        }
    }
    d.maxcode[17] = 0xFFFFF;
    p = 0;
    for l in 1..=LOOKAHEAD as usize {
        for _ in 1..=t.bits[l] as usize {
            let first = (huffcode[p] << (LOOKAHEAD as usize - l)) as usize;
            for lookbits in first..first + (1usize << (LOOKAHEAD as usize - l)) {
                d.look_nbits[lookbits] = l as u8;
                d.look_sym[lookbits] = t.huffval[p];
            }
            p += 1;
        }
    }
    if is_dc && t.huffval[..numsymbols].iter().any(|&s| s > 15) {
        return Err(JpegError::Malformed);
    }
    Ok(d)
}

#[derive(Clone)]
struct Comp {
    id: i32,
    h: usize,
    v: usize,
    tq: usize,
    dc_tbl: usize,
    ac_tbl: usize,
    wib: usize,
    hib: usize,
    ds_w: usize,
    ds_h: usize,
    /// The storage stride and rows in blocks (the block counts rounded up to the sampling factors).
    bw: usize,
    bh: usize,
    quant: Option<[u16; 64]>,
    coefs: Vec<[i16; 64]>,
    coef_bits: [i32; 64],
}

impl Default for Comp {
    fn default() -> Self {
        Comp {
            id: 0,
            h: 0,
            v: 0,
            tq: 0,
            dc_tbl: 0,
            ac_tbl: 0,
            wib: 0,
            hib: 0,
            ds_w: 0,
            ds_h: 0,
            bw: 0,
            bh: 0,
            quant: None,
            coefs: Vec::new(),
            coef_bits: [-1; 64],
        }
    }
}

/// One decoded picture: libjpeg's output rows, `comps` samples per pixel.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub comps: usize,
    pub gray: bool,
    pub rows: Vec<u8>,
}

/// Tries to allocate `n` values (a failed allocation is libjpeg's JERR_OUT_OF_MEMORY).
fn alloc<T: Clone>(n: usize, v: T) -> R<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(n).map_err(|_| JpegError::Malformed)?;
    out.resize(n, v);
    Ok(out)
}

struct Dec<'a, 'd> {
    input: &'a mut SliceInput<'d>,
    buf: Box<[u8; 4096]>,
    pos: usize,
    len: usize,
    start_of_file: bool,
    unread_marker: i32,
    saw_soi: bool,
    saw_sof: bool,
    progressive: bool,
    arith: bool,
    precision: i32,
    width: u32,
    height: u32,
    comps: Vec<Comp>,
    restart_interval: u32,
    saw_jfif: bool,
    saw_adobe: bool,
    adobe_transform: u8,
    dc_tbls: [Option<HuffTbl>; 4],
    ac_tbls: [Option<HuffTbl>; 4],
    quant_tbls: [Option<[u16; 64]>; 4],
    next_restart_num: i32,
    // the scan
    scan_comps: Vec<usize>,
    ss: i32,
    se: i32,
    ah: i32,
    al: i32,
    // the entropy decoder
    get_buffer: u64,
    bits_left: i32,
    insufficient: bool,
    restarts_to_go: u32,
    last_dc: [i32; MAX_COMPS_IN_SCAN],
    eobrun: u32,
    max_h: usize,
    max_v: usize,
    multi_scan: bool,
}

impl<'a, 'd> Dec<'a, 'd> {
    fn new(input: &'a mut SliceInput<'d>) -> Self {
        Dec {
            input,
            buf: Box::new([0; 4096]),
            pos: 0,
            len: 0,
            start_of_file: true,
            unread_marker: 0,
            saw_soi: false,
            saw_sof: false,
            progressive: false,
            arith: false,
            precision: 0,
            width: 0,
            height: 0,
            comps: Vec::new(),
            restart_interval: 0,
            saw_jfif: false,
            saw_adobe: false,
            adobe_transform: 0,
            dc_tbls: Default::default(),
            ac_tbls: Default::default(),
            quant_tbls: [None; 4],
            next_restart_num: 0,
            scan_comps: Vec::new(),
            ss: 0,
            se: 0,
            ah: 0,
            al: 0,
            get_buffer: 0,
            bits_left: 0,
            insufficient: false,
            restarts_to_go: 0,
            last_dc: [0; MAX_COMPS_IN_SCAN],
            eobrun: 0,
            max_h: 1,
            max_v: 1,
            multi_scan: false,
        }
    }

    // ---- the source manager (JPGDecoder.cpp's fill_input_buffer, skip_input_data)

    fn fill(&mut self) -> R<()> {
        let mut n = self.input.read_max(&mut self.buf[..]);
        if n == 0 {
            if self.start_of_file {
                return Err(JpegError::Malformed);
            }
            self.buf[0] = 0xff;
            self.buf[1] = M_EOI as u8;
            n = 2;
        }
        self.pos = 0;
        self.len = n;
        self.start_of_file = false;
        Ok(())
    }

    fn byte(&mut self) -> R<i32> {
        if self.pos == self.len {
            self.fill()?;
        }
        let b = self.buf[self.pos];
        self.pos += 1;
        Ok(b as i32)
    }

    fn two(&mut self) -> R<i32> {
        let hi = self.byte()?;
        Ok((hi << 8) + self.byte()?)
    }

    fn skip_input(&mut self, bytes: i32) -> R<()> {
        let have = self.len - self.pos;
        if bytes as usize <= have {
            self.pos += bytes as usize;
        } else {
            self.pos = self.len;
            self.input.skip(bytes as usize - have)?;
        }
        Ok(())
    }

    // ---- the frame (jdinput.c initial_setup, jdapimin.c default_decompress_parms)

    fn initial_setup(&mut self) -> R<()> {
        if self.height > MAX_DIMENSION || self.width > MAX_DIMENSION {
            return Err(JpegError::Malformed);
        }
        if self.precision != 8 || self.comps.len() > MAX_COMPONENTS {
            return Err(JpegError::Malformed);
        }
        if self.comps.iter().any(|c| !(1..=4).contains(&c.h) || !(1..=4).contains(&c.v)) {
            return Err(JpegError::Malformed);
        }
        let samples = u64::from(self.width) * u64::from(self.height) * self.comps.len() as u64;
        let justified = FREE_SAMPLES.max(self.input.data.len() as u64 * SAMPLES_PER_BYTE);
        if samples > MAX_SAMPLES.min(justified) {
            return Err(JpegError::TooLarge);
        }
        self.max_h = self.comps.iter().map(|c| c.h).max().unwrap_or(1);
        self.max_v = self.comps.iter().map(|c| c.v).max().unwrap_or(1);
        let (w, h, mh, mv) = (self.width as usize, self.height as usize, self.max_h, self.max_v);
        for c in &mut self.comps {
            c.wib = (w * c.h).div_ceil(mh * 8);
            c.hib = (h * c.v).div_ceil(mv * 8);
            c.ds_w = (w * c.h).div_ceil(mh);
            c.ds_h = (h * c.v).div_ceil(mv);
            c.bw = c.wib.div_ceil(c.h) * c.h;
            c.bh = c.hib.div_ceil(c.v) * c.v;
        }
        self.multi_scan = self.scan_comps.len() < self.comps.len() || self.progressive;
        Ok(())
    }

    /// libjpeg's `output_components`: the samples a pixel of the output colour space has.
    fn output_components(&self) -> usize {
        match self.color_spaces().1 {
            0 => self.comps.len(),
            1 => 1,
            2 => 3,
            _ => 4,
        }
    }

    /// The colour spaces: (jpeg_color_space, out_color_space) as 0 unknown, 1 gray, 2 RGB, 3 YCbCr, 4 CMYK, 5 YCCK.
    fn color_spaces(&self) -> (u8, u8) {
        match self.comps.len() {
            1 => (1, 1),
            3 => {
                let space = if self.saw_jfif {
                    3
                } else if self.saw_adobe {
                    if self.adobe_transform == 0 {
                        2
                    } else {
                        3
                    }
                } else {
                    let ids: Vec<i32> = self.comps.iter().map(|c| c.id).collect();
                    if ids == [82, 71, 66] {
                        2
                    } else {
                        3
                    }
                };
                (space, 2)
            }
            4 => {
                let space = if self.saw_adobe && self.adobe_transform != 0 { 5 } else { 4 };
                (space, 4)
            }
            _ => (0, 0),
        }
    }

    /// The upsampler each component gets (jdsample.c jinit_upsampler): 0 full size, 1 h2v1 fancy, 2 h2v1, 3 h2v2
    /// fancy, 4 h2v2, 5 integral; JERR_FRACT_SAMPLE_NOTIMPL as a failure.
    fn upsamplers(&self) -> R<Vec<u8>> {
        let (mh, mv) = (self.max_h, self.max_v);
        self.comps
            .iter()
            .map(|c| {
                Ok(if c.h == mh && c.v == mv {
                    0
                } else if c.h * 2 == mh && c.v == mv {
                    if c.ds_w > 2 {
                        1
                    } else {
                        2
                    }
                } else if c.h * 2 == mh && c.v * 2 == mv {
                    if c.ds_w > 2 {
                        3
                    } else {
                        4
                    }
                } else if mh % c.h == 0 && mv % c.v == 0 {
                    5
                } else {
                    return Err(JpegError::Malformed);
                })
            })
            .collect()
    }

    // ---- a scan's start (jdinput.c start_input_pass, the entropy decoders' start_pass)

    fn start_scan(&mut self) -> R<Vec<Option<Derived>>> {
        if self.scan_comps.len() > 1 {
            let blocks: usize = self.scan_comps.iter().map(|&ci| self.comps[ci].h * self.comps[ci].v).sum();
            if blocks > MAX_BLOCKS_IN_MCU {
                return Err(JpegError::Malformed);
            }
        }
        for &ci in &self.scan_comps {
            if self.comps[ci].quant.is_none() {
                let t = self.comps[ci].tq;
                self.comps[ci].quant = Some(if t < 4 { self.quant_tbls[t] } else { None }.ok_or(JpegError::Malformed)?);
            }
        }
        // the derived tables by number: DC 0..3, AC 4..7
        let mut derived: Vec<Option<Derived>> = vec![None; 8];
        if self.progressive {
            let dc_band = self.ss == 0;
            let mut bad =
                if dc_band { self.se != 0 } else { self.ss > self.se || self.se >= 64 || self.scan_comps.len() != 1 };
            if self.ah != 0 && self.al != self.ah - 1 {
                bad = true;
            }
            if self.al > 13 {
                bad = true;
            }
            if bad {
                return Err(JpegError::Malformed);
            }
            for &ci in &self.scan_comps {
                for k in self.ss..=self.se {
                    self.comps[ci].coef_bits[k as usize] = self.al;
                }
            }
            for &ci in &self.scan_comps {
                if dc_band {
                    if self.ah == 0 {
                        let t = self.comps[ci].dc_tbl;
                        derived[t.min(4)] = Some(self.table(true, t)?);
                    }
                } else {
                    let t = self.comps[ci].ac_tbl;
                    derived[4 + t.min(4)] = Some(self.table(false, t)?);
                }
            }
        } else {
            for &ci in &self.scan_comps {
                let (d, a) = (self.comps[ci].dc_tbl, self.comps[ci].ac_tbl);
                derived[d.min(4)] = Some(self.table(true, d)?);
                derived[4 + a.min(4)] = Some(self.table(false, a)?);
            }
        }
        self.last_dc = [0; MAX_COMPS_IN_SCAN];
        self.bits_left = 0;
        self.get_buffer = 0;
        self.insufficient = false;
        self.eobrun = 0;
        self.restarts_to_go = self.restart_interval;
        Ok(derived)
    }

    // ---- the whole file

    /// `jpeg_read_header` and `jpeg_start_decompress`: the frame, the first scan's start, and with several scans every
    /// scan read. Then (for a decode) the single scan read and the markers to the end of image.
    fn run(&mut self, decode: bool) -> R<()> {
        if !self.read_markers()? {
            return Err(JpegError::Malformed);
        }
        self.initial_setup()?;
        if self.arith {
            return Err(JpegError::Malformed);
        }
        let (space, _) = self.color_spaces();
        let n = self.comps.len();
        let ok = match space {
            1 => n == 1,
            2 | 3 => n == 3,
            4 | 5 => n == 4,
            _ => n >= 1,
        };
        if !ok || n == 2 {
            return Err(JpegError::Malformed);
        }
        self.upsamplers()?;
        for c in &mut self.comps {
            c.coefs = alloc(c.bw * c.bh, [0i16; 64])?;
        }
        let derived = self.start_scan()?;
        if self.multi_scan {
            self.decode_scan(&derived)?;
            loop {
                if !self.read_markers()? {
                    break;
                }
                let derived = self.start_scan()?;
                self.decode_scan(&derived)?;
            }
        } else if decode {
            self.decode_scan(&derived)?;
            // jpeg_finish_decompress: the markers to the end of image (another scan is JERR_EOI_EXPECTED)
            if self.read_markers()? {
                return Err(JpegError::Malformed);
            }
        }
        Ok(())
    }

    /// jdcoefct.c `smoothing_ok`: a progressive file whose first five AC coefficients are not all complete, with
    /// every component's DC partly known and its quantizers for those nonzero.
    fn smoothing_ok(&self) -> bool {
        if !self.progressive {
            return false;
        }
        let mut useful = false;
        for c in &self.comps {
            let Some(q) = c.quant else { return false };
            if [0, 1, 8, 16, 9, 2].iter().any(|&i| q[i] == 0) || c.coef_bits[0] < 0 {
                return false;
            }
            if c.coef_bits[1..=5].iter().any(|&b| b != 0) {
                useful = true;
            }
        }
        useful
    }

    /// The output rows (jdmainct.c, jdsample.c, jdcolor.c).
    fn output(&self) -> R<Picture> {
        let (w, h) = (self.width as usize, self.height as usize);
        let range = range_limit();
        let idct_base = 256 + 128;
        // the components' sample planes (jdcoefct.c: smoothed blocks while a progressive file's coefficients are
        // incomplete)
        let smooth = self.smoothing_ok();
        let mut planes = Vec::with_capacity(self.comps.len());
        for c in &self.comps {
            let pw = c.wib * 8;
            let mut plane = alloc(pw * c.hib * 8, 0u8)?;
            let q = c.quant.unwrap_or([0; 64]);
            for by in 0..c.hib {
                for bx in 0..c.wib {
                    let block = if smooth { smoothed(c, &q, bx, by) } else { c.coefs[by * c.bw + bx] };
                    idct_islow(&block, &q, &range[idct_base..], &mut plane[by * 8 * pw + bx * 8..], pw);
                }
            }
            planes.push((plane, pw));
        }
        let ups = self.upsamplers()?;
        let (space, out) = self.color_spaces();
        let comps = self.output_components();
        let mut rows = alloc(w * h * comps, 0u8)?;
        let tabs = YccTables::new();
        let mut up: Vec<Vec<u8>> = vec![vec![0u8; w + 8]; self.comps.len()];
        for y in 0..h {
            for (ci, c) in self.comps.iter().enumerate() {
                let (plane, pw) = (&planes[ci].0, planes[ci].1);
                let row = |r: usize| &plane[r * pw..r * pw + pw];
                let o = &mut up[ci];
                match ups[ci] {
                    0 => o[..w].copy_from_slice(&row(y)[..w]),
                    1 => fancy_h2v1(row(y), c.ds_w, o),
                    3 => {
                        let iy = y / 2;
                        let other = if y % 2 == 0 { iy.saturating_sub(1) } else { (iy + 1).min(c.ds_h - 1) };
                        fancy_h2v2(row(iy), row(other), c.ds_w, o);
                    }
                    k => {
                        let (he, ve) = if k == 2 {
                            (2, 1)
                        } else if k == 4 {
                            (2, 2)
                        } else {
                            (self.max_h / c.h, self.max_v / c.v)
                        };
                        let src = row(y / ve);
                        for x in 0..w {
                            o[x] = src[x / he];
                        }
                    }
                }
            }
            let dst = &mut rows[y * w * comps..(y + 1) * w * comps];
            for x in 0..w {
                let p = &mut dst[x * comps..(x + 1) * comps];
                match space {
                    3 | 5 => {
                        let (yy, cb, cr) = (up[0][x] as i32, up[1][x] as usize, up[2][x] as usize);
                        let r = yy + tabs.cr_r[cr];
                        let g = yy + ((tabs.cb_g[cb] + tabs.cr_g[cr]) >> 16);
                        let b = yy + tabs.cb_b[cb];
                        if space == 3 {
                            p[0] = range[(256 + r) as usize];
                            p[1] = range[(256 + g) as usize];
                            p[2] = range[(256 + b) as usize];
                        } else {
                            p[0] = range[(256 + 255 - r) as usize];
                            p[1] = range[(256 + 255 - g) as usize];
                            p[2] = range[(256 + 255 - b) as usize];
                            p[3] = up[3][x];
                        }
                    }
                    _ => {
                        for (ci, v) in p.iter_mut().enumerate() {
                            *v = up[ci][x];
                        }
                    }
                }
            }
        }
        Ok(Picture { width: self.width, height: self.height, comps, gray: out == 1, rows })
    }
}

/// `JPGDecoder::DoGetAttrib`: the size, or why not.
pub fn attributes(input: &mut SliceInput) -> R<(u32, u32)> {
    let mut d = Dec::new(input);
    d.run(false)?;
    Ok((d.width, d.height))
}

/// The size and libjpeg's `output_components` (what `jpeg_read_header` and `jpeg_start_decompress` report), or why
/// not.
pub fn info(input: &mut SliceInput) -> R<(u32, u32, usize)> {
    let mut d = Dec::new(input);
    d.run(false)?;
    Ok((d.width, d.height, d.output_components()))
}

/// libjpeg's decode of the whole file (the output rows), or why not.
pub fn decode(input: &mut SliceInput) -> R<Picture> {
    let mut d = Dec::new(input);
    d.run(true)?;
    d.output()
}

/// `JPGDecoder::DoDecodeRaw`'s pixels: libjpeg's rows as the decoder packed them (greyscale expanded to the three
/// channels, otherwise the first three samples of each run of three, red the high byte), no alpha.
pub fn decode_argb(input: &mut SliceInput) -> R<(u32, u32, Vec<u32>)> {
    let p = decode(input)?;
    let (w, h) = (p.width as usize, p.height as usize);
    let mut px = alloc(w * h, 0u32)?;
    for y in 0..h {
        let row = &p.rows[y * w * p.comps..(y + 1) * w * p.comps];
        for x in 0..w {
            px[y * w + x] = if p.gray {
                let v = row[x] as u32;
                v | (v << 8) | (v << 16)
            } else {
                let q = &row[x * 3..x * 3 + 3];
                q[2] as u32 | ((q[1] as u32) << 8) | ((q[0] as u32) << 16)
            };
        }
    }
    Ok((p.width, p.height, px))
}

#[cfg(test)]
#[path = "jpeg_tests.rs"]
mod tests;
