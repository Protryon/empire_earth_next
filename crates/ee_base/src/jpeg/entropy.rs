//! The Huffman codes, sequential and progressive, and the restarts between them.

use super::*;

impl<'a, 'd> Dec<'a, 'd> {
    pub(super) fn table(&self, dc: bool, n: usize) -> R<Derived> {
        let t = if n < 4 {
            if dc {
                &self.dc_tbls[n]
            } else {
                &self.ac_tbls[n]
            }
        } else {
            &None
        };
        derive(t.as_ref().ok_or(JpegError::Malformed)?, dc)
    }

    // ---- the bit buffer (jdhuff.c jpeg_fill_bit_buffer and the macros)

    fn fill_bits(&mut self, nbits: i32) -> R<()> {
        if self.unread_marker == 0 {
            while self.bits_left < MIN_GET_BITS {
                let mut c = self.byte()?;
                if c == 0xff {
                    loop {
                        c = self.byte()?;
                        if c != 0xff {
                            break;
                        }
                    }
                    if c == 0 {
                        c = 0xff;
                    } else {
                        self.unread_marker = c;
                        self.no_more_bytes(nbits);
                        return Ok(());
                    }
                }
                self.get_buffer = (self.get_buffer << 8) | c as u64;
                self.bits_left += 8;
            }
        } else {
            self.no_more_bytes(nbits);
        }
        Ok(())
    }

    fn no_more_bytes(&mut self, nbits: i32) {
        if nbits > self.bits_left {
            self.insufficient = true;
            self.get_buffer <<= (MIN_GET_BITS - self.bits_left) as u32;
            self.bits_left = MIN_GET_BITS;
        }
    }

    fn check(&mut self, n: i32) -> R<()> {
        if self.bits_left < n {
            self.fill_bits(n)?;
        }
        Ok(())
    }

    fn get_bits(&mut self, n: i32) -> i32 {
        self.bits_left -= n;
        ((self.get_buffer >> self.bits_left as u32) as i32) & ((1i32 << n) - 1)
    }

    fn huff_decode(&mut self, t: &Derived) -> R<i32> {
        if self.bits_left < LOOKAHEAD {
            self.fill_bits(0)?;
            if self.bits_left < LOOKAHEAD {
                return self.huff_slow(t, 1);
            }
        }
        let look = ((self.get_buffer >> (self.bits_left - LOOKAHEAD) as u32) & 0xff) as usize;
        let n = t.look_nbits[look] as i32;
        if n != 0 {
            self.bits_left -= n;
            return Ok(t.look_sym[look] as i32);
        }
        self.huff_slow(t, LOOKAHEAD + 1)
    }

    /// `jpeg_huff_decode`.
    fn huff_slow(&mut self, t: &Derived, min_bits: i32) -> R<i32> {
        let mut l = min_bits as usize;
        self.check(l as i32)?;
        let mut code = self.get_bits(l as i32);
        while code > t.maxcode[l] {
            code <<= 1;
            self.check(1)?;
            code |= self.get_bits(1);
            l += 1;
        }
        if l > 16 {
            return Ok(0);
        }
        Ok(t.huffval[(code.wrapping_add(t.valoffset[l]) as usize) & 0xff] as i32)
    }

    pub(super) fn extend(r: i32, s: i32) -> i32 {
        if r < (1 << (s - 1)) {
            r + ((-1i32) << s) + 1
        } else {
            r
        }
    }

    /// `process_restart` with `read_restart_marker` and `jpeg_resync_to_restart`.
    pub(super) fn restart(&mut self) -> R<()> {
        self.bits_left = 0;
        if self.unread_marker == 0 {
            self.next_marker()?;
        }
        if self.unread_marker == M_RST0 + self.next_restart_num {
            self.unread_marker = 0;
        } else {
            let desired = self.next_restart_num;
            let mut marker = self.unread_marker;
            loop {
                // 1: the desired restart or too far away; 2: an invalid marker or a prior restart (advance); 3: a
                // valid non-restart marker or one of the next two restarts (leave it)
                let next = marker == M_RST0 + ((desired + 1) & 7) || marker == M_RST0 + ((desired + 2) & 7);
                let action = if marker < M_SOF0 {
                    2
                } else if !(M_RST0..=M_RST7).contains(&marker) || next {
                    3
                } else if marker == M_RST0 + ((desired - 1) & 7) || marker == M_RST0 + ((desired - 2) & 7) {
                    2
                } else {
                    1
                };
                match action {
                    1 => {
                        self.unread_marker = 0;
                        break;
                    }
                    2 => {
                        self.next_marker()?;
                        marker = self.unread_marker;
                    }
                    _ => break,
                }
            }
        }
        self.next_restart_num = (self.next_restart_num + 1) & 7;
        self.last_dc = [0; MAX_COMPS_IN_SCAN];
        self.eobrun = 0;
        self.restarts_to_go = self.restart_interval;
        if self.unread_marker == 0 {
            self.insufficient = false;
        }
        Ok(())
    }

    // ---- a scan's data

    /// The scan's MCUs, each one decoded into its blocks (jdcoefct.c consume_data / decompress_onepass).
    pub(super) fn decode_scan(&mut self, derived: &[Option<Derived>]) -> R<()> {
        let single = self.scan_comps.len() == 1;
        let (mcus_x, mcus_y) = if single {
            let c = &self.comps[self.scan_comps[0]];
            (c.wib, c.hib)
        } else {
            ((self.width as usize).div_ceil(self.max_h * 8), (self.height as usize).div_ceil(self.max_v * 8))
        };
        // the MCU's blocks as (component, block index in its storage)
        let mut blocks: Vec<(usize, usize)> = Vec::with_capacity(MAX_BLOCKS_IN_MCU);
        for my in 0..mcus_y {
            for mx in 0..mcus_x {
                blocks.clear();
                for (si, &ci) in self.scan_comps.iter().enumerate() {
                    let c = &self.comps[ci];
                    if single {
                        blocks.push((si, my * c.bw + mx));
                    } else {
                        for by in 0..c.v {
                            for bx in 0..c.h {
                                blocks.push((si, (my * c.v + by) * c.bw + mx * c.h + bx));
                            }
                        }
                    }
                }
                if self.restart_interval != 0 && self.restarts_to_go == 0 {
                    self.restart()?;
                }
                if !self.multi_scan {
                    for &(si, b) in &blocks {
                        let ci = self.scan_comps[si];
                        self.comps[ci].coefs[b] = [0; 64];
                    }
                }
                if !self.progressive {
                    self.mcu_sequential(&blocks, derived)?;
                } else if self.ss == 0 {
                    if self.ah == 0 {
                        self.mcu_dc_first(&blocks, derived)?;
                    } else {
                        self.mcu_dc_refine(&blocks)?;
                    }
                } else if self.ah == 0 {
                    self.mcu_ac_first(blocks[0], derived)?;
                } else {
                    self.mcu_ac_refine(blocks[0], derived)?;
                }
                self.restarts_to_go = self.restarts_to_go.wrapping_sub(1);
            }
        }
        Ok(())
    }

    fn mcu_sequential(&mut self, blocks: &[(usize, usize)], derived: &[Option<Derived>]) -> R<()> {
        if self.insufficient {
            return Ok(());
        }
        for &(si, b) in blocks {
            let ci = self.scan_comps[si];
            let (d, a) = (self.comps[ci].dc_tbl.min(4), 4 + self.comps[ci].ac_tbl.min(4));
            let dct = derived[d].as_ref().expect("a scan's DC table");
            let act = derived[a].as_ref().expect("a scan's AC table");
            let mut s = self.huff_decode(dct)?;
            if s != 0 {
                self.check(s)?;
                let r = self.get_bits(s);
                s = Self::extend(r, s);
            }
            s = s.wrapping_add(self.last_dc[si]);
            self.last_dc[si] = s;
            let mut block = self.comps[ci].coefs[b];
            block[0] = s as i16;
            let mut k = 1usize;
            while k < 64 {
                let rs = self.huff_decode(act)?;
                let r = rs >> 4;
                let s = rs & 15;
                if s != 0 {
                    k += r as usize;
                    self.check(s)?;
                    let v = self.get_bits(s);
                    block[NATURAL_ORDER[k]] = Self::extend(v, s) as i16;
                } else {
                    if r != 15 {
                        break;
                    }
                    k += 15;
                }
                k += 1;
            }
            self.comps[ci].coefs[b] = block;
        }
        Ok(())
    }

    fn mcu_dc_first(&mut self, blocks: &[(usize, usize)], derived: &[Option<Derived>]) -> R<()> {
        if self.insufficient {
            return Ok(());
        }
        for &(si, b) in blocks {
            let ci = self.scan_comps[si];
            let t = derived[self.comps[ci].dc_tbl.min(4)].as_ref().expect("a scan's DC table");
            let mut s = self.huff_decode(t)?;
            if s != 0 {
                self.check(s)?;
                let r = self.get_bits(s);
                s = Self::extend(r, s);
            }
            s = s.wrapping_add(self.last_dc[si]);
            self.last_dc[si] = s;
            self.comps[ci].coefs[b][0] = s.wrapping_shl(self.al as u32) as i16;
        }
        Ok(())
    }

    fn mcu_dc_refine(&mut self, blocks: &[(usize, usize)]) -> R<()> {
        let p1 = 1i16 << self.al;
        for &(si, b) in blocks {
            let ci = self.scan_comps[si];
            self.check(1)?;
            if self.get_bits(1) != 0 {
                self.comps[ci].coefs[b][0] |= p1;
            }
        }
        Ok(())
    }

    fn mcu_ac_first(&mut self, (si, b): (usize, usize), derived: &[Option<Derived>]) -> R<()> {
        if self.insufficient {
            return Ok(());
        }
        if self.eobrun > 0 {
            self.eobrun -= 1;
            return Ok(());
        }
        let ci = self.scan_comps[si];
        let t = derived[4 + self.comps[ci].ac_tbl.min(4)].as_ref().expect("a scan's AC table");
        let mut block = self.comps[ci].coefs[b];
        let mut k = self.ss as usize;
        while k <= self.se as usize {
            let rs = self.huff_decode(t)?;
            let mut r = rs >> 4;
            let s = rs & 15;
            if s != 0 {
                k += r as usize;
                self.check(s)?;
                let v = self.get_bits(s);
                block[NATURAL_ORDER[k]] = Self::extend(v, s).wrapping_shl(self.al as u32) as i16;
            } else if r == 15 {
                k += 15;
            } else {
                let mut eob = 1u32 << r;
                if r != 0 {
                    self.check(r)?;
                    r = self.get_bits(r);
                    eob += r as u32;
                }
                self.eobrun = eob - 1;
                break;
            }
            k += 1;
        }
        self.comps[ci].coefs[b] = block;
        Ok(())
    }

    fn mcu_ac_refine(&mut self, (si, b): (usize, usize), derived: &[Option<Derived>]) -> R<()> {
        if self.insufficient {
            return Ok(());
        }
        let p1 = 1i16.wrapping_shl(self.al as u32);
        let m1 = (-1i16).wrapping_shl(self.al as u32);
        let ci = self.scan_comps[si];
        let t = derived[4 + self.comps[ci].ac_tbl.min(4)].as_ref().expect("a scan's AC table");
        let mut block = self.comps[ci].coefs[b];
        let se = self.se as usize;
        let mut k = self.ss as usize;
        let mut eob = self.eobrun;
        if eob == 0 {
            while k <= se {
                let rs = self.huff_decode(t)?;
                let mut r = rs >> 4;
                let mut s = rs & 15;
                if s != 0 {
                    self.check(1)?;
                    s = if self.get_bits(1) != 0 { p1 as i32 } else { m1 as i32 };
                } else if r != 15 {
                    eob = 1 << r;
                    if r != 0 {
                        self.check(r)?;
                        r = self.get_bits(r);
                        eob += r as u32;
                    }
                    break;
                }
                loop {
                    let z = NATURAL_ORDER[k];
                    if block[z] != 0 {
                        self.check(1)?;
                        if self.get_bits(1) != 0 && (block[z] & p1) == 0 {
                            block[z] =
                                if block[z] >= 0 { block[z].wrapping_add(p1) } else { block[z].wrapping_add(m1) };
                        }
                    } else {
                        r -= 1;
                        if r < 0 {
                            break;
                        }
                    }
                    k += 1;
                    if k > se {
                        break;
                    }
                }
                if s != 0 {
                    block[NATURAL_ORDER[k]] = s as i16;
                }
                k += 1;
            }
        }
        if eob > 0 {
            while k <= se {
                let z = NATURAL_ORDER[k];
                if block[z] != 0 {
                    self.check(1)?;
                    if self.get_bits(1) != 0 && (block[z] & p1) == 0 {
                        block[z] = if block[z] >= 0 { block[z].wrapping_add(p1) } else { block[z].wrapping_add(m1) };
                    }
                }
                k += 1;
            }
            eob -= 1;
        }
        self.eobrun = eob;
        self.comps[ci].coefs[b] = block;
        Ok(())
    }
}
