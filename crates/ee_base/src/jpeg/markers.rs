//! The markers of a file: the frame, the scans and the tables.

use super::*;

impl<'a, 'd> Dec<'a, 'd> {
    // ---- the marker reader (jdmarker.c)

    pub(super) fn next_marker(&mut self) -> R<()> {
        loop {
            let mut c = self.byte()?;
            while c != 0xff {
                c = self.byte()?;
            }
            loop {
                c = self.byte()?;
                if c != 0xff {
                    break;
                }
            }
            if c != 0 {
                self.unread_marker = c;
                return Ok(());
            }
        }
    }

    fn skip_variable(&mut self) -> R<()> {
        let length = self.two()? - 2;
        if length > 0 {
            self.skip_input(length)?;
        }
        Ok(())
    }

    fn get_sof(&mut self, prog: bool, arith: bool) -> R<()> {
        self.progressive = prog;
        self.arith = arith;
        let length = self.two()?;
        self.precision = self.byte()?;
        self.height = self.two()? as u32;
        self.width = self.two()? as u32;
        let n = self.byte()?;
        if self.saw_sof {
            return Err(JpegError::Malformed);
        }
        if self.height == 0 || self.width == 0 || n <= 0 {
            return Err(JpegError::Malformed);
        }
        if length - 8 != n * 3 {
            return Err(JpegError::Malformed);
        }
        self.comps.clear();
        for _ in 0..n {
            let id = self.byte()?;
            let c = self.byte()?;
            let tq = self.byte()?;
            self.comps.push(Comp {
                id,
                h: ((c >> 4) & 15) as usize,
                v: (c & 15) as usize,
                tq: tq as usize,
                ..Comp::default()
            });
        }
        self.saw_sof = true;
        Ok(())
    }

    fn get_sos(&mut self) -> R<()> {
        if !self.saw_sof {
            return Err(JpegError::Malformed);
        }
        let length = self.two()?;
        let n = self.byte()?;
        if length != n * 2 + 6 || n < 1 || n as usize > MAX_COMPS_IN_SCAN {
            return Err(JpegError::Malformed);
        }
        self.scan_comps.clear();
        for _ in 0..n {
            let cc = self.byte()?;
            let c = self.byte()?;
            let ci = self.comps.iter().position(|k| k.id == cc).ok_or(JpegError::Malformed)?;
            self.scan_comps.push(ci);
            self.comps[ci].dc_tbl = ((c >> 4) & 15) as usize;
            self.comps[ci].ac_tbl = (c & 15) as usize;
        }
        self.ss = self.byte()?;
        self.se = self.byte()?;
        let c = self.byte()?;
        self.ah = (c >> 4) & 15;
        self.al = c & 15;
        self.next_restart_num = 0;
        Ok(())
    }

    fn get_dht(&mut self) -> R<()> {
        let mut length = self.two()? - 2;
        while length > 16 {
            let index = self.byte()?;
            let mut bits = [0u8; 17];
            let mut count = 0i32;
            for b in bits.iter_mut().skip(1) {
                *b = self.byte()? as u8;
                count += *b as i32;
            }
            length -= 1 + 16;
            if count > 256 || count > length {
                return Err(JpegError::Malformed);
            }
            let mut huffval = [0u8; 256];
            for v in huffval.iter_mut().take(count as usize) {
                *v = self.byte()? as u8;
            }
            length -= count;
            let (ac, index) = if index & 0x10 != 0 { (true, index - 0x10) } else { (false, index) };
            if !(0..4).contains(&index) {
                return Err(JpegError::Malformed);
            }
            let t = Some(HuffTbl { bits, huffval });
            if ac {
                self.ac_tbls[index as usize] = t;
            } else {
                self.dc_tbls[index as usize] = t;
            }
        }
        if length != 0 {
            return Err(JpegError::Malformed);
        }
        Ok(())
    }

    fn get_dqt(&mut self) -> R<()> {
        let mut length = self.two()? - 2;
        while length > 0 {
            let n = self.byte()?;
            let prec = n >> 4;
            let n = (n & 15) as usize;
            if n >= 4 {
                return Err(JpegError::Malformed);
            }
            let mut q = self.quant_tbls[n].unwrap_or([0; 64]);
            for &z in NATURAL_ORDER.iter().take(64) {
                q[z] = if prec != 0 { self.two()? } else { self.byte()? } as u16;
            }
            self.quant_tbls[n] = Some(q);
            length -= 65;
            if prec != 0 {
                length -= 64;
            }
        }
        if length != 0 {
            return Err(JpegError::Malformed);
        }
        Ok(())
    }

    fn get_dri(&mut self) -> R<()> {
        if self.two()? != 4 {
            return Err(JpegError::Malformed);
        }
        self.restart_interval = self.two()? as u32;
        Ok(())
    }

    /// `get_interesting_appn` for APP0 and APP14.
    fn get_appn(&mut self, marker: i32) -> R<()> {
        let mut length = self.two()? - 2;
        let n = length.clamp(0, 14) as usize;
        let mut b = [0u8; 14];
        for v in b.iter_mut().take(n) {
            *v = self.byte()? as u8;
        }
        length -= n as i32;
        if marker == M_APP0 {
            if n >= 14 && b[..5] == *b"JFIF\0" {
                self.saw_jfif = true;
            }
        } else if n >= 12 && b[..5] == *b"Adobe" {
            self.saw_adobe = true;
            self.adobe_transform = b[11];
        }
        if length > 0 {
            self.skip_input(length)?;
        }
        Ok(())
    }

    /// `read_markers`: true at an SOS, false at an EOI.
    pub(super) fn read_markers(&mut self) -> R<bool> {
        loop {
            if self.unread_marker == 0 {
                if !self.saw_soi {
                    let c = self.byte()?;
                    let c2 = self.byte()?;
                    if c != 0xff || c2 != M_SOI {
                        return Err(JpegError::Malformed);
                    }
                    self.unread_marker = c2;
                } else {
                    self.next_marker()?;
                }
            }
            let m = self.unread_marker;
            match m {
                M_SOI => {
                    if self.saw_soi {
                        return Err(JpegError::Malformed);
                    }
                    self.restart_interval = 0;
                    self.saw_jfif = false;
                    self.saw_adobe = false;
                    self.adobe_transform = 0;
                    self.saw_soi = true;
                }
                0xc0 | 0xc1 => self.get_sof(false, false)?,
                0xc2 => self.get_sof(true, false)?,
                0xc9 => self.get_sof(false, true)?,
                0xca => self.get_sof(true, true)?,
                0xc3 | 0xc5..=0xc7 | 0xc8 | 0xcb | 0xcd..=0xcf => return Err(JpegError::Malformed),
                M_SOS => {
                    self.get_sos()?;
                    self.unread_marker = 0;
                    return Ok(true);
                }
                M_EOI => {
                    self.unread_marker = 0;
                    return Ok(false);
                }
                M_DAC | M_DNL | M_COM => self.skip_variable()?,
                M_DHT => self.get_dht()?,
                M_DQT => self.get_dqt()?,
                M_DRI => self.get_dri()?,
                M_APP0 | M_APP14 => self.get_appn(m)?,
                0xe1..=M_APP15 => self.skip_variable()?,
                M_RST0..=M_RST7 | M_TEM => {}
                _ => return Err(JpegError::Malformed),
            }
            self.unread_marker = 0;
        }
    }
}
