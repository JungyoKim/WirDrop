//! 속도마다의 송신 출력 지수 (TXAGC, 0.5 dB 단위). 64-QAM은 증폭기를 세게 몰면 깨지므로 낮은 고정
//! 지수를 쓰고, 느린 속도는 공장 보정값에 나라별 한도(Linux rtw88의 rtw8822b_txpwr_lmt)를 얹은 만큼
//! 더 세게 보냅니다.
use super::{Efuse, TXPWR_5G_A, TXPWR_PATH};

/// 출력 표에 있는 속도의 수: CCK, OFDM, HT MCS0-31, VHT 1-4스트림 ([crate::radio::rate_name]).
pub const RATES: u8 = 0x54;

/// 149에서 iPhone과 재며 고른 지수. 상대의 신호에 따라 속도를 낮추는 문턱도 이 출력에서 정했습니다.
pub const TUNED: u8 = 52;

/// 고정 지수(155에서의 값이고, 다른 채널에서는 공장 보정만큼 옮깁니다)와, 36~48번에서 느린 속도가
/// 올라갈 수 있는 지수. slow가 없으면 모든 속도가 index입니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxPower {
    pub index: u8,
    pub slow: Option<u8>,
}

/// 중심 채널 42(80 MHz)의 출력 한도를 공장 보정의 기준(OFDM 54 Mbps, VHT MCS7)에서 잰 값: 20 MHz OFDM,
/// 80 MHz VHT 1스트림, 2스트림. T3U Nano의 RFE 3을 비롯해 우리가 받는 RFE 종류에 모두 맞습니다.
struct Limits {
    ofdm: i8,
    one: i8,
    two: i8,
}

const JAPAN: Limits = Limits { ofdm: 4, one: 4, two: -2 };
const EUROPE: Limits = Limits { ofdm: 6, one: 6, two: -4 };
/// 모르는 나라: 표에 있는 한도 가운데 가장 낮은 것.
const STRICTEST: Limits = Limits { ofdm: 4, one: -4, two: -6 };

/// 유럽(ETSI) 한도를 쓰는 나라 가운데 AirDrop이 44에서 만나는 곳 (Linux rtw88 regd.c).
const ETSI: [&str; 3] = [
    "AD AF AI AL AT AZ BA BE BG BT BY CH CY CZ DE DK DZ EE EG ES ET FI FO FR GB GE GF GI GL GP",
    "GR HR HU IE IL IM IR IS IT KH LI LS LT LU LV MA MC MD ME MK MQ MR MT MW NL NO PF PL PM PT",
    "RE RO RU SA SE SI SK SM TD TN TR UZ VA WF YT ZA ZW",
];

fn limits(country: Option<[u8; 2]>) -> Limits {
    let country = country.unwrap_or_default();
    if &country == b"JP" {
        JAPAN
    } else if ETSI.iter().flat_map(|row| row.split(' ')).any(|c| c.as_bytes() == country) {
        EUROPE
    } else {
        STRICTEST
    }
}

impl Efuse {
    /// 경로 path가 중심 채널 center에서 속도 rate에 쓰는 지수.
    pub fn tx_power(&self, p: TxPower, country: Option<[u8; 2]>, path: usize, center: u8, rate: u8) -> u8 {
        let shift = self.tx_power_shift(path, center);
        let at = |index: u8| (index as i8 + shift).clamp(0, 0x3f);
        let fixed = at(p.index);
        let index = match (p.slow, self.slow_power(country, path, center, rate)) {
            (Some(most), Some(allowed)) => allowed.clamp(fixed, at(most).max(fixed)),
            _ => fixed,
        };
        index as u8
    }

    /// 느린 속도(QPSK와 16-QAM, 24 Mbps까지)에 허용되는 지수 (rtw_phy_get_tx_power_index). 보정값이 없거나
    /// 42가 아니면 없습니다. 이 속도들의 출력 표 값은 언제나 한도보다 높으므로 한도만 봅니다.
    fn slow_power(&self, country: Option<[u8; 2]>, path: usize, center: u8, rate: u8) -> Option<i8> {
        if center != 42 {
            return None;
        }
        // rtw_5g_txpwr_idx: 채널 묶음의 기준 14개, 그 뒤 4비트씩의 차이.
        let map = self.map.get(TXPWR_5G_A + TXPWR_PATH * path..)?.get(..24)?;
        let (low, high) = (map[0], map[1]);
        if low >= 0x40 || high >= 0x40 {
            return None;
        }
        let (low, high) = (low as i8, high as i8);
        let ofdm = (map[14] << 4) as i8 >> 4;
        let bw80 = |at: usize| map[at] as i8 >> 4;
        let limits = limits(country);
        match rate {
            4..=8 => Some(low + ofdm + limits.ofdm),
            44..=48 => Some((low + high) / 2 + bw80(20) + limits.one),
            54..=58 => Some((low + high) / 2 + bw80(20) + bw80(21) + limits.two),
            _ => None,
        }
    }

    /// 속도 rate가 [TUNED]로 보낼 때보다 몇 dB 약하게 나가는지 (두 경로의 평균).
    pub fn weaker_db(&self, p: TxPower, country: Option<[u8; 2]>, center: u8, rate: u8) -> f32 {
        let path = |path| {
            let tuned = TUNED as i8 + self.tx_power_shift(path, center);
            tuned as f32 - self.tx_power(p, country, path, center, rate) as f32
        };
        ((path(0) + path(1)) / 4.0).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M12: u8 = 6;
    const M54: u8 = 11;
    const ONE_1: u8 = 45;
    const ONE_7: u8 = 51;
    const TWO_1: u8 = 55;
    const TWO_7: u8 = 61;
    const SLOW_44: TxPower = TxPower { index: 40, slow: Some(52) };

    /// 두 경로의 묶음 36-40, 44-48, 149-153의 기준값, 차이는 모두 0.
    fn adapter(a: [u8; 3], b: [u8; 3]) -> Efuse {
        let mut map = vec![0xffu8; 768];
        for (path, v) in [a, b].into_iter().enumerate() {
            let at = TXPWR_5G_A + TXPWR_PATH * path;
            (map[at], map[at + 1], map[at + 10]) = (v[0], v[1], v[2]);
            map[at + 14..at + 24].fill(0);
        }
        Efuse::parse(map)
    }

    #[test]
    fn slow_rates_go_up_to_the_country_limit() {
        // 이슈 2의 어댑터처럼 42의 보정이 155보다 4, 2 높습니다.
        let e = adapter([46, 46, 42], [44, 44, 42]);
        let index = |country: &[u8; 2], rate| [0, 1].map(|path| e.tx_power(SLOW_44, Some(*country), path, 42, rate));
        for rate in [M54, ONE_7, TWO_7] {
            assert_eq!(index(b"JP", rate), [44, 42], "64-QAM stays where it was tried");
        }
        assert_eq!([M12, ONE_1, TWO_1].map(|r| index(b"JP", r)), [[50, 48], [50, 48], [44, 42]]);
        assert_eq!([M12, ONE_1, TWO_1].map(|r| index(b"DE", r)), [[52, 50], [52, 50], [44, 42]]);
        assert_eq!([M12, ONE_1, TWO_1].map(|r| index(b"??", r)), [[50, 48], [44, 42], [44, 42]]);
        // 신호가 약한 만큼: 64-QAM은 6 dB, 느린 1스트림은 3 dB.
        let weaker = |rate| e.weaker_db(SLOW_44, Some(*b"JP"), 42, rate);
        assert_eq!([TWO_7, TWO_1, ONE_1].map(weaker), [6.0, 6.0, 3.0]);
    }

    #[test]
    fn slow_rates_never_pass_what_every_rate_used_before() {
        let e = adapter([60, 60, 58], [60, 60, 58]);
        assert_eq!(e.tx_power(SLOW_44, Some(*b"DE"), 0, 42, ONE_1), 54);
        // 보정값이 없으면, 그리고 다른 묶음에서는 고정 지수 그대로.
        let blank = Efuse::parse(vec![0xff; 768]);
        assert_eq!(blank.tx_power(SLOW_44, Some(*b"JP"), 0, 42, ONE_1), 40);
        let usual = TxPower { index: TUNED, slow: None };
        for rate in 0..RATES {
            assert_eq!(e.tx_power(usual, Some(*b"KR"), 0, 155, rate), 52);
            assert_eq!(e.weaker_db(usual, Some(*b"KR"), 155, rate), 0.0);
        }
    }

    #[test]
    fn calibration_differences_are_signed() {
        let mut e = adapter([46, 44, 42], [46, 46, 42]);
        let at = TXPWR_5G_A;
        // OFDM -2, 80 MHz 1스트림 +1.
        (e.map[at + 14], e.map[at + 20]) = (0x0e, 0x10);
        assert_eq!(e.slow_power(Some(*b"JP"), 0, 42, M12), Some(48));
        assert_eq!(e.slow_power(Some(*b"JP"), 0, 42, ONE_1), Some(50));
    }
}
