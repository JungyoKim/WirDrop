//! 149번(80 MHz)과 6 GHz 17번(160 MHz) 사이를 빠르게 오가는 데 드는 시간을 잽니다: 통째로 바꿀 때와
//! [Hop]으로 바꿀 때, 그리고 옮긴 뒤의 레지스터가 통째로 바꾼 것과 같은지. 데이터는 보내지 않습니다.
//! WirDrop을 끄고 RTL8912AU로: cargo run --release -p wirdrop-radio --example hop6 -- [rounds]
use std::time::{Duration, Instant};

use wirdrop_radio::rtl8922a::{Band, Bw, Chan};
use wirdrop_radio::{Config, Radio, UsbId};

fn show(name: &str, mut v: Vec<u128>) {
    v.sort_unstable();
    println!(
        "{name}: median {} us, 95% {} us, max {} us (n={})",
        v[v.len() / 2],
        v[v.len() * 95 / 100],
        v[v.len() - 1],
        v.len()
    );
}

fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt().with_writer(std::io::stderr).with_target(false).init();
    let rounds: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    // usbfwd처럼.
    // SAFETY: 우리 프로세스와 스레드 자신의 우선순위.
    unsafe {
        use windows::Win32::System::Threading::*;
        let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
    let radio = Radio::open(Config {
        usb: UsbId::RTL8912AU,
        channel: 149,
        bw_mhz: 80,
        country: Some(*b"KR"),
        ..Config::default()
    })?;
    let chip = radio.rtw89().expect("an RTL8912AU");
    let home = Chan::around(149, Bw::B80);
    for (name, far) in [
        ("6 GHz 17, 160 MHz", Chan::new(Band::G6, 15, 17, Bw::B160)),
        ("6 GHz 17, 80 MHz", Chan::new(Band::G6, 23, 17, Bw::B80)),
    ] {
        println!("== {name}");
        let t = Instant::now();
        let (hop, rfk) = match chip.prepare_hop(&home, &far) {
            Ok(x) => x,
            Err(e) => {
                println!("can't prepare: {e}");
                continue;
            }
        };
        let ok = rfk.iter().filter(|r| r.ok()).count();
        let (back, out) = hop.writes();
        println!(
            "ready after {} ms, calibration {ok}/{}, {out} registers there, {back} back",
            t.elapsed().as_millis(),
            rfk.len()
        );
        for (ch, differ) in chip.hop_check(&hop)? {
            println!("channel {ch}: {} registers differ from a full change {differ:x?}", differ.len());
        }
        let (mut full, mut there, mut home_us) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..10 {
            for c in [&far, &home] {
                let t = Instant::now();
                chip.set_channel(c)?;
                full.push(t.elapsed().as_micros());
            }
        }
        for _ in 0..rounds {
            for (c, v) in [(&far, &mut there), (&home, &mut home_us)] {
                let t = Instant::now();
                chip.hop(&hop, c)?;
                v.push(t.elapsed().as_micros());
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        show("full change", full);
        show("hop there", there);
        show("hop back", home_us);
    }
    radio.close();
    Ok(())
}
