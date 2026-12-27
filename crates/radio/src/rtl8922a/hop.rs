//! 다른 80 MHz 묶음으로 빠르게 옮기기 (AWDL 상대가 자리를 둔 36~48번을 따라갈 때).
//!
//! 채널을 통째로 바꾸면 ([Rtl8922a::set_channel]) 레지스터 읽기와 쓰기 수백 번에 40~55 ms가 들어 65 ms짜리
//! 슬롯이 거의 다 갑니다. 그래서 켤 때 두 채널을 모두 보정해 두고, 통째로 바꾸며 쓴 값들을 적어 채널마다
//! 달라지는 레지스터(318개 가운데 52개)만 골라 둡니다. 옮길 때는 그 값만 씁니다: 3~5 ms.
use std::io;
use std::time::{Duration, Instant};

use super::chan::Chan;
use super::generated::regs::{B_HWSI_DATA_ADDR, R_SEG0R_PD_V2};
use super::phy::{HWSI_WRITE, PHY_CR_BASE};
use super::rfk::RfkResult;
use super::{Rtl8922a, put};

/// 레지스터 쓰기 하나: 주소, 바이트 수, 값.
pub type Write = (u32, u8, u32);

/// 통째로 바꾼 것과 다른 레지스터: 주소, 빠르게 옮긴 뒤의 값, 통째로 바꾼 뒤의 값.
pub type Differs = (u32, u32, u32);

/// MAC이 보낼 수 있는 큐들 (rtw89 reg.h의 R_BE_CTN_DRV_TXEN, B_BE_CTN_TXEN_ALL_MASK).
const R_BE_CTN_DRV_TXEN: u32 = 0x10398;
const B_BE_CTN_TXEN_ALL_MASK: u32 = 0x3_ffff;
/// RF로 가는 직렬 버스가 쓰기 하나를 넘기는 시간. USB 왕복이 더 길어 보통 이미 지나 있습니다.
const RF_WRITE: Duration = Duration::from_micros(20);

/// 송신 출력 표들이 이어져 있는 자리 (R_BE_PWR_BY_RATE부터 R_BE_PWR_RU_LMT의 끝까지). 채널마다 거의 다
/// 달라지고 순서가 상관없어, 이어진 것끼리 [BLOCK] 바이트씩 묶어 씁니다: 전송 하나가 길이와 상관없이 약
/// 50 us라 6 GHz로 옮길 때 190번이 60번쯤으로 줍니다.
const POWER: std::ops::Range<u32> = 0x11e00..0x12100;
const BLOCK: usize = 64;

/// 두 채널 사이를 오가는 데 필요한 값들 ([Rtl8922a::prepare_hop]).
pub struct Hop {
    pub home: Chan,
    pub far: Chan,
    to_home: Side,
    to_far: Side,
}

/// 한 채널로 갈 때 쓰는 것: 이어진 레지스터 묶음(시작 주소, 바이트)과 하나씩 쓰는 것.
struct Side {
    blocks: Vec<(u32, Vec<u8>)>,
    single: Vec<Write>,
}

impl Side {
    /// to 채널로 통째로 바꾸며 쓴 값들 가운데 from과 다른 것.
    fn new(to: &[Write], from: &[Write]) -> Side {
        let grouped = |w: &&Write| POWER.contains(&w.0) && w.1 == 4;
        let single = to.iter().filter(|w| !from.contains(w) && !grouped(w)).copied().collect();
        // 사이에 낀 같은 값도 함께 써야 묶음이 이어집니다.
        let mut table: Vec<&Write> = to.iter().filter(grouped).collect();
        table.sort_unstable_by_key(|w| w.0);
        let mut blocks: Vec<(u32, Vec<u8>, bool)> = Vec::new();
        for w in table {
            let changed = !from.contains(w);
            match blocks.last_mut() {
                Some((a, data, any)) if *a + data.len() as u32 == w.0 && data.len() < BLOCK => {
                    data.extend_from_slice(&w.2.to_le_bytes());
                    *any |= changed;
                }
                _ => blocks.push((w.0, w.2.to_le_bytes().to_vec(), changed)),
            }
        }
        Side {
            blocks: blocks.into_iter().filter(|b| b.2).map(|(a, d, _)| (a, d)).collect(),
            single,
        }
    }

    fn addrs(&self) -> impl Iterator<Item = u32> + '_ {
        let blocks = self.blocks.iter().flat_map(|(a, d)| (*a..*a + d.len() as u32).step_by(4));
        blocks.chain(self.single.iter().map(|w| w.0 & !3))
    }
}

impl Hop {
    /// (home으로, far로) 갈 때의 USB 전송 수.
    pub fn writes(&self) -> (usize, usize) {
        let n = |s: &Side| s.blocks.len() + s.single.len();
        (n(&self.to_home), n(&self.to_far))
    }
}

/// A-die RF 레지스터는 모두 같은 주소로 쓰고 값의 앞자리로 고릅니다.
fn is_rf(a: u32) -> bool {
    HWSI_WRITE.iter().any(|w| w + PHY_CR_BASE == a)
}

/// 같은 레지스터에 쓴 것은 마지막 값만, 쓴 차례대로.
fn last_values(writes: Vec<Write>) -> Vec<Write> {
    let key = |w: &Write| (w.0, if is_rf(w.0) { w.2 & B_HWSI_DATA_ADDR } else { u32::MAX });
    let mut out: Vec<Write> = Vec::new();
    for w in writes {
        out.retain(|o| key(o) != key(&w));
        out.push(w);
    }
    out
}

impl Rtl8922a {
    /// home에 있는 칩이 far로 빠르게 오갈 수 있게 준비합니다: far를 보정하고 두 채널의 값을 적습니다.
    /// 끝나면 다시 home입니다. 받기를 시작하기 전에만 부르세요 (보정이 C2H를 직접 받습니다).
    pub fn prepare_hop(&self, home: &Chan, far: &Chan) -> io::Result<(Hop, Vec<RfkResult>)> {
        self.set_channel(far)?;
        let rfk = {
            let mut reader = self.usb.reader(4, 32 * 1024)?;
            self.calibrate(&mut reader, far, false)?
        };
        if let Some(bad) = rfk.iter().find(|r| !r.ok()) {
            self.set_channel(home)?;
            return Err(io::Error::other(format!("{} on channel {}: {:?}", bad.name, far.primary, bad.state)));
        }
        let at_home = self.traced(home)?;
        let at_far = self.traced(far)?;
        let hop = Hop {
            home: *home,
            far: *far,
            to_home: Side::new(&at_home, &at_far),
            to_far: Side::new(&at_far, &at_home),
        };
        self.set_channel(home)?;
        // 도는 동안 바뀌는 레지스터(watchdog의 감지 문턱)가 끼면 옮길 때마다 옛 값으로 되돌립니다.
        if hop.to_home.addrs().chain(hop.to_far.addrs()).any(|a| a == R_SEG0R_PD_V2 + PHY_CR_BASE) {
            return Err(io::Error::other("the packet detect floor differs by channel"));
        }
        Ok((hop, rfk))
    }

    /// 채널을 바꾸며 쓴 값들.
    fn traced(&self, c: &Chan) -> io::Result<Vec<Write>> {
        *self.trace.lock().unwrap() = Some(Vec::new());
        let done = self.set_channel(c);
        let writes = self.trace.lock().unwrap().take().unwrap_or_default();
        done.map(|_| last_values(writes))
    }

    /// 점검: 빠르게 옮긴 뒤 다시 읽은 레지스터가 채널을 통째로 바꾼 뒤와 다른 것들, 채널마다
    /// [Differs]. home에서 시작해 home에서 끝납니다.
    pub fn hop_check(&self, hop: &Hop) -> io::Result<Vec<(u8, Vec<Differs>)>> {
        // RF로 가는 버스의 주소는 마지막에 쓴 것이 남을 뿐이라 뺍니다.
        let mut addrs: Vec<u32> = hop.to_home.addrs().chain(hop.to_far.addrs()).filter(|&a| !is_rf(a)).collect();
        addrs.extend(self.traced(&hop.home)?.iter().map(|w| w.0 & !3).filter(|&a| !is_rf(a)));
        addrs.sort_unstable();
        addrs.dedup();
        let read = || -> io::Result<Vec<u32>> {
            let rf = (0..2).flat_map(|path| [0x18, 0x10018].map(|a| (path, a)));
            let rf = rf
                .map(|(path, a)| self.read_rf(path, a, super::phy::RFREG_MASK))
                .collect::<io::Result<Vec<_>>>()?;
            let mut all = addrs.iter().map(|a| self.r32(*a)).collect::<io::Result<Vec<_>>>()?;
            all.extend(rf);
            Ok(all)
        };
        let mut out = Vec::new();
        for (c, from) in [(&hop.far, &hop.home), (&hop.home, &hop.far)] {
            self.set_channel(c)?;
            let full = read()?;
            self.set_channel(from)?;
            self.hop(hop, c)?;
            let quick = read()?;
            let names = addrs.iter().copied().chain([0x18, 0x1_0018, 0x100_0018, 0x101_0018]);
            let differ = names
                .zip(quick.iter().zip(&full))
                .filter(|(_, (q, f))| q != f)
                .map(|(a, (q, f))| (a, *q, *f))
                .collect();
            out.push((c.primary, differ));
        }
        Ok(out)
    }

    /// home이나 far의 묶음 안에 있는 채널 to로, 다른 묶음에서 옮깁니다. 옮기는 동안은 새로 보내지
    /// 않습니다: 합성기가 자리를 잡기 전에 내보내면 엉뚱한 주파수로 나갑니다.
    pub fn hop(&self, hop: &Hop, to: &Chan) -> io::Result<()> {
        let far = to.center == hop.far.center;
        let tx = self.r32(R_BE_CTN_DRV_TXEN)?;
        self.w32(R_BE_CTN_DRV_TXEN, put(tx, B_BE_CTN_TXEN_ALL_MASK, 0))?;
        let side = if far { &hop.to_far } else { &hop.to_home };
        let blocks = side.blocks.iter().try_for_each(|(a, data)| self.usb.write_block(*a, data));
        let moved = blocks.and_then(|()| {
            side.single.iter().try_for_each(|&(a, len, v)| {
                self.write(a, v, len)?;
                if is_rf(a) {
                    let t = Instant::now();
                    while t.elapsed() < RF_WRITE {
                        std::hint::spin_loop();
                    }
                }
                Ok(())
            })
        });
        // 주 채널은 앞의 묶음에서 옮겨 두었을 수 있어 늘 다시 씁니다.
        let moved = moved.and_then(|()| self.set_primary(to));
        let resumed = self.w32(R_BE_CTN_DRV_TXEN, tx);
        moved.and(resumed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_value_of_each_register_counts() {
        let rf = HWSI_WRITE[0] + PHY_CR_BASE;
        // RF 레지스터 둘은 주소가 같아도 다른 레지스터입니다.
        let (a, b, a2) = (0x0001_1118, 0x0002_2205, 0x0003_3318);
        let got = last_values(vec![(0x100, 4, 1), (rf, 4, a), (rf, 4, b), (0x100, 4, 2), (rf, 4, a2), (0x104, 1, 9)]);
        assert_eq!(got, [(rf, 4, b), (0x100, 4, 2), (rf, 4, a2), (0x104, 1, 9)]);
    }

    #[test]
    fn power_tables_go_in_blocks() {
        let t = POWER.start;
        let from: Vec<Write> = (0..40).map(|i| (t + 4 * i, 4, 7)).chain([(0x10010, 1, 1), (0x20000, 4, 3)]).collect();
        let mut to = from.clone();
        to[1].2 = 0x0403_0201; // 첫 묶음 안
        to[39].2 = 9; // 셋째 묶음 안: 둘째는 그대로라 쓰지 않습니다
        to[40].2 = 2;
        let s = Side::new(&to, &from);
        assert_eq!(s.single, [(0x10010, 1, 2)]);
        assert_eq!(s.blocks.iter().map(|b| (b.0, b.1.len())).collect::<Vec<_>>(), [(t, 64), (t + 128, 32)]);
        assert_eq!(s.blocks[0].1[..12], [7, 0, 0, 0, 1, 2, 3, 4, 7, 0, 0, 0]);
        assert_eq!(s.addrs().count(), 16 + 8 + 1);
        // 띄엄띄엄한 것은 묶지 않습니다.
        let s = Side::new(&[(t, 4, 1), (t + 8, 4, 1)], &[]);
        assert_eq!(s.blocks.len(), 2);
    }
}
