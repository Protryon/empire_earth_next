pub(crate) fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

pub(crate) fn hex(s: &[u8]) -> String {
    let t: String = s.iter().map(|b| format!("{b:02x}")).collect();
    if t.is_empty() {
        "-".into()
    } else {
        t
    }
}

/// The driver's file: the count and the records, one read (`fail`, 0 the count) failing; every call a line.
pub(crate) struct FakeFile {
    pub data: Vec<u8>,
    pub at: usize,
    pub reads: i64,
    pub fail: i64,
    pub log: Vec<String>,
}

impl FakeFile {
    pub fn new(count: u32, records: &[Vec<u8>], fail: i64) -> FakeFile {
        let mut data = count.to_le_bytes().to_vec();
        for r in records {
            data.extend_from_slice(r);
        }
        FakeFile { data, at: 0, reads: 0, fail, log: Vec::new() }
    }
    pub fn open(&mut self) {
        self.log.push("  open 1".into());
    }
    pub fn close(&mut self) {
        self.log.push("  close".into());
    }
    pub fn read(&mut self, out: &mut [u8]) -> i32 {
        let n = self.reads;
        self.reads += 1;
        if n == self.fail || self.at + out.len() > self.data.len() {
            self.log.push(format!("  read {} fails", out.len()));
            return 9;
        }
        out.copy_from_slice(&self.data[self.at..self.at + out.len()]);
        self.at += out.len();
        0
    }
    pub fn read_count(&mut self, count: &mut u32) -> i32 {
        let mut b = [0u8; 4];
        let r = self.read(&mut b);
        if r == 0 {
            *count = u32::from_le_bytes(b);
        }
        r
    }
}

