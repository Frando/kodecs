//! A stream's parameter sets, and the NAL units that use them (7.3.1).

use vstd::prelude::*;

use crate::bits::{Error, unescape};
use crate::pps::Pps;
use crate::slice::{NalHeader, SliceHeader};
use crate::sps::Sps;

verus! {

/// What a NAL unit held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    /// A sequence parameter set, stored under its id.
    Sps(u8),
    /// A picture parameter set, stored under its id.
    Pps(u8),
    /// A slice, whose header parsed against the parameter sets it names.
    Slice(SliceHeader),
    /// Another NAL unit type, unparsed.
    Other(u8),
}

/// The parameter sets a stream has sent, by id.
pub struct Parser {
    /// 32 entries, by `seq_parameter_set_id`.
    sps: Vec<Option<Sps>>,
    /// 256 entries, by `pic_parameter_set_id`, each with the SPS it was parsed against.
    pps: Vec<Option<(Pps, Sps)>>,
}

impl Parser {
    /// Every stored parameter set is well formed.
    pub closed spec fn wf(&self) -> bool {
        &&& self.sps.len() == 32
        &&& self.pps.len() == 256
        &&& forall|i: int| 0 <= i < 32 ==> (#[trigger] self.sps@[i] matches Some(s) ==> s.wf())
        &&& forall|i: int|
            0 <= i < 256 ==> (#[trigger] self.pps@[i] matches Some((p, s)) ==> p.wf() && s.wf())
    }

    /// A parser that has seen no parameter sets.
    pub fn new() -> (p: Parser)
        ensures
            p.wf(),
    {
        let mut sps: Vec<Option<Sps>> = Vec::new();
        let mut pps: Vec<Option<(Pps, Sps)>> = Vec::new();
        let mut i: usize = 0;
        while i < 256
            invariant
                i <= 256,
                pps.len() == i,
                sps.len() == if i < 32 { i } else { 32 },
                forall|j: int| 0 <= j < sps.len() ==> sps@[j] is None,
                forall|j: int| 0 <= j < pps.len() ==> pps@[j] is None,
            decreases 256 - i,
        {
            if i < 32 {
                sps.push(None);
            }
            pps.push(None);
            i += 1;
        }
        Parser { sps, pps }
    }

    /// Parses one NAL unit, without its start code, storing any parameter set it holds.
    pub fn parse(&mut self, nal: &[u8]) -> (res: Result<Unit, Error>)
        requires
            old(self).wf(),
        ensures
            final(self).wf(),
    {
        if nal.len() == 0 || nal[0] & 0x80 != 0 {
            return Err(Error::Range);
        }
        let header = NalHeader { ref_idc: (nal[0] >> 5) & 3, unit_type: nal[0] & 0x1f };
        let rbsp = unescape(slice_tail(nal));
        match header.unit_type {
            7 => {
                let sps = Sps::parse(rbsp.as_slice())?;
                let id = sps.id;
                self.sps.set(id as usize, Some(sps));
                Ok(Unit::Sps(id))
            },
            8 => {
                let (id, sps_id) = Pps::ids(rbsp.as_slice())?;
                let sps = match &self.sps[sps_id as usize] {
                    Some(sps) => sps.clone(),
                    None => return Err(Error::Missing),
                };
                assert(sps.wf());
                let pps = Pps::parse(rbsp.as_slice(), &sps)?;
                self.pps.set(id as usize, Some((pps, sps)));
                Ok(Unit::Pps(id))
            },
            1 | 2 | 3 | 4 | 5 | 20 | 21 => {
                let pps_id = SliceHeader::pps_id(rbsp.as_slice())?;
                match &self.pps[pps_id as usize] {
                    Some((pps, sps)) => {
                        let h = SliceHeader::parse(rbsp.as_slice(), header, sps, pps)?;
                        Ok(Unit::Slice(h))
                    },
                    None => Err(Error::Missing),
                }
            },
            other => Ok(Unit::Other(other)),
        }
    }
}

/// `nal[1..]`.
fn slice_tail(nal: &[u8]) -> (r: &[u8])
    requires
        nal.len() >= 1,
{
    vstd::slice::slice_subrange(nal, 1, nal.len())
}

} // verus!
