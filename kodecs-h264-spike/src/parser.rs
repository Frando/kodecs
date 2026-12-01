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
    /// 256 entries, by `pic_parameter_set_id`, each with its RBSP to parse again when its SPS
    /// changes.
    pps: Vec<Option<(Vec<u8>, Pps)>>,
}

impl Parser {
    /// Every stored parameter set is well formed.
    pub closed spec fn wf(&self) -> bool {
        &&& self.sps.len() == 32
        &&& self.pps.len() == 256
        &&& forall|i: int| 0 <= i < 32 ==> (#[trigger] self.sps@[i] matches Some(s) ==> s.wf())
        &&& forall|i: int|
            0 <= i < 256 ==> (#[trigger] self.pps@[i] matches Some((_, p)) ==> p.wf())
    }

    /// A parser that has seen no parameter sets.
    pub fn new() -> (p: Parser)
        ensures
            p.wf(),
    {
        let mut sps: Vec<Option<Sps>> = Vec::new();
        let mut pps: Vec<Option<(Vec<u8>, Pps)>> = Vec::new();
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
        if nal.is_empty() || nal[0] & 0x80 != 0 {
            return Err(Error::Range);
        }
        let header = NalHeader { ref_idc: (nal[0] >> 5) & 3, unit_type: nal[0] & 0x1f };
        let rbsp = unescape(slice_tail(nal))?;
        match header.unit_type {
            7 => {
                let sps = Sps::parse(rbsp.as_slice())?;
                let id = sps.id;
                self.reparse_pps(&sps);
                self.sps.set(id as usize, Some(sps));
                Ok(Unit::Sps(id))
            },
            8 => {
                let (id, sps_id) = Pps::ids(rbsp.as_slice())?;
                let pps = match &self.sps[sps_id as usize] {
                    Some(sps) => Pps::parse(rbsp.as_slice(), sps)?,
                    None => return Err(Error::Missing),
                };
                self.pps.set(id as usize, Some((rbsp, pps)));
                Ok(Unit::Pps(id))
            },
            1 | 2 | 3 | 4 | 5 | 20 | 21 => {
                let pps_id = SliceHeader::pps_id(rbsp.as_slice())?;
                let pps = match &self.pps[pps_id as usize] {
                    Some((_, pps)) => pps,
                    None => return Err(Error::Missing),
                };
                match &self.sps[pps.sps_id as usize] {
                    Some(sps) => Ok(Unit::Slice(SliceHeader::parse(rbsp.as_slice(), header, sps, pps)?)),
                    None => Err(Error::Missing),
                }
            },
            other => Ok(Unit::Other(other)),
        }
    }
}

impl Parser {
    /// Parses each PPS naming `sps` again against it, dropping those that no longer parse.
    fn reparse_pps(&mut self, sps: &Sps)
        requires
            old(self).wf(),
            sps.wf(),
        ensures
            final(self).wf(),
    {
        let mut i: usize = 0;
        while i < 256
            invariant
                self.wf(),
                sps.wf(),
                i <= 256,
            decreases 256 - i,
        {
            let reparsed = match &self.pps[i] {
                Some((rbsp, pps)) if pps.sps_id == sps.id => match Pps::parse(rbsp.as_slice(), sps) {
                    Ok(pps) => Some(Some((rbsp.clone(), pps))),
                    Err(_) => Some(None),
                },
                _ => None,
            };
            if let Some(entry) = reparsed {
                self.pps.set(i, entry);
            }
            i += 1;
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

impl Parser {
    /// The SPS stored under `id`.
    pub fn sps(&self, id: u8) -> Option<&Sps> {
        self.sps.get(usize::from(id))?.as_ref()
    }

    /// The PPS stored under `id`.
    pub fn pps(&self, id: u8) -> Option<&Pps> {
        Some(&self.pps[usize::from(id)].as_ref()?.1)
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}
