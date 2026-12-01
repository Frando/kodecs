//! The RBSP bit reader (7.2): fixed-length and Exp-Golomb codes (9.1), and emulation
//! prevention removal (7.4.1).

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{lemma_pow2_strictly_increases, lemma_pow2_unfold, lemma2_to64, pow2};
use vstd::prelude::*;

verus! {

/// Why a NAL unit failed to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The RBSP ended before a syntax element it requires.
    Eof,
    /// The RBSP has no `rbsp_stop_one_bit`.
    NoStopBit,
    /// An Exp-Golomb code was longer than 32 bits.
    Golomb,
    /// A syntax element was outside the range the specification allows.
    Range,
    /// The stream needs more than its level allows (Table A-1).
    Level,
    /// The stream uses a feature outside the decoder's scope.
    Unsupported,
    /// A parameter set refers to one the parser has not seen.
    Missing,
}

/// Reads an RBSP (emulation prevention already removed) bit by bit, up to its stop bit.
#[derive(Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    /// The next bit to read, counted from the first byte's most significant bit.
    pos: usize,
    /// The `rbsp_stop_one_bit`'s position: reads stop before it.
    end: usize,
}

impl<'a> Reader<'a> {
    /// The reader's invariant: it never points past its data.
    pub closed spec fn wf(&self) -> bool {
        self.pos <= self.end && self.end < self.data.len() * 8
    }

    /// The number of bits left before the stop bit.
    pub closed spec fn remaining(&self) -> nat {
        (self.end - self.pos) as nat
    }

    /// Reads `rbsp`, refusing one without a stop bit. Only a slice's RBSP may end in zero
    /// bytes, its `cabac_zero_word`s (7.3.2.10).
    pub fn new(rbsp: &'a [u8], slice: bool) -> (r: Result<Self, Error>)
        ensures
            r matches Ok(reader) ==> reader.wf(),
    {
        if rbsp.len() > usize::MAX / 8 {
            return Err(Error::Range);
        }
        if !slice && !rbsp.is_empty() && rbsp[rbsp.len() - 1] == 0 {
            return Err(Error::Range);
        }
        let mut n = rbsp.len();
        while n > 0 && rbsp[n - 1] == 0
            invariant
                n <= rbsp.len(),
            decreases n,
        {
            n -= 1;
        }
        if n == 0 {
            return Err(Error::NoStopBit);
        }
        let last = rbsp[n - 1];
        let mut zeros: u8 = 0;
        while zeros < 7 && (last >> zeros) & 1 == 0
            invariant
                zeros <= 7,
            decreases 7 - zeros,
        {
            zeros += 1;
        }
        Ok(Reader { data: rbsp, pos: 0, end: (n - 1) * 8 + (7 - zeros as usize) })
    }

    /// Whether syntax remains before the trailing bits (`more_rbsp_data()`, 7.2).
    pub fn more_data(&self) -> bool
        requires
            self.wf(),
    {
        self.pos < self.end
    }

    /// Whether the reader sits on a byte boundary (`byte_aligned()`, 7.2).
    pub fn aligned(&self) -> bool
        requires
            self.wf(),
    {
        self.pos.is_multiple_of(8)
    }

    /// Reads one bit.
    pub fn bit(&mut self) -> (r: Result<bool, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
            r is Ok ==> final(self).remaining() + 1 == old(self).remaining(),
    {
        if self.pos >= self.end {
            return Err(Error::Eof);
        }
        let byte = self.data[self.pos / 8];
        let shift = (7 - self.pos % 8) as u8;
        self.pos += 1;
        Ok((byte >> shift) & 1 == 1)
    }

    /// Reads `u(n)`, an `n`-bit unsigned integer, most significant bit first.
    pub fn bits(&mut self, n: u32) -> (r: Result<u32, Error>)
        requires
            old(self).wf(),
            n <= 32,
        ensures
            final(self).wf(),
            r matches Ok(v) ==> (v as nat) < pow2(n as nat),
    {
        let mut v: u64 = 0;
        let mut i: u32 = 0;
        proof {
            lemma2_to64();
        }
        while i < n
            invariant
                self.wf(),
                i <= n <= 32,
                (v as nat) < pow2(i as nat),
                pow2(32) == 0x1_0000_0000,
            decreases n - i,
        {
            let bit = self.bit()?;
            proof {
                lemma_pow2_unfold((i + 1) as nat);
                if i + 1 < 32 {
                    lemma_pow2_strictly_increases((i + 1) as nat, 32);
                }
            }
            v = v * 2 + if bit { 1 } else { 0 };
            i += 1;
        }
        Ok(v as u32)
    }

    /// Reads a flag, `u(1)`.
    pub fn flag(&mut self) -> (r: Result<bool, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
    {
        self.bit()
    }

    /// Reads `ue(v)`, an unsigned Exp-Golomb code, up to the 32-bit range (9.1).
    pub fn ue(&mut self) -> (r: Result<u32, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
            r matches Ok(v) ==> v < u32::MAX,
    {
        // `base` is 2^zeros - 1, the smallest value with that many leading zeros.
        let mut zeros: u32 = 0;
        let mut base: u32 = 0;
        proof {
            lemma2_to64();
        }
        loop
            invariant
                self.wf(),
                zeros <= 31,
                base as nat + 1 == pow2(zeros as nat),
            decreases 31 - zeros,
        {
            if self.bit()? {
                break;
            }
            if zeros == 31 {
                return Err(Error::Golomb);
            }
            proof {
                lemma_pow2_unfold((zeros + 1) as nat);
                lemma2_to64();
                lemma_pow2_strictly_increases(zeros as nat, 31);
            }
            base = base * 2 + 1;
            zeros += 1;
        }
        let suffix = self.bits(zeros)?;
        proof {
            lemma2_to64();
            if zeros < 31 {
                lemma_pow2_strictly_increases(zeros as nat, 31);
            }
        }
        Ok(base + suffix)
    }

    /// Reads `ue(v)`, refusing a value over `max`.
    pub fn ue_max(&mut self, max: u32) -> (r: Result<u32, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
            r matches Ok(v) ==> v <= max,
    {
        let v = self.ue()?;
        if v > max {
            return Err(Error::Range);
        }
        Ok(v)
    }

    /// Reads `se(v)`, a signed Exp-Golomb code (9.1.1).
    pub fn se(&mut self) -> (r: Result<i32, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
            r matches Ok(v) ==> v > i32::MIN,
    {
        let k = self.ue()?;
        // 1, 2, 3, 4, ... map to 1, -1, 2, -2, ...
        let magnitude = (k / 2 + k % 2) as i32;
        Ok(if k % 2 == 1 { magnitude } else { -magnitude })
    }

    /// Reads `se(v)`, refusing a value outside `min..=max`.
    pub fn se_range(&mut self, min: i32, max: i32) -> (r: Result<i32, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
            r matches Ok(v) ==> min <= v <= max,
    {
        let v = self.se()?;
        if v < min || v > max {
            return Err(Error::Range);
        }
        Ok(v)
    }
}

/// Removes emulation prevention bytes (7.4.1), turning a NAL unit's payload into its RBSP, and
/// refuses the byte sequences 7.4.1 forbids: 0x000000 to 0x000002, and 0x000003 followed by a
/// byte over 3.
pub fn unescape(ebsp: &[u8]) -> (r: Result<Vec<u8>, Error>)
    ensures
        r matches Ok(v) ==> v.len() <= ebsp.len(),
{
    let mut out: Vec<u8> = Vec::with_capacity(ebsp.len());
    // Zero bytes just written, saturating at two.
    let mut zeros: u8 = 0;
    let mut i: usize = 0;
    while i < ebsp.len()
        invariant
            i <= ebsp.len(),
            out.len() <= i,
            zeros <= 2,
        decreases ebsp.len() - i,
    {
        let byte = ebsp[i];
        if zeros == 2 && byte < 3 {
            return Err(Error::Range);
        }
        if zeros == 2 && byte == 3 {
            if i + 1 < ebsp.len() && ebsp[i + 1] > 3 {
                return Err(Error::Range);
            }
            zeros = 0;
        } else {
            out.push(byte);
            zeros = if byte == 0 { if zeros < 2 { zeros + 1 } else { 2 } } else { 0 };
        }
        i += 1;
    }
    Ok(out)
}

} // verus!
