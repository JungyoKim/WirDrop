//! The peer table's entries: what each AWDL peer has said about itself.

use alloc::string::String;

use crate::channel::Sequence;
use crate::election::Election;
use crate::tlv::{Advert, HtCapabilities};
use crate::{MacAddr, Time};

/// An AWDL peer, as heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    pub mac: MacAddr,
    /// From its ARPA TLV.
    pub name: String,
    pub version: u8,
    pub devclass: u8,
    /// Of the last action frame heard from it, in dBm.
    pub rssi: Option<i8>,
    /// When it was last heard, by action or data frame.
    pub last_seen: Time,
    pub election: Election,
    pub sequence: Option<Sequence>,
    /// How far its AW schedule is ahead of ours, in µs.
    pub sync_offset_us: Option<i64>,
    pub ht: Option<HtCapabilities>,
    /// Its station address on its infrastructure network.
    pub infra: Option<MacAddr>,
    /// Whether it has sent a MIF.
    pub mif: bool,
    /// Whether it sends Election Parameters version 2, which then wins
    /// over version 1.
    pub v2: bool,
    /// It has sent a MIF and announced its version and device class: only
    /// then is it a peer to talk to (AWDL-17).
    pub valid: bool,
    /// IPv6 packets heard from it, addressed to us and to a multicast group:
    /// whether its mDNS gets through shows here.
    pub rx_unicast: u32,
    pub rx_multicast: u32,
    /// The bulk transfer with it, if one runs: when its last full-size TCP segment went to it or
    /// came from it, and how many have in this run ([crate::node]'s BULK_GAP_US apart at most).
    pub bulk: Option<(Time, u32)>,
    /// The bulk transfer it's sending us: when it began, its last segment, and how many so far.
    pub bulk_in: Option<(Time, Time, u32)>,
    /// The 6 GHz channel it says it can use, with its operating class (TLV 33 in its full MIFs).
    pub six_ghz: Option<(u8, u8)>,
    /// The slots it last said it spends on its 6 GHz channel (TLV 32 in its full MIFs).
    pub six_slots: Option<u16>,
}

/// What a host is told about a peer that has turned valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerInfo {
    pub mac: MacAddr,
    pub name: String,
    pub devclass: u8,
    pub rssi: Option<i8>,
    /// See [Peer::social].
    pub social: Option<u8>,
}

impl Peer {
    pub fn new(mac: MacAddr, now: Time) -> Peer {
        Peer {
            mac,
            name: String::new(),
            version: 0,
            devclass: 0,
            rssi: None,
            last_seen: now,
            election: Election::own(mac),
            sequence: None,
            sync_offset_us: None,
            ht: None,
            infra: None,
            mif: false,
            v2: false,
            valid: false,
            rx_unicast: 0,
            rx_multicast: 0,
            bulk: None,
            bulk_in: None,
            six_ghz: None,
            six_slots: None,
        }
    }

    pub fn info(&self) -> PeerInfo {
        PeerInfo {
            mac: self.mac,
            name: self.name.clone(),
            devclass: self.devclass,
            rssi: self.rssi,
            social: self.social(),
        }
    }

    /// The 5 GHz social channel it meets others on, 149 or 44 by its country's rules, as its
    /// sequence shows. With both in it, 44 is taken for its Wi-Fi network's channel.
    pub fn social(&self) -> Option<u8> {
        let sequence = self.sequence?;
        [149, 44].into_iter().find(|&c| sequence.count(c) > 0)
    }

    /// Takes in what one of its action frames said, except its sync
    /// parameters, which the node reads against its own clock. Returns
    /// whether it has just turned valid.
    pub(crate) fn absorb(&mut self, a: &Advert, mif: bool) -> bool {
        if let Some(name) = &a.name {
            self.name.clone_from(name);
        }
        if let Some((version, devclass)) = a.version {
            self.version = version;
            self.devclass = devclass;
        }
        if let Some(s) = a.sequence {
            self.sequence = Some(s);
        }
        if let Some(ht) = a.ht {
            self.ht = Some(ht);
        }
        if let Some(infra) = a.data_path.and_then(|d| d.infra) {
            self.infra = Some(infra);
        }
        // A full MIF (one with its name) says whether it's on 6 GHz; the ones about moving there
        // to a single peer don't.
        if mif && a.name.is_some() {
            self.six_slots = a.six_slots;
            self.six_ghz = a.six_ghz;
        }
        if let Some(e) = a.election
            && (a.election_v2 || !self.v2)
        {
            let el = &mut self.election;
            el.master = e.master;
            el.height = e.height;
            el.master_metric = e.master_metric;
            el.self_metric = e.self_metric;
            if a.election_v2 {
                el.sync = e.sync.unwrap_or(self.mac);
                el.master_counter = e.master_counter;
                el.self_counter = e.self_counter;
                self.v2 = true;
            }
        }
        self.mif |= mif;
        let was = self.valid;
        self.valid = self.mif && self.version != 0 && self.devclass != 0;
        self.valid && !was
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel::{Channel, SLOTS, tests::seq};

    #[test]
    fn the_social_channel_isnt_the_wifi_networks() {
        let social = |slots: [u8; SLOTS]| {
            let mut peer = Peer::new(MacAddr([2, 0, 0, 0, 0, 1]), Time(0));
            peer.sequence = Some(seq(slots));
            peer.social()
        };
        // An iPhone with nothing to send; on a Wi-Fi network on 44; one where 149 isn't allowed;
        // and one on 6 alone.
        assert_eq!(social([149, 149, 149, 0, 0, 0, 0, 0, 6, 149, 149, 0, 0, 0, 0, 0]), Some(149));
        assert_eq!(social([44, 44, 149, 0, 0, 0, 0, 44, 6, 44, 149, 44, 0, 0, 0, 44]), Some(149));
        assert_eq!(social([44, 44, 44, 0, 0, 0, 0, 0, 6, 44, 44, 0, 0, 0, 0, 0]), Some(44));
        assert_eq!(social([6, 0, 0, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(Peer::new(MacAddr([2, 0, 0, 0, 0, 1]), Time(0)).social(), None);
        assert_eq!(social(Sequence::fixed(Channel(44)).channels()), Some(44));
    }
}
