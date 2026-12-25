//! 다른 80 MHz로 빠르게 옮기기([Radio::tune])를 잽니다: 켜는 데 더 드는 시간, 오가는 시간, 옮긴 뒤의
//! 레지스터가 채널을 통째로 바꾼 것과 같은지, 그리고 채널마다 들리는 비콘.
//! WirDrop을 끄고 RTL8912AU로: cargo run --release -p wirdrop-radio --example hop -- [home] [far] [bw] [rounds]
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use wirdrop_radio::usb::Reader;
use wirdrop_radio::{Config, Radio, UsbId};

/// ms 동안 들은 비콘을 공유기의 주 채널(HT Operation)마다 셉니다. 둘째 값은 깨진 프레임.
fn beacons(radio: &Radio, rx: &mut Reader, ms: u64) -> std::io::Result<(BTreeMap<u8, u32>, u32)> {
    let (mut heard, mut bad) = (BTreeMap::new(), 0);
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        rx.next_timeout(Duration::from_millis(2), |buf| {
            radio.parse(buf, |f| {
                bad += f.crc_err as u32;
                if f.crc_err || f.data.first() != Some(&0x80) {
                    return;
                }
                let mut rest = f.data.get(36..).unwrap_or_default();
                while let [id, len, tail @ ..] = rest {
                    let Some((body, next)) = tail.split_at_checked(*len as usize) else {
                        break;
                    };
                    if let (61, Some(ch)) = (*id, body.first()) {
                        *heard.entry(*ch).or_default() += 1;
                    }
                    rest = next;
                }
            });
        })?;
    }
    Ok((heard, bad))
}

fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt().with_writer(std::io::stderr).with_target(false).init();
    let arg = |i: usize, d: u64| std::env::args().nth(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (home, far, bw, rounds) = (arg(1, 149) as u8, arg(2, 36) as u8, arg(3, 80) as u16, arg(4, 40));
    // usbfwd처럼.
    // SAFETY: 우리 프로세스와 스레드 자신의 우선순위.
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let t = Instant::now();
    let radio = Radio::open(Config {
        usb: UsbId::RTL8912AU,
        channel: home,
        bw_mhz: bw,
        country: Some(*b"KR"),
        far: Some(far),
        ..Config::default()
    })?;
    println!("up after {} ms, can hop: {}", t.elapsed().as_millis(), radio.can_hop());
    let chip = radio.rtw89().expect("an RTL8912AU");
    for (ch, differ) in chip.hop_check(radio.hop().expect("the far channel"))? {
        println!("channel {ch}: {} registers differ from a full change {differ:x?}", differ.len());
    }
    let mut rx = radio.receiver(8)?;
    let mut us: BTreeMap<u8, Vec<u128>> = BTreeMap::new();
    let mut heard: BTreeMap<u8, (BTreeMap<u8, u32>, u32)> = BTreeMap::new();
    for _ in 0..rounds {
        for ch in [far, home] {
            let t = Instant::now();
            radio.tune(ch)?;
            us.entry(ch).or_default().push(t.elapsed().as_micros());
            let (h, bad) = beacons(&radio, &mut rx, 105)?;
            let sum = heard.entry(ch).or_default();
            sum.1 += bad;
            for (c, n) in h {
                *sum.0.entry(c).or_default() += n;
            }
        }
    }
    for (ch, mut v) in us {
        v.sort_unstable();
        let (h, bad) = &heard[&ch];
        println!(
            "to {ch}: median {} us, 95% {} us, max {} us | on it {:.1} s, beacons by channel {h:?}, {bad} bad frames",
            v[v.len() / 2],
            v[v.len() * 95 / 100],
            v[v.len() - 1],
            v.len() as f64 * 0.105
        );
    }
    drop(rx);
    radio.close();
    Ok(())
}
