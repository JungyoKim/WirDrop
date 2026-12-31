//! usbfwd: USB 어댑터(wirdrop-radio가 WinUSB로 사용자 모드에서 구동)와 이 PC의 wirdrop 라이브러리
//! 사이에서 AWDL 프레임을 루프백 UDP로 나릅니다.
//!
//!     무선 -> 호스트: [u8 1][i8 rssi, 모르면 -128][u16 le 길이] + 802.11 프레임 (FCS 없음)
//!     호스트 -> 무선: [u8 1][u8 속도: 500 kb/s 단위, 또는 0x80|MCS][u8 플래그: bit0 ACK 없음][u8 0] + 프레임
//!
//! 무선 -> 호스트 데이터그램 하나에는 USB 전송 하나에서 나온 프레임들이 위 모양으로 잇달아 듭니다.
//! 호스트 -> 무선도 [u8 2][속도][플래그][u8 0][u16 le 길이] + 프레임을 잇달아 담을 수 있습니다. 프레임마다
//! 데이터그램 하나면 받기 1.26 GB에 시스템 호출만 양쪽 합쳐 수십만 번입니다.
//!
//! --mac으로 오는 프레임에는 어댑터의 하드웨어 ACK/Block Ack 응답기가 답하므로 iPhone은 확인받는
//! A-MPDU를 연달아 보낼 수 있습니다.
//!
//!     usbfwd --mac aa:bb:cc:dd:ee:ff [--port 7770] [--peer 127.0.0.1:7771] [--channel 149]
//!            [--bw 20|40|80] [--stop-file PATH]
//!
//! 환경 변수:
//!
//!     USBFWD_VID / USBFWD_PID       어댑터 (기본: 꽂혀 있는 것, RTL8912AU 0bda:8912가 먼저, 아니면
//!                                   2357:012e TP-Link Archer T3U Nano)
//!     USBFWD_COUNTRY=KR             송신 출력 한도의 나라 (ISO 3166 두 글자)
//!     USBFWD_RETRY_LIMIT            유니캐스트 프레임의 하드웨어 재전송 횟수 (기본 8, RTL8912AU 32)
//!     USBFWD_TX_POWER               RTL8822B: 모든 속도에 쓰는 고정 TXAGC 지수 (기본은 채널과 속도에
//!                                   따라: default_tx_power 참고)
//!     USBFWD_DATA_VHT=nss/mcs[/sgi[/ldpc]]  채널 전체 폭을 쓰는 이 VHT 속도로 유니캐스트 데이터
//!     USBFWD_FAR_VHT=...            USBFWD_FAR_RSSI보다 약하게 들리는 상대에게 쓰는 속도
//!                                   (rtw88의 0-100 척도, 기본 50: -50 dBm); 기본 2/5
//!                                   (더 약한 상대는 더 느린 속도: rate_steps 참고)
//!     USBFWD_ACK_VHT=...            순수 TCP ACK의 속도 (기본: 데이터 속도)
//!     USBFWD_DATA_HE=nss/mcs        RTL8912AU: 신호가 센 상대에게 유니캐스트 데이터를 이 HE(Wi-Fi 6)
//!                                   속도로 (MCS 0-11, 0.8 us 보호 구간, LDPC; 기본 2/11, 0 = 끔).
//!                                   약한 상대와 순수 TCP ACK는 위 VHT 속도 그대로
//!     USBFWD_TX_BA=1                owly의 Block Ack 합의를 따라 상대에게 A-MPDU로 보냄
//!     USBFWD_AMPDU=tid/max[/density] A-MPDU 하나에 최대 이만큼의 MPDU (기본 16),
//!                                   802.11 밀도 코드 간격 (기본 6, 8 us)
//!     USBFWD_TX_AGG=frames[/kb]     RTL8912AU: USB 전송 하나에 담는 프레임 수와 KB (기본 16/20,
//!                                   1 = 프레임마다 전송 하나)
//!     USBFWD_BFEE=1                 보내는 상대의 채널 측정에 답함 (SU 빔포밍 수신)
//!     USBFWD_REORDER_MS (80), USBFWD_ACK_QUIET_US (200, RTL8912AU 1000),
//!     USBFWD_ACK_HOLD_US (2000, RTL8912AU 6000)
//!     USBFWD_ACK_EOF_US             RTL8912AU: 상대의 데이터 PPDU가 끝나고 이만큼(us) 뒤 잡아 둔 TCP
//!                                   ACK를 칩에 넘기고, 상대가 그것에 답할 때까지 다음 것은 여기서
//!                                   합침 (기본 60, 0 = 조용한 시간만 봄)
//!     USBFWD_RX_READS               걸어 두는 USB 읽기의 수 (8, RTL8912AU 64)
//!     USBFWD_ACK_POLL=0             ACK를 잡아 두는 동안 잠들지 않고 지켜보기를 끔 (기본 켬)
//!     USBFWD_TX_AMSDU=bytes         RTL8912AU: 호스트가 연달아 보낸 같은 상대의 데이터 프레임을
//!                                   이 크기까지 A-MSDU 하나로 (기본 7935, 0 = 안 합침)
//!     USBFWD_IGI                    동적 이득 대신 고정 초기 이득
//!     USBFWD_EDCCA=1                에너지 감지 문턱이 이득을 따름 (rtw88의 적응 모드); 기본 끔
//!     USBFWD_PWRTRACK=1             온도에 맞춘 송신 출력 추적 (기본 끔)
//!     USBFWD_TX_REPORT=N            N번째 유니캐스트 데이터 프레임마다 확인 여부를 펌웨어에 물음
//!                                   (기본 8; 0 = 안 물음)
//!     USBFWD_SW_BAR=0               하드웨어가 포기한 프레임에서 상대의 수신 창이 멈춰도 여기서
//!                                   Block Ack Request를 보내지 않음 (기본 보냄)
//!     USBFWD_ACK_VO=1               순수 TCP ACK를 음성 큐로: 채널을 고정 34 us만 기다리므로 최선
//!                                   노력 송신자의 가장 이른 43 us보다 앞서, 답하는 데이터와 동시에
//!                                   시작하는 일이 없음
//!     USBFWD_UP_BATCH=0             USB 전송 하나의 프레임들을 데이터그램 하나로 묶지 않음
//!     USBFWD_HIGHQOS=0              Windows의 전력 조절(EcoQoS)에서 빼지 않음
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, SocketAddrV4, UdpSocket};
use std::os::windows::io::AsRawSocket;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::time::{Duration, Instant};

use wirdrop_radio::dm::{Dm, rssi_of};
use wirdrop_radio::radio::{AWDL_BSSID, C2h, RATE_CODES, mac_str, rate_name, rate_streams};
use wirdrop_radio::rtl8822b::txpwr::{self, TxPower};
use wirdrop_radio::rtl8822b::{RXERR_MAC_DROP, RXERR_VHT_OK};
use wirdrop_radio::{Config, Radio, RxFrame, TxFrame, TxRate, Usb, UsbId, rtl8922a};

macro_rules! log {
    ($($t:tt)*) => {{
        eprintln!("usbfwd: {}", format!($($t)*));
    }};
}

fn env_num<T: std::str::FromStr>(k: &str) -> Option<T> {
    std::env::var(k).ok().and_then(|v| {
        let v = v.trim();
        if let Some(h) = v.strip_prefix("0x") {
            u64::from_str_radix(h, 16).ok().and_then(|n| n.to_string().parse().ok())
        } else {
            v.parse().ok()
        }
    })
}

/// RTL8822B의 송신 출력 지수. 가장 빠른 64-QAM이 견디는 값이어야 합니다. 149에서는 iPhone과 재며 고른
/// 52를 모든 속도에 씁니다 (63은 링크가 끊깁니다). 36~64번에서는 공장 보정이 이 값을 더 올리기도
/// 합니다(이슈 2의 T3U Nano는 경로마다 +4, +2). 그 어댑터로 44에서 Mac에 보내 보니 52는 네 번 모두
/// 멈췄고, 50은 두 번에 한 번, 24~48은 한 번도 멈추지 않았으며 24~44는 속도도 비슷했습니다. 그래서
/// 40인데, 욕실에 둔 iPhone에는 약했습니다(-69 dBm에서 시작해 10 MB쯤에서 멈춤). 느린 속도는 그 나라의
/// 한도까지, 149에서 쓰던 값을 넘지 않게 올립니다 ([Efuse::tx_power](wirdrop_radio::rtl8822b::Efuse)).
fn default_tx_power(channel: u8) -> TxPower {
    if channel < 100 {
        TxPower {
            index: 40,
            slow: Some(txpwr::TUNED),
        }
    } else {
        TxPower {
            index: txpwr::TUNED,
            slow: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Vht {
    nss: u8,
    mcs: u8,
    sgi: bool,
    ldpc: bool,
}

impl Vht {
    const fn new(nss: u8, mcs: u8) -> Vht {
        Vht {
            nss,
            mcs,
            sgi: false,
            ldpc: false,
        }
    }

    /// 80 MHz, 긴 보호 구간에서의 PHY 속도 (100 kb/s 단위): 속도 비교용.
    fn speed(self) -> u32 {
        const ONE_STREAM: [u32; 10] = [293, 585, 878, 1170, 1755, 2340, 2633, 2925, 3510, 3900];
        ONE_STREAM[usize::from(self.mcs.min(9))] * u32::from(self.nss)
    }

    fn name(self) -> String {
        format!("VHT {}/{}", self.nss, self.mcs)
    }
}

/// far_rssi보다 약하게 들리는 상대는 문턱 하나 아래마다 한 단계씩 더 느린 속도를 받습니다 (rtw88의
/// 0-100 척도, 대략 dBm + 100). 하드웨어는 받은 속도 하나로만 재전송하므로 링크가 감당 못 하는
/// 속도면 프레임을 그대로 잃습니다: -75 dBm의 폰은 2/5로 보낸 우리 TCP SYN을 끝내 받지 못했습니다.
/// 이 값들은 Apple 기기가 그 신호에서 우리에게 보내는 속도를 따릅니다 (-60 ~ -70 dBm 근처에서 2SS
/// MCS1-3).
const WEAKER: [(f32, Vht); 3] = [(40.0, Vht::new(2, 3)), (32.0, Vht::new(2, 1)), (26.0, Vht::new(1, 1))];

/// 약한 상대에게 쓰는 속도의 단계들: 신호가 문턱보다 약하면 그 속도. 문턱은 149의 출력에서 정했으므로,
/// 어떤 속도를 그보다 약하게 보내면(weaker_db) 상대에게는 그만큼 먼저 닿지 않게 되고, 그 다음 단계로
/// 그만큼 일찍 내려갑니다. 그때는 가장 느린 단계도 하나 더 둡니다. data는 가까운 상대에게 쓰는 속도.
fn rate_steps(first: (f32, Vht), data: Vht, weaker_db: impl Fn(Vht) -> f32) -> Vec<(f32, Vht)> {
    let mut steps = vec![first];
    steps.extend(WEAKER);
    if weaker_db(data) > 0.0 {
        steps.push((20.0, Vht::new(1, 0)));
    }
    let mut faster = data;
    for (below, rate) in &mut steps {
        *below += weaker_db(faster);
        faster = *rate;
    }
    steps
}

/// 상대 하나에게 이 속도(nss, mcs)로 보내려던 프레임들.
type PeerRate = ([u8; 6], (u8, u8));

/// nss/mcs[/sgi[/ldpc]].
fn parse_vht(k: &str) -> Option<Vht> {
    let v = std::env::var(k).ok()?;
    let p: Vec<u8> = v.split('/').filter_map(|x| x.trim().parse().ok()).collect();
    if p.len() >= 2 && (1..=2).contains(&p[0]) && p[1] <= 9 {
        Some(Vht {
            nss: p[0],
            mcs: p[1],
            sgi: p.get(2) == Some(&1),
            ldpc: p.get(3) == Some(&1),
        })
    } else {
        log!("ignoring {k}='{v}' (want nss/mcs[/sgi[/ldpc]])");
        None
    }
}

fn now_ns() -> i64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as i64
}

/// 무선 -> 호스트 데이터그램 하나에 담는 바이트 (UDP 한도 65507 아래).
const UP_MAX: usize = 60_000;

/// 스레드 사이에 나누는 Win32 자동 리셋 이벤트와, 그것이나 µs 단위 시한 가운데 먼저 오는 것을 기다리는
/// 고해상도 타이머. Windows 타이머는 0.5 ms 단위로 올림하므로 시한은 늦을 수만 있습니다.
mod wait {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateEventW(attr: *const c_void, manual: i32, initial: i32, name: *const u16) -> isize;
        fn SetEvent(h: isize) -> i32;
        fn CreateWaitableTimerExW(attr: *const c_void, name: *const u16, flags: u32, access: u32) -> isize;
        fn SetWaitableTimer(h: isize, due: *const i64, period: i32, f: *const c_void, arg: *const c_void, resume: i32) -> i32;
        fn WaitForMultipleObjects(n: u32, h: *const isize, all: i32, ms: u32) -> u32;
    }

    pub struct Event(isize);

    impl Event {
        pub fn new() -> Event {
            // SAFETY: 이름 없는 자동 리셋 이벤트. 프로세스와 함께 닫힙니다.
            Event(unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) })
        }

        pub fn set(&self) {
            // SAFETY: 우리 이벤트.
            unsafe { SetEvent(self.0) };
        }
    }

    /// 이 스레드의 고해상도 타이머.
    pub struct Timer(isize);

    impl Timer {
        pub fn new() -> Timer {
            const HIGH_RESOLUTION: u32 = 2;
            const ALL_ACCESS: u32 = 0x1f_0003;
            // SAFETY: 이름 없는 타이머. 프로세스와 함께 닫힙니다.
            Timer(unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), HIGH_RESOLUTION, ALL_ACCESS) })
        }

        /// ev가 켜지거나 us가 지날 때까지 잠듭니다.
        pub fn wait(&self, ev: &Event, us: i64) {
            let due = -(us.max(1) * 10);
            // SAFETY: 우리 타이머와 이벤트 핸들.
            unsafe {
                if self.0 == 0 || SetWaitableTimer(self.0, &due, 0, std::ptr::null(), std::ptr::null(), 0) == 0 {
                    std::thread::sleep(std::time::Duration::from_micros(us.max(1) as u64));
                    return;
                }
                let h = [ev.0, self.0];
                WaitForMultipleObjects(2, h.as_ptr(), 0, 1000);
            }
        }
    }
}

#[derive(Default)]
struct Stats {
    rx_all: AtomicU64,
    rx_bad: AtomicU64,
    rx_fwd: AtomicU64,
    rx_to_us: AtomicU64,
    rx_retry: AtomicU64,
    rx_aggr: AtomicU64,
    tx: AtomicU64,
    tx_fail: AtomicU64,
    tx_vht: AtomicU64,
    tx_agg: AtomicU64,
    ba_open: AtomicU64,
    ba_closed: AtomicU64,
    ro_held: AtomicU64,
    ro_dup: AtomicU64,
    ro_old: AtomicU64,
    ro_skip: AtomicU64,
    ro_bar: AtomicU64,
    ack_paced: AtomicU64,
    ack_merged: AtomicU64,
    /// 우리가 보낸 유니캐스트 프레임에 상대가 돌려준 802.11 ACK, 그리고 그 답을 기다리다 그만둔 TCP ACK.
    ack_answers: AtomicU64,
    ack_unanswered: AtomicU64,
    /// 칩이 받고도 담을 자리가 없어 버렸다고 알린 MPDU ([RxFrame::dropped]).
    chip_drops: AtomicU64,
    /// 이번 통계 구간에 까닭을 적은 빠진 프레임.
    missed_logged: AtomicU64,
    ndpa_to_us: AtomicU64,
    ndpa_other: AtomicU64,
    ppdu_frames: AtomicU64,
    ppdu_count: AtomicU64,
    /// 끝을 안 PPDU (RTL8912AU의 PPDU 상태 보고), 그 가운데 우리에게 파일 내용을 실어 온 것.
    ppdu_ends: AtomicU64,
    data_ends: AtomicU64,
    rpt_ampdu_ok: AtomicU64,
    rpt_ampdu_fail: AtomicU64,
    rpt_single_ok: AtomicU64,
    rpt_single_fail: AtomicU64,
    rpt_lost: AtomicU64,
    ba_rx: AtomicU64,
    ba_rx_holes: AtomicU64,
    bar_sent: AtomicU64,
    /// 호스트의 데이터 프레임을 합쳐 만든 A-MSDU와 그 안의 MSDU 수.
    tx_amsdu: AtomicU64,
    tx_amsdu_msdus: AtomicU64,
    rx_to_us_bytes: AtomicU64,
    /// 호스트가 청한 채널 이동 ([Radio::tune]): 횟수, 걸린 시간(합과 최대, µs), 실패.
    moves: AtomicU64,
    move_us: AtomicU64,
    move_max_us: AtomicU64,
    move_fail: AtomicU64,
    /// 그 가운데 다른 80 MHz 묶음으로 간 것 (이쪽이 몇 ms씩 걸립니다): 횟수, 걸린 시간의 합과 최대.
    hops: AtomicU64,
    hop_us: AtomicU64,
    hop_max_us: AtomicU64,
    /// 처음 채널이 아닌 주 채널에 있을 때 우리에게 온 데이터 프레임.
    rx_to_us_moved: AtomicU64,
}

/// 상대가 우리에게 보낸 Block Ack이 알려 주는 그 수신 창.
#[derive(Clone, Copy)]
struct BaView {
    ssn: u16,
    bitmap: u64,
    /// 창 시작이 마지막으로 움직인 때.
    moved: Instant,
    /// 마지막 Block Ack이 온 때.
    last: Instant,
    /// 이 창 시작에 대해 마지막으로 Block Ack Request를 보낸 때.
    bar_at: Option<Instant>,
}

/// 상대 하나에 대한 Block Ack (USBFWD_TX_BA): owly가 Apple 상대마다 TID 0 합의를 청하고, 여기서
/// 받기로 보이는 상대의 ADDBA 응답이 그것을 엽니다. QoS 데이터는 무선으로 가면서 여기서 받는 쪽마다
/// 번호를 매기므로, 간격 조절기가 합쳐 없앤 ACK가 상대의 재정렬 창에 구멍을 남기지 않고, 우리 ADDBA
/// 요청은 세션이 시작하는 번호를 싣습니다.
#[derive(Clone, Copy)]
struct BaPeer {
    mac: [u8; 6],
    /// 마지막으로 쓴 때 ([BaTable::peer]).
    at: Instant,
    up: bool,
    amsdu: bool,
    window: u16,
    next_sn: u16,
    /// A-MPDU 안에 마지막으로 보낸 순서 번호와 그때.
    last_agg_sn: u16,
    last_agg_at: Option<Instant>,
}

/// 상대 [BA_PEERS]까지, 넘치면 가장 오래 쓰지 않은 것이 자리를 내줍니다. 엔진은 들리는 AWDL 상대마다
/// 3초에 한 번 보내고 iPhone은 주소를 자주 바꾸므로, 사람이 많은 곳에서는 금방, 어디서든 며칠이면
/// 많은 상대가 지나갑니다. 자리를 빼앗긴 상대는 합의와 순서 번호를 잃어 A-MPDU 없이 느려집니다.
#[derive(Default)]
struct BaTable(Vec<BaPeer>);

const BA_PEERS: usize = 64;

impl BaTable {
    /// 우리가 보내는 상대 (처음이면 새로). 방금 쓴 것을 맨 앞에 둡니다: 프레임마다 찾습니다.
    fn peer(&mut self, mac: &[u8]) -> &mut BaPeer {
        let now = Instant::now();
        let i = self.0.iter().position(|p| p.mac == mac[..6]).unwrap_or_else(|| {
            let mut fresh = BaPeer {
                mac: [0; 6],
                at: now,
                up: false,
                amsdu: false,
                window: 0,
                next_sn: 0,
                last_agg_sn: 0,
                last_agg_at: None,
            };
            fresh.mac.copy_from_slice(&mac[..6]);
            if self.0.len() < BA_PEERS {
                self.0.push(fresh);
                return self.0.len() - 1;
            }
            let oldest = (0..self.0.len()).min_by_key(|&i| self.0[i].at).unwrap_or(0);
            self.0[oldest] = fresh;
            oldest
        });
        self.0.swap(0, i);
        self.0[0].at = now;
        &mut self.0[0]
    }

    /// 이미 보내 본 상대. 받은 프레임으로는 자리를 만들지 않습니다: 보낸 이 주소는 아무나 지어냅니다.
    fn known(&mut self, mac: &[u8]) -> Option<&mut BaPeer> {
        self.0.iter_mut().find(|p| p.mac == mac[..6])
    }
}

// --- 802.11 수신 재정렬 (Block Ack 세션에서 mac80211의 재정렬 버퍼가 하는 일) ---
// 어댑터가 iPhone의 A-MPDU에 하드웨어 Block Ack로 답하므로, Block Ack 비트맵에서 빠져 iPhone이 다시
// 보낸 MPDU는 뒤의 것들보다 늦게 오고, iPhone이 Block Ack을 놓친 MPDU는 두 번 옵니다. 오는 대로
// 올리면 TCP가 순서가 뒤바뀐 세그먼트와 중복을 보고, iPhone의 빠른 재전송이 창을 줄입니다. 그래서
// 우리에게 온 유니캐스트 QoS 데이터는 (TA, TID)마다 순서 번호대로 중복을 빼고 내보냅니다. 구멍은
// 길어야 USBFWD_REORDER_MS 기다리고, Block Ack Request는 창을 옮깁니다.
const WIN: usize = 64;
/// 재정렬하는 (상대, TID) 수의 한도: 보낸 이 주소는 아무나 지어낼 수 있습니다.
const RO_MAX: usize = 128;

struct Held {
    d: Vec<u8>,
    t: Instant,
    used: bool,
}

struct Reorder {
    head: u16,
    last: Instant,
    stored: usize,
    old_run: usize,
    /// 최근 64~128개 순서 번호 가운데 호스트로 간 것: 창 뒤의 프레임은 우리가 내보냈을 때만 진짜
    /// 중복입니다 (버림).
    rel: [u64; 2],
    rel_block: i32,
    slot: Vec<Held>,
}

impl Reorder {
    fn new(head: u16, now: Instant) -> Reorder {
        Reorder {
            head,
            last: now,
            stored: 0,
            old_run: 0,
            rel: [0; 2],
            rel_block: -1,
            slot: (0..WIN)
                .map(|_| Held {
                    d: Vec::new(),
                    t: now,
                    used: false,
                })
                .collect(),
        }
    }
    /// 번호를 sn부터 다시 셉니다 (새 세션, 오래 쉰 뒤): 옛 기록으로 새 번호를 중복으로 보지 않게.
    fn restart(&mut self, sn: u16) {
        self.head = sn;
        self.old_run = 0;
        self.rel = [0; 2];
        self.rel_block = -1;
    }
    fn rel_test(&self, sn: u16) -> bool {
        (self.rel[((sn >> 6) & 1) as usize] >> (sn & 63)) & 1 != 0
    }
    fn rel_mark(&mut self, sn: u16) {
        let block = (sn >> 6) as i32;
        if block != self.rel_block {
            self.rel[(block & 1) as usize] = 0;
            self.rel_block = block;
        }
        self.rel[(block & 1) as usize] |= 1u64 << (sn & 63);
    }
}

struct Relay {
    ours: [u8; 6],
    sock: UdpSocket,
    peer: Mutex<Option<SocketAddr>>,
    last_rssi: AtomicI64,
    last_rx_ns: AtomicI64,
    /// 우리에게 파일 내용을 실어 온 PPDU가 마지막으로 끝난 것을 안 시각 (now_ns).
    data_end_ns: AtomicI64,
    /// 상대의 802.11 ACK를 마지막으로 들은 시각 (now_ns): 우리 프레임이 칩에서 나가 닿았습니다.
    answered_ns: AtomicI64,
    /// 칩의 버린 MPDU 카운터의 지난 값 (16비트, 처음에는 -1).
    dropped: AtomicI64,
    stats: Stats,
    tx_ba: bool,
    /// 순수 TCP ACK를 음성 큐로 (USBFWD_ACK_VO).
    ack_vo: bool,
    /// 약하게 들리는 상대의 데이터 속도 ([rate_steps]), 그리고 상대마다 프레임이 마지막으로 간 단계
    /// (바뀌면 로그에 남김).
    rate_steps: Vec<(f32, Vht)>,
    rate_step: Mutex<HashMap<PeerRate, usize>>,
    ba: Mutex<BaTable>,
    reorder_ms: u64,
    ro: Mutex<HashMap<u64, Reorder>>,
    bfee: bool,
    bfer_want: Mutex<Option<[u8; 6]>>,
    bfer_dirty: AtomicBool,
    rate_hist: Mutex<HashMap<u8, u64>>,
    bw_hist: [AtomicU64; 4],
    path: Mutex<PathStats>,
    last_ppdu: Mutex<i32>,
    ndpa_logged: AtomicU64,
    stop: AtomicBool,
    /// RTL8912AU의 안전장치: 신호가 센 상대가 우리에게 보낸 프레임을 거의 모두 거듭 보내면 상대가
    /// 우리 응답(ACK, Block Ack)을 받지 못하는 것이므로, 최근 우리에게 온 유니캐스트 프레임과 그중
    /// 재전송을 세어 (창의 시작, 수, 재전송) 알아차리고 어댑터를 다시 올립니다. 그렇게 되던 알려진
    /// 원인 (비워 둔 상대의 CMAC 표, [rtl8922a::Rtl8922a::add_peer])은 고쳤습니다.
    answers: Mutex<AnswerWindow>,
    check_answers: bool,
    /// 이때까지는 보지 않습니다 (다시 올리기가 너무 잦았을 때).
    answers_paused: Mutex<Option<Instant>>,
    /// 어댑터를 다시 올려야 합니다 (stop과 함께 켭니다).
    restart: AtomicBool,
    /// 순수 TCP ACK를 보내기 전에 기다리는 조용한 시간(µs, 0이면 곧바로 보냄).
    ack_quiet_us: i64,
    /// 처음 채널과 지금 주 채널 ([Radio::tune]으로 옮김).
    home: u8,
    primary: AtomicU8,
    /// [Config::six_ghz]로 오갈 수 있으면 그 주 채널 (아니면 0).
    six: AtomicU8,
    /// AWDL 상대마다 부드럽게 한 RSSI(0-100)와 마지막으로 들린 때: 가장 약한 것이 수신 이득의
    /// 한계를 정합니다.
    peers: Mutex<HashMap<[u8; 6], (f32, Instant)>>,
    /// 최근 우리에게 유니캐스트 데이터를 보낸 상대들: DIG가 신경 쓰는 링크.
    data_peers: Mutex<HashMap<[u8; 6], Instant>>,
    /// 청한 송신 보고: 번호 -> (A-MPDU인지, 때).
    reports: Mutex<HashMap<u8, (bool, Instant)>>,
    reports_logged: AtomicU64,
    /// Block Ack이 보여 주는 상대마다의 창.
    ba_view: Mutex<HashMap<[u8; 6], BaView>>,
    sw_bar: bool,
    /// 상대마다 마지막으로 들린 때 (우리에게 온 프레임이든 AWDL의 것이든): 그때 보낸 프레임은
    /// 닿습니다.
    heard: Mutex<HashMap<[u8; 6], Instant>>,
    /// 상대가 보내는 데이터의 신호(0-100), 마지막 때, 지난 watchdog 뒤 프레임 수: 수신 이득은
    /// 전송하는 상대에 맞아야 합니다.
    data_rssi: Mutex<HashMap<[u8; 6], (f32, Instant, u32)>>,
    presence: Mutex<Presence>,
    /// 지난 통계 줄 뒤 PHY가 받은 CRC 정상과 실패 MPDU (모든 송신자: OFDM, HT, VHT).
    crc: Mutex<[(u64, u64); 3]>,
    /// 데이터 프레임(페이로드 있음)이 마지막으로 온 때, 그리고 그 뒤 호스트의 TCP ACK가 돌아와
    /// 전파를 탄 시간(µs): 보내는 쪽 창이 기다리는 ACK 순환.
    last_data_ns: AtomicI64,
    ack_host_us: Mutex<Vec<u32>>,
    ack_air_us: Mutex<Vec<u32>>,
    /// 상대가 보내는 파일 내용만 본 이번 통계 구간 ([Bulk]).
    bulk: Mutex<Bulk>,
    /// 마지막으로 받은 프레임의 PPDU 카운터, 그리고 지금 PPDU에서 큰 데이터 프레임을 이미 셌는지:
    /// 묶음 크기를 PPDU 단위로 셉니다.
    prev_ppdu: AtomicU8,
    ppdu_bulk: AtomicBool,
    /// 무선 -> 호스트로 모으는 프레임들 (USB 전송 하나의 것, [UP_MAX]까지), 그리고 묶는지.
    up: Mutex<Vec<u8>>,
    up_batch: bool,
    /// 상대의 데이터 PPDU가 끝나거나 상대가 우리 프레임에 답하면 켜는 이벤트: tx_loop가 잡아 둔 ACK와
    /// 함께 잠들어 있을 때만 (ack_wanted).
    ack_event: wait::Event,
    ack_wanted: AtomicBool,
}

/// 1초 창 안에서 받은 유니캐스트 수와 그중 재전송, 그리고 (보낸 이, 순서 번호)마다 받은 횟수:
/// 응답하지 못하는 칩에서는 상대가 프레임마다 재전송 한도까지 (iPhone은 일고여덟 번) 거듭 보냅니다.
struct AnswerWindow {
    start: Instant,
    frames: u32,
    retries: u32,
    seen: HashMap<([u8; 6], u16), u8>,
}

impl AnswerWindow {
    fn new() -> AnswerWindow {
        AnswerWindow {
            start: Instant::now(),
            frames: 0,
            retries: 0,
            seen: HashMap::new(),
        }
    }
}

/// 데이터를 주고받는 상대가 우리 채널에 머무는 비율: AWDL 상대는 자기 Wi-Fi 네트워크의 채널도
/// 돌보므로 전송 중 프레임 사이의 틈은 모두 데이터가 멈춘 시간입니다.
#[derive(Default)]
struct Presence {
    last: Option<Instant>,
    /// 4 ms 넘게 비웠다가 마지막으로 돌아온 때와 비운 시간.
    back: Option<(Instant, Duration)>,
    /// 전송이 도는 동안 (200 ms 안의 데이터): 전체 시간과 4 ms 넘는 틈.
    active: Duration,
    away: Duration,
    gaps: u64,
    /// 길이별 틈: 4-12, 12-24, 24-48, 48-100, 100-200 ms.
    hist: [u32; 5],
    /// 지금 데이터 흐름이 시작한 때, 그리고 처음 1초의 시간과 틈.
    run_start: Option<Instant>,
    first_active: Duration,
    first_away: Duration,
}

#[derive(Default)]
struct PathStats {
    n: i64,
    pwr: [i64; 2],
    snr: [i64; 2],
    evm: [i64; 2],
}

/// 이보다 큰 데이터 프레임을 파일 내용으로 봅니다. 상대가 우리 데이터에 답하는 TCP ACK와 Null
/// 프레임은 작고 묶이지 않으며 20 MHz로도 와서, 누적 "rx rate" 줄을 흐립니다.
const BULK: usize = 1000;
/// 속도 부호의 수 ([rate_name]: VHT 4스트림, HE 2스트림까지).
const RATES: usize = RATE_CODES;

/// 우리에게 온 큰 데이터 프레임만 본 한 통계 구간: 상대가 어떤 속도로, 몇 개씩 묶어 보내는지, 그리고
/// 같은 스트림 수의 프레임이 우리 쪽에서 얼마나 깨지는지. 상대가 2스트림을 두고 1스트림을 고른다면
/// 그 까닭이 우리 수신(2스트림이 깨짐)인지, 확인 응답(재전송이 많음)인지를 가릅니다.
struct Bulk {
    frames: u64,
    bytes: u64,
    /// 재전송 비트가 켜진 프레임: 상대가 우리 확인을 못 받았다고 본 것.
    retries: u64,
    /// 큰 데이터 프레임이 하나라도 든 PPDU.
    ppdus: u64,
    /// 속도 코드마다 받은 바이트.
    bytes_at: [u64; RATES],
    /// PPDU의 대역폭 (PHY 상태는 PPDU의 첫 MPDU에만 있습니다): 20, 40, 80, 160 MHz.
    bw: [u64; 4],
    /// 속도 코드마다 CRC가 맞은 것과 깨진 HT·VHT MPDU. 깨진 프레임은 주소를 믿을 수 없어 모든
    /// 송신자를 셉니다 (전송 중에는 거의 모두 그 상대입니다).
    ok_at: [u64; RATES],
    bad_at: [u64; RATES],
    /// 우리에게 온 채널 측정 (VHT NDPA): 상대가 우리 쪽으로 빔포밍하려고 묻는 것.
    ndpa: u64,
}

impl Bulk {
    const EMPTY: Bulk = Bulk {
        frames: 0,
        bytes: 0,
        retries: 0,
        ppdus: 0,
        bytes_at: [0; RATES],
        bw: [0; 4],
        ok_at: [0; RATES],
        bad_at: [0; RATES],
        ndpa: 0,
    };

    /// 통계 한 줄: 받은 양, 스트림 수마다 몫과 가장 많이 쓴 속도와 깨진 비율, 대역폭, 묶음 크기,
    /// 재전송, 채널 측정.
    fn summary(&self) -> String {
        let pct = |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
        let mut per_stream = Vec::new();
        for nss in 1..=2u8 {
            let codes = || (0..RATES as u8).filter(move |&c| rate_streams(c) == Some(nss));
            let bytes: u64 = codes().map(|c| self.bytes_at[c as usize]).sum();
            let (ok, bad) = codes().fold((0, 0), |(o, b), c| (o + self.ok_at[c as usize], b + self.bad_at[c as usize]));
            let top = codes()
                .filter(|&c| self.bytes_at[c as usize] > 0)
                .max_by_key(|&c| self.bytes_at[c as usize])
                .map(rate_name)
                .unwrap_or_else(|| "-".into());
            let lost = if ok + bad > 0 {
                format!("{:.0}%", pct(bad, ok + bad))
            } else {
                "-".into()
            };
            per_stream.push(format!("{nss}SS {:.0}% (mostly {top}, CRC lost {lost})", pct(bytes, self.bytes)));
        }
        format!(
            "bulk to us: {} frames {:.1} MB | {} | PPDU bw 20/40/80/160 {}/{}/{}/{} | {:.1} MPDU per PPDU | retry {:.0}% | NDPA {}",
            self.frames,
            self.bytes as f64 / 1e6,
            per_stream.join(" | "),
            self.bw[0],
            self.bw[1],
            self.bw[2],
            self.bw[3],
            self.frames as f64 / self.ppdus.max(1) as f64,
            pct(self.retries, self.frames),
            self.ndpa
        )
    }
}

impl Relay {
    /// 아무것도 오가지 않은 중계기. 설정은 [run]이 채웁니다.
    fn idle(ours: [u8; 6], sock: UdpSocket, channel: u8) -> Relay {
        Relay {
            ours,
            sock,
            peer: Mutex::new(None),
            last_rssi: AtomicI64::new(-128),
            last_rx_ns: AtomicI64::new(0),
            data_end_ns: AtomicI64::new(0),
            answered_ns: AtomicI64::new(0),
            dropped: AtomicI64::new(-1),
            stats: Stats::default(),
            tx_ba: false,
            ack_vo: false,
            rate_steps: rate_steps((50.0, Vht::new(2, 5)), Vht::new(2, 7), |_| 0.0),
            rate_step: Mutex::new(HashMap::new()),
            ba: Mutex::new(BaTable::default()),
            reorder_ms: 80,
            ro: Mutex::new(HashMap::new()),
            bfee: false,
            bfer_want: Mutex::new(None),
            bfer_dirty: AtomicBool::new(false),
            rate_hist: Mutex::new(HashMap::new()),
            bw_hist: Default::default(),
            path: Mutex::new(PathStats::default()),
            last_ppdu: Mutex::new(-1),
            ndpa_logged: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            peers: Mutex::new(HashMap::new()),
            data_peers: Mutex::new(HashMap::new()),
            reports: Mutex::new(HashMap::new()),
            reports_logged: AtomicU64::new(0),
            ba_view: Mutex::new(HashMap::new()),
            sw_bar: true,
            heard: Mutex::new(HashMap::new()),
            data_rssi: Mutex::new(HashMap::new()),
            presence: Mutex::new(Presence::default()),
            crc: Mutex::new(Default::default()),
            last_data_ns: AtomicI64::new(0),
            ack_host_us: Mutex::new(Vec::new()),
            ack_air_us: Mutex::new(Vec::new()),
            bulk: Mutex::new(Bulk::EMPTY),
            prev_ppdu: AtomicU8::new(0),
            ppdu_bulk: AtomicBool::new(false),
            answers: Mutex::new(AnswerWindow::new()),
            check_answers: false,
            answers_paused: Mutex::new(None),
            restart: AtomicBool::new(false),
            ack_quiet_us: 0,
            home: channel,
            primary: AtomicU8::new(channel),
            six: AtomicU8::new(0),
            up: Mutex::new(Vec::with_capacity(UP_MAX)),
            up_batch: true,
            ack_event: wait::Event::new(),
            ack_wanted: AtomicBool::new(false),
        }
    }

    /// 약한 상대일수록 더 느린 속도: 설정한 속도는 팔 길이 거리에서 잰 것이고, 하드웨어는 재전송 때
    /// 속도를 낮추지 않습니다 (DISDATAFB). v보다 빠르지 않습니다.
    fn rate_for(&self, dst: &[u8], v: Vht) -> Vht {
        let Some(rssi) = self.peers.lock().unwrap().get(dst).map(|(r, _)| *r) else {
            return v;
        };
        // 신호가 그 아래인 단계 가운데 가장 느린 것 (v보다 느리면). 단계 0은 v 자체.
        let (step, rate) = self
            .rate_steps
            .iter()
            .enumerate()
            .filter(|(_, (below, r))| rssi < *below && r.speed() < v.speed())
            .min_by_key(|(_, (_, r))| r.speed())
            .map_or((0, v), |(i, (_, r))| (i + 1, *r));
        let Ok(peer) = <[u8; 6]>::try_from(dst) else { return rate };
        if self.step_changed(peer, v, step) {
            log!("{} heard at RSSI {rssi:.0}: data at {}", mac_str(dst), rate.name());
        }
        rate
    }

    /// v로 보내려던 것의 단계가 그 상대에게 지난번과 다른지. 데이터와 ACK는 v가 달라 따로 봅니다: 함께
    /// 보면 약한 상대와 주고받는 동안 둘이 번갈아 바뀐 것으로 보여 프레임마다 로그 한 줄이 남았습니다.
    fn step_changed(&self, peer: [u8; 6], v: Vht, step: usize) -> bool {
        let before = self.rate_step.lock().unwrap().insert((peer, (v.nss, v.mcs)), step);
        before.unwrap_or(0) != step
    }

    fn add_crc(&self, c: &wirdrop_radio::rtl8822b::phy::PhyCounters) {
        let mut t = self.crc.lock().unwrap();
        for (i, (ok, bad)) in [c.ofdm, c.ht, c.vht].into_iter().enumerate() {
            t[i].0 += ok as u64;
            t[i].1 += bad as u64;
        }
    }

    fn send_up(&self, d: &[u8]) {
        if !self.up_batch {
            if let Some(to) = *self.peer.lock().unwrap()
                && self.sock.send_to(d, to).is_ok()
            {
                self.stats.rx_fwd.fetch_add(1, Relaxed);
            }
            return;
        }
        let mut up = self.up.lock().unwrap();
        if up.len() + d.len() > UP_MAX {
            self.send_batch(&mut up);
        }
        up.extend_from_slice(d);
        self.stats.rx_fwd.fetch_add(1, Relaxed);
    }

    /// 모아 둔 프레임들을 호스트로 (USB 전송 하나를 다 읽었을 때, 재정렬 버퍼가 풀어 준 뒤).
    fn flush_up(&self) {
        if self.up_batch {
            self.send_batch(&mut self.up.lock().unwrap());
        }
    }

    fn send_batch(&self, up: &mut Vec<u8>) {
        if !up.is_empty() {
            if let Some(to) = *self.peer.lock().unwrap() {
                let _ = self.sock.send_to(up, to);
            }
            up.clear();
        }
    }

    fn on_ba_action(&self, f: &[u8]) {
        if f[25] == 1 && f.len() >= 33 {
            let status = u16::from_le_bytes([f[27], f[28]]);
            let params = u16::from_le_bytes([f[29], f[30]]);
            if (params >> 2) & 0x0f != 0 {
                return;
            }
            let mut t = self.ba.lock().unwrap();
            let Some(p) = t.known(&f[10..16]) else { return };
            p.up = status == 0;
            p.amsdu = params & 1 != 0;
            p.window = (params >> 6) & 0x3ff;
            if p.up {
                self.stats.ba_open.fetch_add(1, Relaxed);
            }
            log!(
                "Block Ack to {} {} (status {status}, window {}, A-MSDU {})",
                mac_str(&f[10..16]),
                if p.up { "open" } else { "refused" },
                p.window,
                if p.amsdu { "yes" } else { "no" }
            );
        } else if f[25] == 2 && f.len() >= 28 {
            let params = u16::from_le_bytes([f[26], f[27]]);
            // Initiator가 켜져 있습니다: 상대가 끝내는 것은 우리 세션이 아니라 자기 세션(우리 수신
            // 쪽)입니다.
            if (params >> 12) != 0 || params & 0x0800 != 0 {
                return;
            }
            let mut t = self.ba.lock().unwrap();
            let Some(p) = t.known(&f[10..16]) else { return };
            if p.up {
                self.stats.ba_closed.fetch_add(1, Relaxed);
            }
            p.up = false;
            log!("Block Ack to {} closed by the peer", mac_str(&f[10..16]));
        }
    }

    /// 이 상대와 Block Ack 합의가 열려 있고 그 안에서 A-MSDU를 받는지.
    fn amsdu_ok(&self, dst: &[u8]) -> bool {
        let mut t = self.ba.lock().unwrap();
        let p = t.peer(dst);
        p.up && p.amsdu
    }

    /// 무선으로 가는 프레임에 번호를 매기고 A-MPDU에 실어도 되는지 말합니다.
    fn prepare_tx(&self, f: &mut [u8]) -> bool {
        let n = f.len();
        if n >= 33 && f[0] == 0xd0 && f[24] == 3 && f[25] == 1 {
            // 상대의 Block Ack 요청에 우리가 내는 답: 상대가 한 번에 보낼 수 있는 양을 정합니다.
            let params = u16::from_le_bytes([f[29], f[30]]);
            log!(
                "Block Ack answered to {}: status {}, window {}, A-MSDU {}",
                mac_str(&f[4..10]),
                u16::from_le_bytes([f[27], f[28]]),
                (params >> 6) & 0x3ff,
                if params & 1 != 0 { "yes" } else { "no" }
            );
        }
        if !self.tx_ba || n < 24 || f[4] & 1 != 0 {
            return false;
        }
        if f[0] == 0xd0 && n >= 33 && f[24] == 3 && f[25] == 0 {
            // 우리 ADDBA 요청: 새 요청은 합의를 바꿉니다
            let mut t = self.ba.lock().unwrap();
            let p = t.peer(&f[4..10]);
            p.up = false;
            let ssc = p.next_sn << 4;
            f[31..33].copy_from_slice(&ssc.to_le_bytes());
            return false;
        }
        if f[0] != 0x88 || n < 26 || f[24] & 0x0f != 0 {
            return false;
        }
        let mut t = self.ba.lock().unwrap();
        let p = t.peer(&f[4..10]);
        let sn = p.next_sn;
        f[22..24].copy_from_slice(&(sn << 4).to_le_bytes());
        p.next_sn = (p.next_sn + 1) & 0x0fff;
        let normal_ack = (f[24] >> 5) & 3 == 0;
        let amsdu = f[24] & 0x80 != 0;
        let agg = p.up && normal_ack && (!amsdu || p.amsdu);
        if agg {
            p.last_agg_sn = sn;
            p.last_agg_at = Some(Instant::now());
        }
        agg
    }

    // ---- 재정렬 버퍼

    fn ro_emit(&self, r: &mut Reorder, i: usize) {
        let d = std::mem::take(&mut r.slot[i].d);
        self.send_up(&d);
        r.slot[i].used = false;
        r.stored -= 1;
    }

    fn ro_release(&self, r: &mut Reorder) {
        while r.slot[r.head as usize % WIN].used {
            let h = r.head;
            r.rel_mark(h);
            self.ro_emit(r, h as usize % WIN);
            r.head = (r.head + 1) & 0xfff;
        }
    }

    /// r.head번 프레임이 끝내 오지 않아 건너뜁니다. 칩이 Block Ack을 보내고 버렸거나 상대가 다시 보내지
    /// 않은 것이고, 상대의 TCP는 그때마다 속도를 줄입니다. 상대가 채널을 비웠다 온 때와 겹치는지 봅니다.
    fn missed(&self, r: &Reorder) {
        self.stats.ro_skip.fetch_add(1, Relaxed);
        if self.stats.missed_logged.fetch_add(1, Relaxed) >= 20 {
            return;
        }
        let Some(next) = (1..WIN).map(|i| &r.slot[(r.head as usize + i) % WIN]).find(|h| h.used) else {
            return;
        };
        let back = self.presence.lock().unwrap().back;
        log!(
            "frame {} never came: passed over {:.1} ms after the next one, {}",
            r.head,
            next.t.elapsed().as_secs_f64() * 1e3,
            match back {
                Some((at, gap)) => format!(
                    "which came {:+.1} ms from the peer's return after {:.1} ms away",
                    if next.t >= at {
                        (next.t - at).as_secs_f64() * 1e3
                    } else {
                        -(at - next.t).as_secs_f64() * 1e3
                    },
                    gap.as_secs_f64() * 1e3
                ),
                None => "the peer hadn't been away".into(),
            }
        );
    }

    fn ro_advance(&self, r: &mut Reorder, to: u16) {
        while r.head != to {
            let i = r.head as usize % WIN;
            if r.slot[i].used {
                let h = r.head;
                r.rel_mark(h);
                self.ro_emit(r, i);
            } else {
                self.missed(r);
            }
            r.head = (r.head + 1) & 0xfff;
        }
    }

    /// key의 재정렬 버퍼, 처음이면 sn부터. 넘치면 가장 오래 조용한 것을 버립니다 (붙잡아 둔 것이 있어도
    /// [Relay::ro_tick]의 시한을 한참 넘긴 것입니다).
    fn ro_entry(map: &mut HashMap<u64, Reorder>, key: u64, sn: u16, now: Instant) -> &mut Reorder {
        if map.len() >= RO_MAX
            && !map.contains_key(&key)
            && let Some(oldest) = map.iter().min_by_key(|(_, r)| r.last).map(|(k, _)| *k)
        {
            map.remove(&oldest);
        }
        map.entry(key).or_insert_with(|| Reorder::new(sn, now))
    }

    /// 상대가 새 Block Ack 세션을 청했습니다: 앞의 것을 올리고 그 시작 번호부터 셉니다. 안 그러면 옛
    /// 세션의 번호와 비교해 새 프레임을 중복으로 버리거나 구멍으로 보고 기다립니다.
    fn ro_session(&self, ta: &[u8], tid: u8, ssn: u16, now: Instant) {
        let mut map = self.ro.lock().unwrap();
        let r = Self::ro_entry(&mut map, ro_key(ta, tid), ssn, now);
        // 요청이 재전송으로 한 번 더 온 것이면 세션은 이미 나아가고 있습니다.
        let ahead = r.head.wrapping_sub(ssn) & 0xfff;
        if ahead > 0 && (ahead as usize) < WIN && now - r.last < Duration::from_millis(100) {
            return;
        }
        if r.stored > 0 {
            let to = (r.head + WIN as u16) & 0xfff;
            self.ro_advance(r, to);
        }
        r.restart(ssn);
        r.last = now;
    }

    fn ro_input(&self, dg: &[u8], ta: &[u8], tid: u8, sn: u16, now: Instant) {
        let mut map = self.ro.lock().unwrap();
        let r = Self::ro_entry(&mut map, ro_key(ta, tid), sn, now);
        if r.stored == 0 && now - r.last > Duration::from_secs(1) {
            r.restart(sn);
        }
        r.last = now;
        let d = sn.wrapping_sub(r.head) & 0xfff;
        if d >= 2048 {
            // 창 뒤
            if r.rel_test(sn) {
                self.stats.ro_dup.fetch_add(1, Relaxed);
                return;
            }
            self.stats.ro_old.fetch_add(1, Relaxed);
            self.send_up(dg);
            r.old_run += 1;
            if r.old_run < WIN {
                return;
            }
            let to = (r.head + WIN as u16) & 0xfff;
            self.ro_advance(r, to); // 상대가 번호를 다시 시작했습니다: 다시 맞춤
            // 이 프레임은 방금 올렸습니다.
            r.restart((sn + 1) & 0xfff);
            r.rel_mark(sn);
            return;
        }
        r.old_run = 0;
        let i = sn as usize % WIN;
        if d == 0 && !r.slot[i].used {
            r.rel_mark(sn);
            self.send_up(dg);
            r.head = (r.head + 1) & 0xfff;
            self.ro_release(r);
            return;
        }
        if d as usize >= WIN {
            let to = sn.wrapping_sub(WIN as u16 - 1) & 0xfff;
            self.ro_advance(r, to);
        }
        if r.slot[i].used {
            self.stats.ro_dup.fetch_add(1, Relaxed);
            return;
        }
        r.slot[i] = Held {
            d: dg.to_vec(),
            t: now,
            used: true,
        };
        r.stored += 1;
        if sn != r.head {
            self.stats.ro_held.fetch_add(1, Relaxed);
        }
        self.ro_release(r);
    }

    fn ro_bar(&self, ta: &[u8], tid: u8, ssn: u16) {
        let mut map = self.ro.lock().unwrap();
        let Some(r) = map.get_mut(&ro_key(ta, tid)) else { return };
        if ssn.wrapping_sub(r.head) & 0xfff >= 2048 {
            return;
        }
        self.stats.ro_bar.fetch_add(1, Relaxed);
        self.ro_advance(r, ssn);
        self.ro_release(r);
    }

    fn ro_tick(&self, now: Instant) {
        let limit = Duration::from_millis(self.reorder_ms);
        let mut map = self.ro.lock().unwrap();
        for r in map.values_mut() {
            while r.stored > 0 {
                let oldest = r.slot.iter().filter(|h| h.used).map(|h| h.t).min().unwrap_or(now);
                if now - oldest < limit {
                    break;
                }
                let i = r.head as usize % WIN;
                if r.slot[i].used {
                    let h = r.head;
                    r.rel_mark(h);
                    self.ro_emit(r, i);
                } else {
                    self.missed(r);
                }
                r.head = (r.head + 1) & 0xfff;
                self.ro_release(r);
            }
        }
    }

    /// 조용해진 상대들의 기록을 지웁니다 (watchdog). 지나가는 기기와 지어낸 주소마다 남기면 켜 둔 동안
    /// 끝없이 쌓이고, ro_tick은 그 모두를 돌 때마다 훑습니다.
    fn forget_quiet(&self, now: Instant) {
        const QUIET: Duration = Duration::from_secs(10);
        self.data_peers.lock().unwrap().retain(|_, t| now.saturating_duration_since(*t) < QUIET);
        self.heard.lock().unwrap().retain(|_, t| now.saturating_duration_since(*t) < QUIET);
        self.ba_view.lock().unwrap().retain(|_, v| now.saturating_duration_since(v.last) < QUIET);
        self.ro
            .lock()
            .unwrap()
            .retain(|_, r| r.stored > 0 || now.saturating_duration_since(r.last) < QUIET);
        let peers = self.peers.lock().unwrap();
        self.rate_step.lock().unwrap().retain(|(mac, _), _| peers.contains_key(mac));
    }

    /// 지금 6 GHz에 있는지.
    fn on_six(&self) -> bool {
        let six = self.six.load(Relaxed);
        six != 0 && self.primary.load(Relaxed) == six
    }

    // ---- 받기

    /// p로 끝난 PPDU가 우리에게 파일 내용을 실어 왔는지. 상대가 우리 ACK 프레임에 답한 802.11 ACK도 PPDU
    /// 하나라, 그 끝마다 다음 TCP ACK를 내보내면 답이 답을 부릅니다.
    fn ends_data(&self, p: &RxFrame) -> bool {
        let f = p.data;
        if f.len() >= BULK {
            f[0] & 0x0c == 0x08 && f[4..10] == self.ours
        } else {
            self.prev_ppdu.load(Relaxed) == p.ppdu_cnt && self.ppdu_bulk.load(Relaxed)
        }
    }

    /// 잡아 둔 ACK와 함께 잠든 tx_loop를 깨웁니다. 앞서 시각을 SeqCst로 적어 두어야 놓치지 않습니다.
    fn wake_ack(&self) {
        if self.ack_wanted.load(SeqCst) {
            self.ack_event.set();
        }
    }

    fn on_rx(&self, p: &RxFrame) {
        let s = &self.stats;
        if p.ampdu_end {
            s.ppdu_ends.fetch_add(1, Relaxed);
            if self.ends_data(p) {
                // 잡아 둔 TCP ACK를 내보낼 때 (tx_loop).
                s.data_ends.fetch_add(1, Relaxed);
                self.data_end_ns.store(now_ns(), SeqCst);
                self.wake_ack();
            }
            if let Some(v) = p.dropped {
                let last = self.dropped.swap(i64::from(v), Relaxed);
                if last >= 0 {
                    s.chip_drops.fetch_add(u64::from(v.wrapping_sub(last as u16)), Relaxed);
                }
            }
        }
        if p.data.is_empty() {
            // 끝만 알리는 표시.
            return;
        }
        s.rx_all.fetch_add(1, Relaxed);
        self.last_rx_ns.store(now_ns(), Relaxed);
        if self.prev_ppdu.swap(p.ppdu_cnt, Relaxed) != p.ppdu_cnt {
            self.ppdu_bulk.store(false, Relaxed);
        }
        let ht = rate_streams(p.rate).is_some();
        if p.crc_err || p.icv_err {
            s.rx_bad.fetch_add(1, Relaxed);
            if p.crc_err && ht {
                self.bulk.lock().unwrap().bad_at[p.rate as usize] += 1;
            }
            return;
        }
        if ht {
            self.bulk.lock().unwrap().ok_at[p.rate as usize] += 1;
        }
        if let Some(phy) = p.phy {
            self.last_rssi.store(phy.power[0] as i64, Relaxed);
        }
        let f = p.data;
        let len = f.len();
        if len == 10 && f[0] == 0xd4 && f[4..10] == self.ours {
            s.ack_answers.fetch_add(1, Relaxed);
            self.answered_ns.store(now_ns(), SeqCst);
            self.wake_ack();
            return;
        }
        // 보낸 이가 있는 제어 프레임은 RTS가 16, Block Ack Request가 20바이트입니다.
        if !(16..=9000).contains(&len) {
            return;
        }
        let ty = (f[0] >> 2) & 3;
        if ty != 1 && len < 24 {
            return;
        }
        let to_us = f[4..10] == self.ours;
        // 제어 프레임에는 BSSID가 없습니다.
        let awdl = ty != 1 && f[16..22] == AWDL_BSSID;
        if to_us && ty != 1 && f[10] & 1 == 0 && self.check_answers {
            self.check_answered(f);
        }
        if to_us || awdl {
            let mut ta = [0u8; 6];
            ta.copy_from_slice(&f[10..16]);
            let now = Instant::now();
            self.heard.lock().unwrap().insert(ta, now);
            // 데이터를 보내는 상대의 존재: 데이터가 흐르는 동안 프레임 사이의 틈.
            if self
                .data_peers
                .lock()
                .unwrap()
                .get(&ta)
                .is_some_and(|t| now - *t < Duration::from_millis(200))
            {
                let mut p = self.presence.lock().unwrap();
                if let Some(last) = p.last {
                    let gap = now - last;
                    if gap < Duration::from_millis(200) {
                        let first = p.run_start.is_some_and(|s| now - s <= Duration::from_secs(1));
                        p.active += gap;
                        if first {
                            p.first_active += gap;
                        }
                        if gap > Duration::from_millis(4) {
                            p.away += gap;
                            p.back = Some((now, gap));
                            p.gaps += 1;
                            if first {
                                p.first_away += gap;
                            }
                            let ms = gap.as_millis();
                            let b = [12, 24, 48, 100].iter().position(|&e| ms < e).unwrap_or(4);
                            p.hist[b] += 1;
                        }
                    } else {
                        p.run_start = Some(now);
                    }
                } else {
                    p.run_start = Some(now);
                }
                p.last = Some(now);
            }
        }
        if ty != 1
            && let Some(phy) = p.phy
            && (to_us || awdl)
        {
            // rtw88은 스테이션마다 ewma(rssi, 10, 16)를 둡니다.
            let rssi = rssi_of(&phy.power) as f32;
            let mut ta = [0u8; 6];
            ta.copy_from_slice(&f[10..16]);
            let mut peers = self.peers.lock().unwrap();
            let e = peers.entry(ta).or_insert((rssi, Instant::now()));
            e.0 += (rssi - e.0) / 16.0;
            e.1 = Instant::now();
        }
        if ty == 1 {
            // 우리에게 온 압축 Block Ack: 상대의 수신 창.
            if to_us && f[0] == 0x94 && len >= 28 && u16::from_le_bytes([f[16], f[17]]) & 0x0004 != 0 {
                let ssn = u16::from_le_bytes([f[18], f[19]]) >> 4;
                let bitmap = u64::from_le_bytes(f[20..28].try_into().unwrap());
                s.ba_rx.fetch_add(1, Relaxed);
                // 빠진 것 뒤에 받은 프레임: 상대가 기다리는 구멍.
                if bitmap.checked_shr(bitmap.trailing_ones()).unwrap_or(0) != 0 {
                    s.ba_rx_holes.fetch_add(1, Relaxed);
                }
                let mut ta = [0u8; 6];
                ta.copy_from_slice(&f[10..16]);
                let now = Instant::now();
                let mut views = self.ba_view.lock().unwrap();
                let v = views.entry(ta).or_insert(BaView {
                    ssn,
                    bitmap,
                    moved: now,
                    last: now,
                    bar_at: None,
                });
                if v.ssn != ssn {
                    v.moved = now;
                    v.bar_at = None;
                }
                v.ssn = ssn;
                v.bitmap = bitmap;
                v.last = now;
            }
            // 제어 프레임은 전파에 남고, 우리에게 온 Block Ack Request는 창을 옮깁니다
            if self.reorder_ms > 0 && to_us && f[0] == 0x84 && len >= 20 {
                self.ro_bar(&f[10..16], f[17] >> 4, u16::from_le_bytes([f[18], f[19]]) >> 4);
            }
            if f[0] == 0x54 && len >= 19 {
                // VHT NDPA: 채널을 측정하는 상대
                if to_us {
                    s.ndpa_to_us.fetch_add(1, Relaxed);
                    self.bulk.lock().unwrap().ndpa += 1;
                    if self.ndpa_logged.fetch_add(1, Relaxed) < 3 {
                        let info = u16::from_le_bytes([f[17], f[18]]);
                        log!(
                            "NDPA from {}: AID {}, {} feedback, Nc {}",
                            mac_str(&f[10..16]),
                            info & 0xfff,
                            if (info >> 12) & 1 != 0 { "MU" } else { "SU" },
                            (info >> 13) + 1
                        );
                    }
                } else {
                    s.ndpa_other.fetch_add(1, Relaxed);
                }
            }
            return;
        }
        if !to_us && !awdl {
            return;
        }
        if self.tx_ba && to_us && f[0] == 0xd0 && len >= 26 && f[24] == 3 {
            self.on_ba_action(f);
        }
        if to_us && f[0] == 0xd0 && len >= 33 && f[24] == 3 && f[25] == 0 {
            // 상대의 Block Ack 요청: 상대가 원하는 창.
            let params = u16::from_le_bytes([f[27], f[28]]);
            log!(
                "Block Ack asked by {}: TID {}, window {}, A-MSDU {}",
                mac_str(&f[10..16]),
                (params >> 2) & 0x0f,
                (params >> 6) & 0x3ff,
                if params & 1 != 0 { "yes" } else { "no" }
            );
            if self.reorder_ms > 0 {
                let ssn = u16::from_le_bytes([f[31], f[32]]) >> 4;
                self.ro_session(&f[10..16], ((params >> 2) & 0x0f) as u8, ssn, Instant::now());
            }
        }
        if to_us && ty == 2 {
            s.rx_to_us.fetch_add(1, Relaxed);
            s.rx_to_us_bytes.fetch_add(len as u64, Relaxed);
            if self.primary.load(Relaxed) != self.home {
                s.rx_to_us_moved.fetch_add(1, Relaxed);
            }
            if len > 200 {
                self.last_data_ns.store(now_ns(), Relaxed);
            }
            if len >= BULK {
                let mut b = self.bulk.lock().unwrap();
                b.frames += 1;
                b.bytes += len as u64;
                if f[1] & 0x08 != 0 {
                    b.retries += 1;
                }
                if !self.ppdu_bulk.swap(true, Relaxed) {
                    b.ppdus += 1;
                }
                if let Some(at) = b.bytes_at.get_mut(p.rate as usize) {
                    *at += len as u64;
                }
                if let Some(phy) = p.phy {
                    b.bw[(phy.bw as usize).min(3)] += 1;
                }
            }
            let mut ta = [0u8; 6];
            ta.copy_from_slice(&f[10..16]);
            self.data_peers.lock().unwrap().insert(ta, Instant::now());
            if let Some(phy) = p.phy {
                let rssi = rssi_of(&phy.power) as f32;
                let mut m = self.data_rssi.lock().unwrap();
                let e = m.entry(ta).or_insert((rssi, Instant::now(), 0));
                e.0 += (rssi - e.0) / 16.0;
                e.1 = Instant::now();
                e.2 += 1;
            }
            if f[1] & 0x08 != 0 {
                s.rx_retry.fetch_add(1, Relaxed);
            }
            *self.rate_hist.lock().unwrap().entry(p.rate).or_insert(0) += 1;
            if self.bfee && f[0] == 0x88 {
                let mut want = self.bfer_want.lock().unwrap();
                if want.map(|m| m[..] != f[10..16]).unwrap_or(true) {
                    let mut m = [0u8; 6];
                    m.copy_from_slice(&f[10..16]);
                    *want = Some(m);
                    self.bfer_dirty.store(true, Relaxed);
                }
            }
            if let Some(phy) = p.phy {
                self.bw_hist[(phy.bw as usize).min(3)].fetch_add(1, Relaxed);
                let mut ps = self.path.lock().unwrap();
                ps.n += 1;
                for i in 0..2 {
                    ps.pwr[i] += phy.power[i] as i64;
                    ps.snr[i] += phy.snr[i] as i64;
                    ps.evm[i] += phy.evm[i] as i64;
                }
            }
            s.ppdu_frames.fetch_add(1, Relaxed);
            let mut last = self.last_ppdu.lock().unwrap();
            if p.ppdu_cnt as i32 != *last {
                *last = p.ppdu_cnt as i32;
                s.ppdu_count.fetch_add(1, Relaxed);
            } else {
                s.rx_aggr.fetch_add(1, Relaxed);
            }
        }
        if self.peer.lock().unwrap().is_none() {
            return;
        }
        let mut out = Vec::with_capacity(len + 4);
        out.push(1);
        out.push(self.last_rssi.load(Relaxed) as i8 as u8);
        out.extend_from_slice(&(len as u16).to_le_bytes());
        out.extend_from_slice(f);
        // 우리에게 온 유니캐스트 QoS 데이터 (서브타입 8만), No Ack이 아닌 모든 ACK 정책은 재정렬
        // 버퍼를 거칩니다.
        if self.reorder_ms > 0 && to_us && f[0] == 0x88 && len >= 26 && (f[24] >> 5) & 3 != 1 {
            self.ro_input(&out, &f[10..16], f[24] & 0x0f, u16::from_le_bytes([f[22], f[23]]) >> 4, Instant::now());
        } else {
            self.send_up(&out);
        }
    }

    /// 우리에게 온 유니캐스트 프레임 하나: 1초 창 안에서 서로 다른 프레임 셋 이상이 저마다 다섯 번
    /// 넘게 오고 온 것의 절반이 재전송이면 상대가 우리 응답을 받지 못하는 것으로 봅니다. 재전송 비율만으로는 보지 않습니다:
    /// 전송 끝 무렵에는 Block Ack이 빠뜨린 MPDU의 재전송(한두 번이면 닿음)이 남은 프레임의 대부분이
    /// 될 수 있습니다. 다시 올린 직후에는 상대가 그동안 쌓인 프레임을 재전송으로 보내므로 잠시 보지
    /// 않고 (run의 다시 올리기), 먼 상대는 약한 신호 탓에 우리 ACK을 놓치므로 신호가 약한 상대(RSSI 40
    /// 아래)는 보지 않습니다.
    fn check_answered(&self, f: &[u8]) {
        if self.answers_paused.lock().unwrap().is_some_and(|t| Instant::now() < t) {
            return;
        }
        let mut ta = [0u8; 6];
        ta.copy_from_slice(&f[10..16]);
        if self.peers.lock().unwrap().get(&ta).is_none_or(|(rssi, _)| *rssi < 40.0) {
            return;
        }
        let seq = u16::from_le_bytes([f[22], f[23]]) >> 4;
        let mut a = self.answers.lock().unwrap();
        if a.start.elapsed() >= Duration::from_secs(1) {
            *a = AnswerWindow::new();
        }
        a.frames += 1;
        if f[1] & 0x08 != 0 {
            a.retries += 1;
        }
        let (frames, retries) = (a.frames, a.retries);
        let n = a.seen.entry((ta, seq)).or_default();
        *n = n.saturating_add(1);
        let repeated = if *n == 5 {
            a.seen.iter().filter(|((t, _), c)| *t == ta && **c >= 5).count()
        } else {
            0
        };
        // 응답하지 못하는 칩에서는 온 것이 거의 다 재전송입니다. 따라가는 폰이 다른 채널로 넘어가는 순간에
        // 걸린 몇 프레임도 다섯 번씩 오지만, 그때는 나머지가 한 번에 닿습니다: 1.26 GB를 보내던 중 500개
        // 가운데 30개만 재전송인데도 어댑터를 다시 올려 1초를 잃었습니다.
        if repeated >= 3 && retries * 2 >= frames {
            *a = AnswerWindow::new();
            log!(
                "the adapter isn't answering: {retries} of {frames} frames came again ({repeated} of them 5 times or more), last from {}; bringing it up again",
                mac_str(&ta)
            );
            self.restart.store(true, Relaxed);
            self.stop.store(true, Relaxed);
        }
    }

    fn print_stats(&self, radio: &Radio) {
        let s = &self.stats;
        let g = |a: &AtomicU64| a.load(Relaxed);
        log!(
            "rx {} bad {} fwd {} | data_to_us {} retry {} aggr {} | tx {} fail {} vht {} | rssi {}",
            g(&s.rx_all),
            g(&s.rx_bad),
            g(&s.rx_fwd),
            g(&s.rx_to_us),
            g(&s.rx_retry),
            g(&s.rx_aggr),
            g(&s.tx),
            g(&s.tx_fail),
            g(&s.tx_vht),
            self.last_rssi.load(Relaxed)
        );
        let moves = g(&s.moves);
        if let Some(avg) = g(&s.move_us).checked_div(moves) {
            log!(
                "primary channel moves {moves} (avg {avg} us, max {} us, failed {})",
                g(&s.move_max_us),
                g(&s.move_fail)
            );
        }
        let hops = g(&s.hops);
        if let Some(avg) = g(&s.hop_us).checked_div(hops) {
            log!("hops to and from the other 80 MHz {hops} (avg {avg} us, max {} us)", g(&s.hop_max_us));
        }
        if moves + hops > 0 {
            log!("data to us off channel {} {}", self.home, g(&s.rx_to_us_moved));
        }
        if self.reorder_ms > 0 {
            log!(
                "reorder held {} dup {} old {} skip {} bar {} | dropped in the chip {}",
                g(&s.ro_held),
                g(&s.ro_dup),
                g(&s.ro_old),
                g(&s.ro_skip),
                g(&s.ro_bar),
                g(&s.chip_drops)
            );
            s.missed_logged.store(0, Relaxed);
        }
        log!(
            "ack paced {} merged {} answered {} given up {} | PPDU ends {} of data {} | host frames merged into {} A-MSDUs of {} MSDUs",
            g(&s.ack_paced),
            g(&s.ack_merged),
            g(&s.ack_answers),
            g(&s.ack_unanswered),
            g(&s.ppdu_ends),
            g(&s.data_ends),
            g(&s.tx_amsdu),
            g(&s.tx_amsdu_msdus)
        );
        {
            let pct = |v: &mut Vec<u32>| -> Option<(u32, u32, u32)> {
                if v.len() < 20 {
                    v.clear();
                    return None;
                }
                v.sort_unstable();
                let at = |q: usize| v[(v.len() - 1) * q / 100];
                let r = (at(50), at(90), at(99));
                v.clear();
                Some(r)
            };
            let host = pct(&mut self.ack_host_us.lock().unwrap());
            let air = pct(&mut self.ack_air_us.lock().unwrap());
            if let (Some(h), Some(a)) = (host, air) {
                log!(
                    "TCP ACK after the data it acknowledges: back from the host p50 {} p90 {} p99 {} us | on the air p50 {} p90 {} p99 {} us",
                    h.0,
                    h.1,
                    h.2,
                    a.0,
                    a.1,
                    a.2
                );
            }
        }
        {
            let mut p = self.presence.lock().unwrap();
            if p.active > Duration::from_millis(500) {
                log!(
                    "data peer on our channel {:.0}% of {:.1} s of transfer ({} gaps over 4 ms, {:.0} ms away)",
                    100.0 * (1.0 - p.away.as_secs_f64() / p.active.as_secs_f64()),
                    p.active.as_secs_f64(),
                    p.gaps,
                    p.away.as_secs_f64() * 1000.0
                );
                let h = p.hist;
                let first = if p.first_active > Duration::from_millis(200) {
                    format!(
                        "{:.0}% of the first {:.1} s",
                        100.0 * (1.0 - p.first_away.as_secs_f64() / p.first_active.as_secs_f64()),
                        p.first_active.as_secs_f64()
                    )
                } else {
                    "-".into()
                };
                log!(
                    "gaps 4-12/12-24/24-48/48-100/100-200 ms: {}/{}/{}/{}/{} | on our channel in each run's first second: {first}",
                    h[0],
                    h[1],
                    h[2],
                    h[3],
                    h[4]
                );
            }
            let (last, run_start) = (p.last, p.run_start);
            *p = Presence {
                last,
                run_start,
                ..Presence::default()
            };
        }
        {
            let mut rp = self.reports.lock().unwrap();
            let before = rp.len();
            rp.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(2));
            s.rpt_lost.fetch_add((before - rp.len()) as u64, Relaxed);
        }
        if g(&s.rpt_ampdu_ok) + g(&s.rpt_ampdu_fail) + g(&s.rpt_single_ok) + g(&s.rpt_single_fail) + g(&s.rpt_lost) > 0 {
            log!(
                "tx reports: A-MPDU ok {} fail {} | single ok {} fail {} | no report {}",
                g(&s.rpt_ampdu_ok),
                g(&s.rpt_ampdu_fail),
                g(&s.rpt_single_ok),
                g(&s.rpt_single_fail),
                g(&s.rpt_lost)
            );
        }
        if self.tx_ba {
            log!(
                "tx A-MPDU-marked {} | Block Ack sessions opened {} closed {} | Block Acks in {} (gap in the bitmap {}) | Block Ack Requests out {}",
                g(&s.tx_agg),
                g(&s.ba_open),
                g(&s.ba_closed),
                g(&s.ba_rx),
                g(&s.ba_rx_holes),
                g(&s.bar_sent)
            );
        }
        let mut ps = self.path.lock().unwrap();
        if ps.n > 0 {
            let n = ps.n as f64;
            log!(
                "rx paths ({} PPDUs): A {:.1} dBm SNR {:.1} dB | B {:.1} dBm SNR {:.1} dB | EVM {:.1} / {:.1} dB | IGI 0x{:02x}",
                ps.n,
                ps.pwr[0] as f64 / n,
                ps.snr[0] as f64 / (2.0 * n),
                ps.pwr[1] as f64 / n,
                ps.snr[1] as f64 / (2.0 * n),
                ps.evm[0] as f64 / (2.0 * n),
                ps.evm[1] as f64 / (2.0 * n),
                radio.rtw88().and_then(|c| c.igi().ok()).unwrap_or(0)
            );
            *ps = PathStats::default();
        }
        if self.bfee {
            log!("NDPA to us {}, to others {}", g(&s.ndpa_to_us), g(&s.ndpa_other));
        }
        let hist = self.rate_hist.lock().unwrap();
        let tot: u64 = hist.values().sum();
        if tot > 0 {
            let mut v: Vec<_> = hist.iter().collect();
            v.sort_by(|a, b| b.1.cmp(a.1));
            let top = v
                .iter()
                .take(3)
                .map(|(r, n)| format!("{} {}%", rate_name(**r), 100 * **n / tot))
                .collect::<Vec<_>>();
            let pc = g(&s.ppdu_count);
            log!(
                "rx rate {} | bw 20/40/80/160 {}/{}/{}/{} | mean aggregate {:.1} MPDU of {:.0} bytes",
                top.join(", "),
                g(&self.bw_hist[0]),
                g(&self.bw_hist[1]),
                g(&self.bw_hist[2]),
                g(&self.bw_hist[3]),
                if pc > 0 { g(&s.ppdu_frames) as f64 / pc as f64 } else { 0.0 },
                g(&s.rx_to_us_bytes) as f64 / g(&s.rx_to_us).max(1) as f64
            );
        }
        {
            // 파일 내용만 본 이번 구간: 전송이 있었을 때만 남기고, 구간마다 비웁니다.
            let b = std::mem::replace(&mut *self.bulk.lock().unwrap(), Bulk::EMPTY);
            // 무선으로 멀쩡히 받고도 MAC이 버린 것 (FIFO가 USB보다 빨리 참).
            let mac = radio
                .rtw88()
                .and_then(|c| c.rx_reports(&[RXERR_MAC_DROP, RXERR_VHT_OK]).ok())
                .unwrap_or_default();
            let at = |i: usize| mac.get(i).copied().unwrap_or(0);
            if b.frames >= 200 {
                log!("{}", b.summary());
            }
            if at(0) > 0 || b.frames >= 200 {
                log!("MAC rx report: dropped {} after receiving them | VHT ok {}", at(0), at(1));
            }
        }
        {
            let mut c = self.crc.lock().unwrap();
            if c.iter().map(|(ok, bad)| ok + bad).sum::<u64>() >= 100 {
                let f = |(ok, bad): (u64, u64)| format!("ok {ok} failed {bad} ({:.0}%)", 100.0 * bad as f64 / (ok + bad).max(1) as f64);
                log!("PHY CRC, all senders: VHT {} | HT {} | OFDM {}", f(c[2]), f(c[1]), f(c[0]));
            }
            *c = Default::default();
        }
    }
}

fn ro_key(ta: &[u8], tid: u8) -> u64 {
    ta[..6].iter().fold(0u64, |k, &b| (k << 8) | b as u64) << 4 | tid as u64
}

impl Relay {
    fn on_c2h(&self, m: C2h) {
        if let C2h::TxReport { sn, ok, raw } = m {
            if self.reports_logged.fetch_add(1, Relaxed) < 4 {
                log!("tx report {sn}: {} (raw {:02x?})", if ok { "acked" } else { "FAILED" }, raw);
            }
            let Some((ampdu, _)) = self.reports.lock().unwrap().remove(&sn) else {
                return;
            };
            let s = &self.stats;
            match (ampdu, ok) {
                (true, true) => &s.rpt_ampdu_ok,
                (true, false) => &s.rpt_ampdu_fail,
                (false, true) => &s.rpt_single_ok,
                (false, false) => &s.rpt_single_fail,
            }
            .fetch_add(1, Relaxed);
        }
    }

    /// 멈춘 창에 대한 Block Ack Request: 하드웨어가 A-MPDU의 MPDU 하나를 포기하면 (상대가 자리를
    /// 비웠을 때 등) 상대의 재정렬 버퍼가 그것을 기다리며 뒤의 모든 것을 붙잡아 TCP 흐름이
    /// 멈춥니다. 멈춤이란: 우리가 그 시작 너머의 프레임을 보내는 동안 상대가 우리 A-MPDU에 (30 ms
    /// 안의 Block Ack으로) 50 ms 동안 같은 창 시작으로 답하는 것. 그러면 구멍과 그 뒤에 상대가 이미
    /// 가진 프레임들 너머로 창을 옮기는 BAR를 보내고, 잃은 것은 TCP가 다시 보냅니다.
    fn stalled_windows(&self) -> Vec<([u8; 6], u16)> {
        if !self.sw_bar {
            return Vec::new();
        }
        let now = Instant::now();
        let ba = self.ba.lock().unwrap();
        let heard = self.heard.lock().unwrap();
        let mut views = self.ba_view.lock().unwrap();
        let mut out = Vec::new();
        for (mac, v) in views.iter_mut() {
            let Some(p) = ba.0.iter().find(|p| p.up && p.mac == *mac) else {
                continue;
            };
            // 상대가 우리 채널에 있을 때만: 최근 3 ms 안에 들렸습니다.
            if heard.get(mac).is_none_or(|t| now - *t > Duration::from_millis(3)) {
                continue;
            }
            let sending = p.last_agg_at.is_some_and(|t| now - t < Duration::from_millis(100));
            let ahead = p.last_agg_sn.wrapping_sub(v.ssn) & 0xfff;
            let answering = now - v.last < Duration::from_millis(30);
            let stalled = sending && answering && now - v.moved > Duration::from_millis(50);
            let again = v.bar_at.is_none_or(|t| now - t > Duration::from_millis(100));
            if (2..2048).contains(&ahead) && stalled && again {
                // 창 시작의 구멍과 그 뒤에 상대가 이미 가진 흐름 너머로.
                let run = (v.bitmap >> 1).trailing_ones() as u16;
                let to = (v.ssn + 1 + run).min(v.ssn + ahead) & 0xfff;
                v.bar_at = Some(now);
                out.push((*mac, to));
            }
        }
        out
    }
}

/// 마지막 데이터 프레임 뒤 TCP ACK가 여기까지 오는 데 걸린 시간을 적습니다 (20 ms 안: 전송 중).
fn ack_latency(relay: &Relay, into: &Mutex<Vec<u32>>) {
    let d = now_ns() - relay.last_data_ns.load(Relaxed);
    if (0..20_000_000).contains(&d) {
        let mut v = into.lock().unwrap();
        if v.len() < 200_000 {
            v.push((d / 1000) as u32);
        }
    }
}

/// TID 0에 대한 압축 Block Ack Request (802.11 헤더, BAR 제어, 시작 순서 번호).
fn bar_frame(ra: &[u8; 6], ta: &[u8; 6], ssn: u16) -> Vec<u8> {
    let mut f = Vec::with_capacity(20);
    f.extend_from_slice(&[0x84, 0x00, 0x00, 0x00]);
    f.extend_from_slice(ra);
    f.extend_from_slice(ta);
    f.extend_from_slice(&0x0004u16.to_le_bytes()); // 보통 ACK, 압축 비트맵, TID 0
    f.extend_from_slice(&(ssn << 4).to_le_bytes());
    f
}

/// AWDL 데이터의 LLC부터인 MSDU 안의 TCP 헤더 (Apple OUI의 LLC/SNAP, 6바이트 AWDL 데이터 헤더,
/// ethertype, 그다음 IPv6). 있으면.
fn awdl_tcp(m: &[u8]) -> Option<usize> {
    let (et, ip) = if m.starts_with(&[0xaa, 0xaa, 0x03, 0x00, 0x17, 0xf2]) {
        (14, 16)
    } else {
        (6, 8)
    };
    if m.len() < ip + 40 + 20 || m[et] != 0x86 || m[et + 1] != 0xdd || m[ip + 6] != 6 {
        return None;
    }
    Some(ip + 40)
}

/// MSDU가 순수 누적 TCP ACK면 (페이로드도 SYN/FIN/RST도 없음) 그 ACK 번호와 양쪽 포트.
fn msdu_ack(m: &[u8]) -> Option<(u32, [u8; 4])> {
    let tcp = awdl_tcp(m)?;
    let ip = tcp - 40;
    let plen = ((m[ip + 4] as usize) << 8 | m[ip + 5] as usize).checked_sub(((m[tcp + 12] >> 4) as usize) * 4)?;
    if plen != 0 || m[tcp + 13] & 0x07 != 0 || m[tcp + 13] & 0x10 == 0 {
        return None;
    }
    let ack = u32::from_be_bytes(m[tcp + 8..tcp + 12].try_into().unwrap());
    Some((ack, m[tcp..tcp + 4].try_into().unwrap()))
}

/// TCP 연결 하나의 ACK: 받는 쪽과 양쪽 포트. 합칠 수 있는 것은 같은 연결의 ACK뿐입니다.
type Flow = ([u8; 6], [u8; 4]);

/// 프레임이 한 연결의 순수 누적 ACK뿐이면 (A-MSDU면 그 안의 모두가) 가장 뒤의 ACK 번호와 그 연결.
fn pure_ack(f: &[u8]) -> Option<(u32, Flow)> {
    if f.len() < 26 || f[0] & 0x0c != 0x08 {
        return None;
    }
    let dst: [u8; 6] = f[4..10].try_into().unwrap();
    let qos = f[0] & 0x80 != 0;
    let h = match (qos, f[1] & 0x80 != 0) {
        (false, _) => 24,
        (true, false) => 26,
        (true, true) => 30,
    };
    if !qos || f[24] & 0x80 == 0 {
        let (ack, ports) = msdu_ack(f.get(h..)?)?;
        return Some((ack, (dst, ports)));
    }
    // A-MSDU 서브프레임: DA, SA, 길이(빅 엔디언), MSDU, 다음 것 앞은 4바이트 경계.
    let mut rest = f.get(h..)?;
    let mut last: Option<(u32, [u8; 4])> = None;
    while rest.len() > 14 {
        let n = u16::from_be_bytes([rest[12], rest[13]]) as usize;
        let one = msdu_ack(rest.get(14..14 + n)?)?;
        if last.is_some_and(|(_, ports)| ports != one.1) {
            return None;
        }
        last = Some(one);
        rest = rest.get((14 + n).next_multiple_of(4)..).unwrap_or_default();
    }
    last.map(|(ack, ports)| (ack, (dst, ports)))
}

fn parse_mac(s: &str) -> Option<[u8; 6]> {
    let v: Vec<u8> = s.split(':').map(|x| u8::from_str_radix(x, 16)).collect::<Result<_, _>>().ok()?;
    let m: [u8; 6] = v.try_into().ok()?;
    (m[0] & 1 == 0).then_some(m)
}

fn usage() -> io::Error {
    eprintln!("usage: usbfwd --mac aa:bb:cc:dd:ee:ff [--port 7770] [--peer 127.0.0.1:7771] [--channel 149] [--bw 80] [--far 36] [--stop-file PATH]");
    io::Error::other("bad arguments")
}

fn sock_tune(sock: &UdpSocket) {
    use windows::Win32::Networking::WinSock::{SO_RCVBUF, SO_SNDBUF, SOCKET, SOL_SOCKET, WSAIoctl, setsockopt};
    let s = SOCKET(sock.as_raw_socket() as usize);
    let size = (8i32 << 20).to_ne_bytes();
    // SAFETY: 우리 소켓에 대한 평범한 소켓 옵션.
    unsafe {
        let _ = setsockopt(s, SOL_SOCKET, SO_RCVBUF, Some(&size));
        let _ = setsockopt(s, SOL_SOCKET, SO_SNDBUF, Some(&size));
        // ICMP 포트 도달 불가 (호스트가 아직 안 들음)가 다음 읽기를 망치면 안 됩니다.
        const SIO_UDP_CONNRESET: u32 = 0x9800_000c;
        let off = 0u32;
        let mut got = 0u32;
        let _ = WSAIoctl(
            s,
            SIO_UDP_CONNRESET,
            Some(&off as *const u32 as *const _),
            4,
            None,
            0,
            &mut got,
            None,
            None,
        );
    }
}

fn pending(sock: &UdpSocket) -> bool {
    use windows::Win32::Networking::WinSock::{FIONREAD, SOCKET, ioctlsocket};
    let mut n = 0u32;
    // SAFETY: 우리 소켓에 대한 FIONREAD.
    unsafe { ioctlsocket(SOCKET(sock.as_raw_socket() as usize), FIONREAD, &mut n) == 0 && n > 0 }
}

/// 호스트 -> 무선 데이터그램의 off에서 시작하는 프레임: (속도, ACK 없음, 프레임, 다음 off).
fn host_record(d: &[u8], off: usize) -> Option<(u8, bool, &[u8], usize)> {
    match d.get(off)? {
        1 if off == 0 && d.len() >= 4 + 10 => Some((d[1], d[2] & 1 != 0, &d[4..], d.len())),
        2 if d.len() >= off + 6 => {
            let len = u16::from_le_bytes([d[off + 4], d[off + 5]]) as usize;
            let end = off + 6 + len;
            (len >= 10 && end <= d.len()).then(|| (d[off + 1], d[off + 2] & 1 != 0, &d[off + 6..end], end))
        }
        _ => None,
    }
}

/// 받을 데이터그램이 생길 때까지 최대 `ms` 밀리초 기다립니다. 소켓에 받기 시간 제한(SO_RCVTIMEO)을 걸고
/// 기다리면 Windows는 시간이 다 되는 바로 그때 도착한 데이터그램을 가끔 삼킵니다: 1 ms 제한으로 20만 개 중
/// 7~159개. 엔진이 보낸 TCP 세그먼트가 그렇게 사라지면 Windows TCP가 재전송하며 혼잡 창을 줄여, PC→iPhone이
/// 75 MB/s에서 20 MB/s대로 떨어진 채 회복하지 못했습니다 (실험 23).
fn readable(sock: &UdpSocket, ms: i32) -> bool {
    use windows::Win32::Networking::WinSock::{POLLRDNORM, SOCKET, WSAPOLLFD, WSAPoll};
    let mut fd = WSAPOLLFD {
        fd: SOCKET(sock.as_raw_socket() as usize),
        events: POLLRDNORM,
        revents: Default::default(),
    };
    // SAFETY: 우리 소켓 하나를 기다립니다.
    match unsafe { WSAPoll(&mut fd, 1, ms) } {
        0 => false,
        n if n > 0 => true,
        _ => {
            std::thread::sleep(Duration::from_millis(ms.max(1) as u64));
            false
        }
    }
}

/// 부르는 스레드를 평범한 일보다 앞에: 무선의 프레임과 거기 실리는 TCP ACK가 1 ms씩 이것을
/// 기다립니다.
fn raise_thread() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    // SAFETY: 우리 스레드 자신의 우선순위.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

/// 이 프로세스를 Windows의 전력 조절(EcoQoS)에서 뺍니다: 창 없이 도는 우리를 Windows는 뒤쪽 일로 보고
/// 효율 코어와 낮은 클럭에 둘 수 있는데, 프레임마다 깨어나는 이 스레드들은 그만큼 늦어집니다.
fn full_speed() {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    };
    // SAFETY: 우리 프로세스의 의사 핸들과 그 크기의 구조체.
    if let Err(e) = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &state as *const PROCESS_POWER_THROTTLING_STATE as *const _,
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    } {
        log!("power throttling: {e}");
    }
}

fn main() {
    // 드라이버 자신의 진행 줄(올리기, 보정)도 우리 것처럼 stderr로 갑니다.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_target(false)
        .with_level(false)
        .without_time()
        .with_ansi(false)
        .init();
    if let Err(e) = run() {
        log!("{e}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    // Windows는 타이머 틱 단위(기본 15.6 ms)로 잠듭니다. 올리기와 ACK 간격 조절기는 둘 다 µs 단위로
    // 기다립니다.
    // SAFETY: 평범한 호출.
    unsafe { windows::Win32::Media::timeBeginPeriod(1) };
    if env_num::<u32>("USBFWD_HIGHQOS").unwrap_or(1) != 0 {
        full_speed();
    }
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, HIGH_PRIORITY_CLASS, SetPriorityClass};
        // SAFETY: 우리 프로세스 자신의 우선순위 클래스.
        let _ = unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
    }
    let mut args = std::env::args().skip(1);
    let (mut mac, mut port, mut peer, mut channel, mut bw, mut stop_file) = (None, 7770u16, "127.0.0.1:7771".to_string(), 149u8, 80u16, None);
    let mut far = None;
    while let Some(a) = args.next() {
        let v = args.next().ok_or_else(usage)?;
        match a.as_str() {
            "--mac" => mac = parse_mac(&v),
            "--port" => port = v.parse().map_err(|_| usage())?,
            "--peer" => peer = v,
            "--channel" => channel = v.parse().map_err(|_| usage())?,
            "--bw" => bw = v.parse().map_err(|_| usage())?,
            "--far" => far = Some(v.parse().map_err(|_| usage())?),
            "--stop-file" => stop_file = Some(std::path::PathBuf::from(v)),
            _ => return Err(usage()),
        }
    }
    let ours = mac.ok_or_else(|| {
        log!("--mac must be a unicast aa:bb:cc:dd:ee:ff");
        usage()
    })?;
    // 어댑터: 환경 변수로 고른 것, 아니면 꽂혀 있는 RTL8912AU, 아니면 T3U Nano.
    let usb = match (env_num("USBFWD_VID"), env_num("USBFWD_PID")) {
        (Some(vid), Some(pid)) => UsbId { vid, pid },
        _ if Usb::present(UsbId::RTL8912AU) => UsbId::RTL8912AU,
        _ => UsbId::T3U_NANO,
    };
    let rtw89 = rtl8922a::USB_IDS.contains(&usb);
    if !([20, 40, 80].contains(&bw) || rtw89 && bw == 160) {
        return Err(usage());
    }
    let bw_code = match bw {
        160 => 3,
        80 => 2,
        40 => 1,
        _ => 0,
    };
    let vht = parse_vht("USBFWD_DATA_VHT");
    let ack_vht = parse_vht("USBFWD_ACK_VHT").or(vht);
    let far_vht = parse_vht("USBFWD_FAR_VHT").unwrap_or(Vht::new(2, 5));
    // RTL8912AU는 신호가 센 상대에게 데이터를 HE 2SS MCS11로: 1.26 GB 영상의 PC→iPhone이 VHT
    // 2SS MCS7의 35.8 MB/s에서 50.2 MB/s로 (Block Ack이 빠뜨린 MPDU 없음).
    let he_data = match std::env::var("USBFWD_DATA_HE") {
        Ok(s) => {
            let p: Vec<u8> = s.split('/').filter_map(|x| x.trim().parse().ok()).collect();
            (p.len() >= 2 && (1..=2).contains(&p[0]) && p[1] <= 11).then(|| (p[0], p[1]))
        }
        Err(_) => Some((2, 11)),
    }
    .filter(|_| rtw89);
    let reorder_ms = env_num::<u64>("USBFWD_REORDER_MS").unwrap_or(80);
    // 순수 TCP ACK를 상대가 이만큼 조용할 때까지, 길어야 hold만큼 모읍니다. RTL8912AU는 상대의 PPDU가
    // 끝날 때 내보내므로(USBFWD_ACK_EOF_US) 이 둘은 그 끝을 놓쳤을 때만 씁니다: 짧으면 USB로 PPDU가
    // 나뉘어 오는 틈에도 ACK가 나가 PPDU마다 ACK 프레임이 셋쯤 됩니다. 1.26 GB 영상을 받는 데 100/500 us가
    // 44.0 MB/s, 300/1500이 47.1, 여기에 PPDU 끝을 더하면 51~57. T3U의 200/2000은 그대로.
    let ack_quiet_us = env_num::<i64>("USBFWD_ACK_QUIET_US").unwrap_or(if rtw89 { 1000 } else { 200 }).max(0);
    let ack_hold_us = env_num::<u64>("USBFWD_ACK_HOLD_US").unwrap_or(if rtw89 { 6000 } else { 2000 }).max(100);
    let tx_ba = env_num::<u32>("USBFWD_TX_BA").unwrap_or(0) != 0;
    let ack_vo = env_num::<u32>("USBFWD_ACK_VO").unwrap_or(0) != 0;
    let bfee = env_num::<u32>("USBFWD_BFEE").unwrap_or(0) != 0;

    let sock = UdpSocket::bind(SocketAddrV4::new([127, 0, 0, 1].into(), port))
        .map_err(|e| io::Error::other(format!("cannot bind UDP 127.0.0.1:{port} ({e})")))?;
    sock_tune(&sock);
    let peer_addr: SocketAddr = peer.parse().map_err(|_| usage())?;

    let ampdu_spec = std::env::var("USBFWD_AMPDU").unwrap_or_default();
    let ampdu_field = |i: usize| ampdu_spec.split('/').nth(i).and_then(|m| m.trim().parse::<u8>().ok());
    let ampdu_max = ampdu_field(1).unwrap_or(16);
    let ampdu_density = ampdu_field(2).unwrap_or(6).min(7);
    let country = std::env::var("USBFWD_COUNTRY")
        .ok()
        .and_then(|s| match s.trim().to_ascii_uppercase().as_bytes() {
            &[a, b] if a.is_ascii_alphabetic() && b.is_ascii_alphabetic() => Some([a, b]),
            _ => None,
        });
    // RTL8912AU: USB 전송 하나에 담는 프레임 수/KB (1이면 하나씩).
    let agg_spec = std::env::var("USBFWD_TX_AGG").unwrap_or_default();
    let agg_field = |i: usize| agg_spec.split('/').nth(i).and_then(|m| m.trim().parse::<usize>().ok());
    let usb_tx_agg = wirdrop_radio::rtl8922a::TxAgg::new(agg_field(0).unwrap_or(16), agg_field(1).unwrap_or(20) << 10);
    // RTL8912AU: 빠르게 오갈 6 GHz 채널, "주 채널/MHz" (예: 17/160).
    let six_ghz = std::env::var("USBFWD_SIX_GHZ").ok().filter(|_| rtw89).and_then(|s| {
        let mut it = s.split('/').map(|x| x.trim().parse::<u16>().ok());
        match (it.next().flatten(), it.next().flatten()) {
            (Some(p @ 15..=29), Some(mhz @ (20 | 40 | 80 | 160))) => Some((p as u8, mhz)),
            _ => None,
        }
    });
    let cfg = Config {
        usb,
        channel,
        bw_mhz: bw,
        mac: ours,
        tx_power: Some(env_num("USBFWD_TX_POWER").map_or_else(|| default_tx_power(channel), |index| TxPower { index, slow: None })),
        // RTL8912AU: 32. AWDL 상대는 슬롯 사이에 수십 ms씩 채널을 비우는데, 그때 칩에 쌓인
        // 프레임이 8번 재전송을 금방 다 쓰고 버려져 TCP가 속도를 반으로 줄였습니다 (1.26 GB를
        // iPhone에 보내며 빠른 재전송 70여 번, 23.2 MB/s). 32번이면 백오프가 길어져 상대가 돌아올
        // 때까지 버티고 (빠른 재전송 1번), 같은 설정에서 35.8 MB/s.
        retry_limit: env_num("USBFWD_RETRY_LIMIT").unwrap_or(if rtw89 { 32 } else { 8 }),
        igi: env_num("USBFWD_IGI"),
        ampdu_max,
        ampdu_density,
        country,
        usb_tx_agg,
        far,
        six_ghz,
        ..Config::default()
    };
    let mut radio = Radio::open(cfg.clone())?;
    log!("adapter {} ({:04x}:{:04x})", radio.name(), usb.vid, usb.pid);
    let relay = Relay {
        peer: Mutex::new(Some(peer_addr)),
        tx_ba,
        ack_vo,
        rate_steps: rate_steps(
            (env_num::<f32>("USBFWD_FAR_RSSI").unwrap_or(50.0), far_vht),
            vht.unwrap_or(Vht::new(2, 7)),
            |v| radio.weaker_db(v.nss, v.mcs),
        ),
        reorder_ms,
        bfee,
        sw_bar: env_num::<u32>("USBFWD_SW_BAR").unwrap_or(1) != 0,
        check_answers: radio.rtw89().is_some(),
        ack_quiet_us,
        up_batch: env_num::<u32>("USBFWD_UP_BATCH").unwrap_or(1) != 0,
        ..Relay::idle(ours, sock, channel)
    };
    relay.six.store(radio.six_primary().unwrap_or(0), Relaxed);
    if tx_ba {
        if radio.rtw89().is_some() {
            log!(
                "Block Ack mode on: A-MPDU of up to {ampdu_max} MPDUs to peers that agree, USB transfers of up to {} frames / {} KB",
                usb_tx_agg.frames,
                usb_tx_agg.bytes >> 10
            );
        } else {
            log!("Block Ack mode on: A-MPDU of up to {ampdu_max} MPDUs to peers that agree, USB TX aggregation 3");
        }
    }
    // 백오프 없는 AIFSN 2: 최선 노력 송신자는 AIFSN 3에 백오프까지 기다립니다.
    let voice_access = |radio: &Radio| {
        if ack_vo {
            match radio.set_voice_access(34, 0, 2) {
                Ok(()) => log!("pure TCP ACKs through the voice queue: 34 us, no backoff"),
                Err(e) => log!("voice queue access: {e}"),
            }
        }
    };
    voice_access(&radio);
    let fmt_vht = |v: Option<Vht>| v.map(Vht::name).unwrap_or_else(|| "off".into());
    log!(
        "ch {channel}/{bw} MHz, mac {}, ack responder armed, retries {}, data {}, ack {}, far {}, reorder {reorder_ms} ms, ack pacing {ack_quiet_us}/{ack_hold_us} us, UDP 127.0.0.1:{port} <-> {peer}{}{}",
        mac_str(&ours),
        radio.cfg.retry_limit,
        he_data.map_or_else(|| fmt_vht(vht), |(n, m)| format!("HE {n}/{m}")),
        fmt_vht(ack_vht),
        far_vht.name(),
        // 호스트가 이 말을 보고 그 채널의 슬롯도 따라갑니다.
        far.filter(|_| radio.can_hop())
            .map_or_else(String::new, |c| format!(", hops to channel {c}")),
        radio.six_primary().map_or_else(String::new, |c| format!(", hops to 6 GHz channel {c}"))
    );

    // 다시 올린 때들: 2분에 다섯 번이면 칩이 아니라 먼 상대의 약한 링크로 보고 2분 동안 보지 않습니다.
    let mut restarts: Vec<Instant> = Vec::new();
    loop {
        relay.dropped.store(-1, Relaxed); // 다시 올린 칩은 처음부터 셉니다
        std::thread::scope(|s| {
            let rx_thread = std::thread::Builder::new().name("rx".into()).spawn_scoped(s, || {
                raise_thread();
                // RTL8912AU 칩이 받은 것을 담아 두는 곳은 약 18 KB뿐이라 (다 찬 속도로 0.2 ms), 걸어 둔 읽기가
                // 떨어지면 프레임을 버립니다. 그 프레임에는 이미 Block Ack을 보냈으므로 상대는 다시 보내지
                // 않습니다. 8개로는 이 PC가 3 ms 멈춘 동안 묶음 하나를 잃었습니다.
                let reads = env_num::<usize>("USBFWD_RX_READS").unwrap_or(if radio.rtw89().is_some() { 64 } else { 8 });
                let mut rx = match radio.receiver(reads.clamp(1, 256)) {
                    Ok(rx) => rx,
                    Err(e) => {
                        log!("{e}");
                        relay.stop.store(true, Relaxed);
                        return;
                    }
                };
                while !relay.stop.load(Relaxed) {
                    if let Err(e) = rx.next(|buf| radio.parse_with_c2h(buf, |f| relay.on_rx(&f), |m| relay.on_c2h(m))) {
                        if !relay.stop.load(Relaxed) {
                            log!("receive: {e}");
                        }
                        relay.stop.store(true, Relaxed);
                    }
                    relay.flush_up();
                }
            });
            let rx_thread = match rx_thread {
                Ok(t) => t,
                Err(e) => {
                    log!("receive thread: {e}");
                    relay.stop.store(true, Relaxed);
                    return;
                }
            };
            let _ = std::thread::Builder::new()
                .name("watchdog".into())
                .spawn_scoped(s, || watchdog(&radio, &relay));
            raise_thread();
            tx_loop(&radio, &relay, stop_file.clone(), bw_code, vht, ack_vht, he_data, ack_hold_us);
            relay.stop.store(true, Relaxed);
            radio.abort_rx();
            let _ = rx_thread.join();
        });
        if !relay.restart.swap(false, Relaxed) {
            break;
        }
        restarts.retain(|t| t.elapsed() < Duration::from_secs(120));
        restarts.push(Instant::now());
        if restarts.len() >= 5 {
            log!("brought the adapter up again 5 times in 2 minutes: it's the link, not the adapter; not checking for 2 minutes");
            *relay.answers_paused.lock().unwrap() = Some(Instant::now() + Duration::from_secs(120));
            restarts.clear();
        }
        let t = Instant::now();
        // 상대들은 우리를 그대로 기억하고 곧바로 RTS나 A-MPDU를 보내므로, 앞의 주소 CAM과 Block Ack
        // 합의를 새 칩에 다시 씁니다.
        let peers = radio.peers();
        radio.close();
        radio = Radio::open(cfg.clone())?;
        relay.primary.store(relay.home, Relaxed);
        radio.restore_peers(peers);
        voice_access(&radio);
        *relay.answers.lock().unwrap() = AnswerWindow::new();
        // 그동안 쌓였던 프레임이 재전송으로 몰려옵니다.
        let mut paused = relay.answers_paused.lock().unwrap();
        let hold = Instant::now() + Duration::from_secs(4);
        if paused.is_none_or(|t| t < hold) {
            *paused = Some(hold);
        }
        drop(paused);
        relay.stop.store(false, Relaxed);
        log!("adapter up again in {} ms", t.elapsed().as_millis());
    }
    relay.print_stats(&radio);
    radio.close();
    log!("stopped");
    Ok(())
}

/// 2초마다 도는 watchdog: 최근 10초에 들린 가장 약한 AWDL 상대로 한계를 둔 동적 초기 이득
/// (없으면 커버리지 모드). RTL8822B는 그것을 따르는 EDCCA 문턱과 송신 출력 추적도 합니다.
fn watchdog(radio: &Radio, relay: &Relay) {
    let mut dm = Dm::default();
    dm.edcca = env_num::<u32>("USBFWD_EDCCA").unwrap_or(0) != 0;
    dm.pwr_track = env_num::<u32>("USBFWD_PWRTRACK").unwrap_or(0) != 0;
    let tx_power = radio.cfg.tx_power.map_or(0x3f, |p| p.slow.unwrap_or(p.index));
    let mut runs = 0u32;
    let mut logged_igi = 0u8;
    while !relay.stop.load(Relaxed) {
        for _ in 0..20 {
            if relay.stop.load(Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        relay.forget_quiet(Instant::now());
        let min_rssi = {
            // 전송하는 상대 가운데 가장 약한 것 (2초에 데이터 프레임 수십 개), 없으면 최근 데이터를
            // 보낸 가장 약한 것, 그것도 없으면 들린 가장 약한 AWDL 상대: 약한 쉬는 기기에 맞춘
            // 이득이면 팔 길이 거리의 폰이 수신기를 과하게 몰아붙입니다.
            let mut data = relay.data_rssi.lock().unwrap();
            data.retain(|_, (_, t, _)| t.elapsed() < Duration::from_secs(10));
            let mut peers = relay.peers.lock().unwrap();
            peers.retain(|_, (_, t)| t.elapsed() < Duration::from_secs(10));
            let busy = data.values().filter(|(_, _, n)| *n >= 20).map(|(r, _, _)| *r as u8).min();
            let linked = data.values().map(|(r, _, _)| *r as u8).min();
            data.values_mut().for_each(|e| e.2 = 0);
            busy.or(linked).or_else(|| peers.values().map(|(r, _)| *r as u8).min())
        };
        if let Some(chip) = radio.rtw89() {
            if radio.cfg.igi.is_none() {
                match chip.watchdog(radio.cfg.bw_mhz, min_rssi) {
                    Ok(rep) => {
                        runs += 1;
                        if runs % 15 == 1 || rep.pd.abs_diff(logged_igi) >= 2 {
                            logged_igi = rep.pd;
                            log!(
                                "watchdog: packet detect floor {} (weakest peer RSSI {})",
                                if rep.pd == 0 {
                                    "off".to_string()
                                } else {
                                    format!("{} dBm", rep.floor_dbm)
                                },
                                min_rssi.map(|r| r.to_string()).unwrap_or_else(|| "-".into())
                            );
                        }
                    }
                    Err(e) => log!("watchdog: {e}"),
                }
            }
            continue;
        }
        let Some(chip) = radio.rtw88() else { continue };
        if radio.cfg.igi.is_some() {
            if let Ok(c) = chip.counters() {
                relay.add_crc(&c);
            }
            continue;
        }
        match chip.watchdog(&mut dm, min_rssi, tx_power) {
            Ok(rep) => {
                relay.add_crc(&rep.counters);
                runs += 1;
                if rep.iqk || runs % 15 == 1 || rep.igi.abs_diff(logged_igi) >= 4 {
                    logged_igi = rep.igi;
                    log!(
                        "watchdog: false alarms {} | IGI 0x{:02x} (weakest peer RSSI {}) | thermal {} (efuse {}){}",
                        rep.false_alarms,
                        rep.igi,
                        min_rssi.map(|r| r.to_string()).unwrap_or_else(|| "-".into()),
                        rep.thermal.map(|t| t.to_string()).unwrap_or_else(|| "-".into()),
                        chip.efuse.thermal_meter,
                        if rep.iqk { ", IQK again" } else { "" }
                    );
                }
            }
            Err(e) => log!("watchdog: {e}"),
        }
    }
}

/// 호스트가 청한 채널로 옮기고 ([Radio::tune]) 걸린 시간을 셉니다.
fn move_primary(radio: &Radio, relay: &Relay, ch: u8) {
    if relay.primary.load(Relaxed) == ch {
        return;
    }
    let s = &relay.stats;
    let t = Instant::now();
    match radio.tune(ch) {
        Ok(hopped) => {
            let us = t.elapsed().as_micros() as u64;
            relay.primary.store(ch, Relaxed);
            let (count, sum, max) = if hopped {
                (&s.hops, &s.hop_us, &s.hop_max_us)
            } else {
                (&s.moves, &s.move_us, &s.move_max_us)
            };
            sum.fetch_add(us, Relaxed);
            max.fetch_max(us, Relaxed);
            if count.fetch_add(1, Relaxed) < 3 {
                log!("{} channel {ch} in {us} us", if hopped { "hopped to" } else { "moved to primary" });
            }
        }
        Err(e) => {
            // 어디에 있는지 모르니, 있던 채널을 다시 청해도 옮기게 합니다.
            relay.primary.store(0, Relaxed);
            if s.move_fail.fetch_add(1, Relaxed) < 3 {
                log!("primary channel {ch}: {e}");
            }
        }
    }
}

/// 잡아 둔 순수 TCP ACK를 언제 칩에 넘길지 정하는 시각들 (now_ns).
///
/// RTL8912AU에서는 칩에 하나만 둡니다. 칩에 넘긴 프레임은 상대가 말을 멈춘 사이에 하나씩 나가고, 하나마다
/// 상대는 약 0.21 ms를 더 기다립니다. 상대가 보내는 중에도 넘기면 칩에 대여섯 개가 쌓여 있다가 틈마다
/// 여럿이 이어서 나가 전송 시간의 5분의 1을 썼습니다. ACK는 누적이라 최신 하나면 됩니다: 같은 전송
/// 안에서 번갈아 재니 받기가 11~15% 빨랐습니다.
struct AckTimes {
    /// 잡아 두기 시작한 때, 마지막으로 칩에 넘긴 때, 그것에 상대의 답을 아직 듣지 못했는지.
    since: i64,
    sent: i64,
    unanswered: bool,
    /// 마지막 데이터 PPDU의 끝, 무엇이든 마지막으로 받은 때.
    data_end: i64,
    last_rx: i64,
}

/// 잡아 둔 ACK를 넘기는 기준 (ns): 데이터 PPDU가 끝나고 after 뒤 (0 = 안 봄), 조용해지고 quiet 뒤, 늦어도
/// 잡아 두고 hold 뒤.
struct AckPace {
    after: i64,
    quiet: i64,
    hold: i64,
}

impl AckPace {
    /// 답이 없으면 (잃었거나 상대가 채널을 비움) 이만큼 뒤에는 다음 것을 넘깁니다.
    const ANSWER: i64 = 8_000_000;

    /// 넘길 시각.
    fn due(&self, t: &AckTimes) -> i64 {
        let mut due = (t.since + self.hold).min(t.last_rx + self.quiet);
        if self.after > 0 && t.data_end > t.sent {
            due = due.min(t.data_end + self.after);
        }
        if t.unanswered { due.max(t.sent + Self::ANSWER) } else { due }
    }
}

#[allow(clippy::too_many_arguments)]
fn tx_loop(
    radio: &Radio,
    relay: &Relay,
    stop_file: Option<std::path::PathBuf>,
    bw_code: u8,
    vht: Option<Vht>,
    ack_vht: Option<Vht>,
    he_data: Option<(u8, u8)>,
    ack_hold_us: u64,
) {
    const BATCH: usize = 32;
    let mut buf = vec![0u8; 65536];
    // 프레임, 속도, A-MPDU, ACK 없음, 송신 보고 번호
    type Queued = (Vec<u8>, TxRate, bool, bool, Option<u8>, bool);
    let mut pool: Vec<Queued> = Vec::with_capacity(BATCH);
    // 호스트가 연달아 보낸 같은 상대의 데이터 프레임을 이 크기(MPDU 바이트)까지 A-MSDU 하나로 합칩니다
    // (0 = 안 합침): 칩이 USB 전송과 A-MPDU에 담는 프레임 수가 한도라, 하나에 MSDU 4~5개를 실으면 PC→iPhone이
    // 46.8에서 약 73 MB/s가 됩니다.
    let amsdu_max = env_num::<usize>("USBFWD_TX_AMSDU")
        .unwrap_or(if radio.rtw89().is_some() { 7935 } else { 0 })
        .min(7935);
    // 잡아 둔 TCP ACK가 있으면 recv_from(1 ms 시간 제한이 실제로는 약 1.5 ms)으로 잠들지 않고 들어온 것과
    // 내보낼 때를 계속 봅니다.
    let ack_poll = env_num::<u32>("USBFWD_ACK_POLL").unwrap_or(1) != 0;
    // 합치는 중인 A-MSDU: 프레임, 받는 쪽, MSDU 수, 속도, ACK 없음.
    type Merging = (Vec<u8>, [u8; 6], usize, u8, bool);
    let mut merge: Option<Merging> = None;
    // 합친 것을 보낼 프레임으로: 하나뿐이면 원래 모양으로.
    let merged = |m: Merging| -> (Vec<u8>, u8, bool) {
        let (mut f, _, k, rate, noack) = m;
        if k == 1 {
            let mut d = Vec::with_capacity(f.len() - 14);
            d.extend_from_slice(&f[..26]);
            d[24] &= !0x80;
            d.extend_from_slice(&f[26 + 14..]);
            return (d, rate, noack);
        }
        relay.stats.tx_amsdu.fetch_add(1, Relaxed);
        relay.stats.tx_amsdu_msdus.fetch_add(k as u64, Relaxed);
        f.shrink_to_fit();
        (f, rate, noack)
    };
    // 송신 보고는 RTL8822B 펌웨어만 답합니다.
    let report_every = if radio.has_tx_reports() {
        env_num::<u32>("USBFWD_TX_REPORT").unwrap_or(8)
    } else {
        0
    };
    let (rpt_count, rpt_sn) = (std::cell::Cell::new(0u32), std::cell::Cell::new(0u8));
    let mut last = Instant::now();
    let (mut printed, mut quiet_lines) = (0u64, 0u32);
    let mut last_stop = last;
    let mut last_bf = last;
    let mut bfer_armed: Option<[u8; 6]> = None;
    // 조용한 순간을 기다리는 ACK. 보내기는 이 스레드만 합니다.
    // 프레임, 속도, ACK 없음, ACK 번호와 그 연결.
    type Pending = (Vec<u8>, u8, bool, (u32, Flow));
    let mut pend: Option<Pending> = None;
    let mut pend_since = 0i64;
    // 상대의 데이터 PPDU가 끝나고 이만큼 지나면 잡아 둔 ACK를 내보냅니다 (0 = 안 봄): 그 PPDU의 데이터에 대한
    // 호스트의 ACK(중앙값 약 35 us 뒤)가 다 나왔을 때, PPDU마다 한 번만.
    let ack_eof = env_num::<i64>("USBFWD_ACK_EOF_US")
        .unwrap_or(if radio.rtw89().is_some() { 60 } else { 0 })
        .max(0);
    if ack_eof > 0 {
        log!("TCP ACKs one at a time, {ack_eof} us after a PPDU with data ends");
    }
    let pace = AckPace {
        after: ack_eof * 1000,
        quiet: relay.ack_quiet_us * 1000,
        hold: ack_hold_us as i64 * 1000,
    };
    // 마지막으로 ACK를 내보낸 시각 (now_ns), 그리고 그것에 상대가 답해야 다음 것을 내보내는지.
    let (mut released_ns, mut unanswered) = (0i64, false);
    let timer = wait::Timer::new();
    // 할 일이 없을 때 깨어나는 간격(ms): 재정렬 버퍼의 시한(80 ms)과 멈춘 창을 봅니다. 호스트가 보낸 것은
    // 기다리지 않고 바로 깨웁니다. USBFWD_ACK_POLL=0으로 ACK를 잡아 둔 동안은 1 ms.
    const IDLE_MS: i32 = 10;
    // 잡아 둔 ACK를 내보낼 때까지 남은 시간(ns).
    let ack_left = |since: i64, sent: i64, unanswered: bool| -> i64 {
        pace.due(&AckTimes {
            since,
            sent,
            unanswered: unanswered && relay.answered_ns.load(SeqCst) < sent,
            data_end: relay.data_end_ns.load(SeqCst),
            last_rx: relay.last_rx_ns.load(Relaxed),
        }) - now_ns()
    };
    // 잇달아 실패한 보내기.
    let failed = std::cell::Cell::new(0u32);
    let flush = |pool: &mut Vec<Queued>| {
        if pool.is_empty() {
            return;
        }
        let frames: Vec<TxFrame> = pool
            .iter()
            .map(|(d, r, a, n, rp, v)| TxFrame {
                data: d,
                rate: *r,
                ampdu: *a,
                no_ack: *n,
                report: *rp,
                voice: *v,
            })
            .collect();
        let n = frames.len() as u64;
        match radio.send(&frames) {
            Ok(ok) => {
                failed.set(0);
                relay.stats.tx.fetch_add(ok as u64, Relaxed);
                relay.stats.tx_fail.fetch_add(n - ok as u64, Relaxed);
            }
            Err(e) => {
                relay.stats.tx_fail.fetch_add(n, Relaxed);
                log!("send: {e}");
                // 멈춘 벌크 OUT 파이프는 스스로 풀리지 않습니다: 두면 연결된 것처럼 보이는데 폰은 이 PC를
                // 보지 못합니다.
                failed.set(failed.get() + 1);
                if failed.get() == 5 {
                    log!("nothing goes out to the adapter any more; bringing it up again");
                    relay.restart.store(true, Relaxed);
                    relay.stop.store(true, Relaxed);
                }
            }
        }
        pool.clear();
    };
    // 순수 TCP ACK는 Block Ack 세션 밖에서 평범한 데이터로 보냅니다: 세션 안이면 반이중 링크가 잃은
    // ACK 하나가 뒤의 모든 ACK를 상대의 재정렬 버퍼에 붙잡아 둡니다.
    let air = |pool: &mut Vec<Queued>, f: &[u8], rate: u8, noack: bool, v: Option<Vht>, pure: bool| {
        if pool.len() == BATCH {
            flush(pool);
        }
        let unicast_data = f.len() >= 24 && f[0] & 0x0c == 0x08 && f[4] & 1 == 0;
        let mut d = if relay.tx_ba && pure && f.len() >= 26 && f[0] == 0x88 && f[24] & 0x80 == 0 {
            let mut d = Vec::with_capacity(f.len() - 2);
            d.extend_from_slice(&f[..24]);
            d[0] = 0x08; // QoS 데이터 -> 데이터, QoS 제어 필드 없이
            d.extend_from_slice(&f[26..]);
            d
        } else {
            f.to_vec()
        };
        let use_vht = v.filter(|_| unicast_data).map(|v| relay.rate_for(&f[4..10], v));
        let agg = relay.prepare_tx(&mut d) && use_vht.is_some();
        let r = match use_vht {
            // 6 GHz에는 VHT가 없습니다. TCP ACK는 어느 상대나 받는 24 Mbps로 (길이가 짧아 걸리는 시간은
            // HE와 같습니다), 데이터는 낮은 출력 한도에 맞춰 MCS7로.
            Some(_) if relay.on_six() && pure => TxRate::legacy(48),
            Some(_) if relay.on_six() => TxRate::he(2, 7, bw_code, true, true),
            // 낮춘 속도를 받지 않은(신호가 센) 상대에게 가는 데이터는 HE로.
            Some(rv) if !pure && v.is_some_and(|v| (v.nss, v.mcs) == (rv.nss, rv.mcs)) && he_data.is_some() => {
                let (nss, mcs) = he_data.unwrap_or((2, 7));
                TxRate::he(nss, mcs, bw_code, true, true)
            }
            Some(v) => TxRate::vht(v.nss, v.mcs, bw_code, v.sgi, v.ldpc),
            None => TxRate::legacy(rate),
        };
        if use_vht.is_some() {
            relay.stats.tx_vht.fetch_add(1, Relaxed);
        }
        if agg {
            relay.stats.tx_agg.fetch_add(1, Relaxed);
        }
        // N번째 유니캐스트 데이터 프레임마다 확인되었는지 펌웨어에 묻습니다.
        let mut report = None;
        if unicast_data && report_every > 0 {
            rpt_count.set(rpt_count.get() + 1);
            if rpt_count.get() % report_every == 0 {
                let sn = (rpt_sn.get() + 1) & 0x3f;
                rpt_sn.set(sn);
                relay.reports.lock().unwrap().insert(sn, (agg, Instant::now()));
                report = Some(sn);
            }
        }
        pool.push((d, r, agg, noack, report, pure && relay.ack_vo));
    };
    while !relay.stop.load(Relaxed) {
        let got = if ack_poll && pend.is_some() {
            loop {
                if pending(&relay.sock) {
                    break relay.sock.recv_from(&mut buf);
                }
                let left = ack_left(pend_since, released_ns, unanswered);
                if left <= 0 {
                    break Err(io::Error::from(io::ErrorKind::WouldBlock));
                }
                // 데이터 PPDU가 끝나거나 상대가 답할 때까지 잠듭니다: 지켜보면 받는 동안 코어 하나의 40%를
                // 씁니다. 그동안 호스트가 보낸 것은 깨어나서 읽으므로 1.5 ms를 넘기지 않습니다. PPDU 끝을 알
                // 수 없는 RTL8822B는 µs 단위의 조용한 시간을 재야 해서 지켜봅니다.
                const SPIN: i64 = 80_000;
                if pace.after == 0 || left <= SPIN {
                    std::thread::yield_now();
                    continue;
                }
                relay.ack_wanted.store(true, SeqCst);
                let left = ack_left(pend_since, released_ns, unanswered);
                if left > SPIN {
                    timer.wait(&relay.ack_event, left.min(1_500_000) / 1000);
                }
                relay.ack_wanted.store(false, SeqCst);
            }
        } else if readable(&relay.sock, if pend.is_some() { 1 } else { IDLE_MS }) {
            relay.sock.recv_from(&mut buf)
        } else {
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        };
        let now = Instant::now();
        let ack_quiet_us = relay.ack_quiet_us;
        if relay.reorder_ms > 0 {
            let before = relay.stats.rx_fwd.load(Relaxed);
            relay.ro_tick(now);
            if relay.stats.rx_fwd.load(Relaxed) != before {
                relay.flush_up();
            }
        }
        for (peer, ssn) in relay.stalled_windows() {
            let n = relay.stats.bar_sent.fetch_add(1, Relaxed);
            if n < 5 || n.is_multiple_of(100) {
                log!("{}'s receive window stalled; Block Ack Request to sequence {ssn}", mac_str(&peer));
            }
            pool.push((bar_frame(&peer, &relay.ours, ssn), TxRate::legacy(48), false, false, None, false));
        }
        if let Some((d, rate, noack, _)) = pend.as_ref()
            && ack_left(pend_since, released_ns, unanswered) <= 0
        {
            relay.stats.ack_paced.fetch_add(1, Relaxed);
            if unanswered && relay.answered_ns.load(SeqCst) < released_ns {
                relay.stats.ack_unanswered.fetch_add(1, Relaxed);
            }
            let (d, rate, noack) = (d.clone(), *rate, *noack);
            pend = None;
            (released_ns, unanswered) = (now_ns(), pace.after > 0 && !noack);
            ack_latency(relay, &relay.ack_air_us);
            air(&mut pool, &d, rate, noack, ack_vht, true);
        }
        if now - last >= Duration::from_secs(10) {
            last = now;
            // 데이터가 오갈 때는 매번, 쉴 때는 10분에 한 번: 쉬는 동안의 줄만으로 하루에 몇 MB씩 쌓여 정작
            // 전송의 기록이 하루도 남지 않았습니다.
            let moved = relay.stats.rx_to_us.load(Relaxed) + relay.stats.tx_vht.load(Relaxed);
            quiet_lines += 1;
            if moved - printed >= 200 || quiet_lines >= 60 {
                quiet_lines = 0;
                relay.print_stats(radio);
            }
            printed = moved;
        }
        if now - last_stop >= Duration::from_millis(500) {
            last_stop = now;
            if stop_file.as_ref().is_some_and(|p| p.exists()) {
                break;
            }
        }
        if relay.bfee && relay.bfer_dirty.load(Relaxed) && now - last_bf >= Duration::from_secs(1) {
            last_bf = now;
            relay.bfer_dirty.store(false, Relaxed);
            let want = *relay.bfer_want.lock().unwrap();
            if let Some(m) = want
                && bfer_armed != Some(m)
            {
                let ok = radio.arm_beamformee(m).is_ok();
                bfer_armed = Some(m);
                log!("beamformee for {} {}", mac_str(&m), if ok { "armed" } else { "REFUSED" });
            }
        }
        match got {
            Ok((n, from)) => {
                *relay.peer.lock().unwrap() = Some(from);
                if n == 4 && buf[0] == 3 {
                    // 호스트가 같은 80 MHz 안의 다른 주 채널로 옮기라고: 그 전에 받은 프레임을 먼저 보냅니다.
                    if let Some((d, r, na)) = merge.take().map(merged) {
                        air(&mut pool, &d, r, na, vht, false);
                    }
                    flush(&mut pool);
                    move_primary(radio, relay, buf[1]);
                    continue;
                }
                let mut off = 0;
                while let Some((rate, noack, f, next)) = host_record(&buf[..n], off) {
                    off = next;
                    let ack = (f[4] & 1 == 0).then(|| pure_ack(f)).flatten();
                    if ack.is_some() {
                        ack_latency(relay, &relay.ack_host_us);
                    }
                    match ack.filter(|_| ack_quiet_us > 0) {
                        Some((ackno, flow)) => {
                            // 다른 연결의 ACK와는 합칠 수 없습니다: 잡아 둔 것을 먼저 보냅니다. 버리면 그
                            // 연결을 보내던 폰은 ACK를 기다리며 멈춥니다.
                            if let Some((d, rate, noack, _)) = pend.take_if(|p| p.3.1 != flow) {
                                relay.stats.ack_paced.fetch_add(1, Relaxed);
                                (released_ns, unanswered) = (now_ns(), pace.after > 0 && !noack);
                                ack_latency(relay, &relay.ack_air_us);
                                air(&mut pool, &d, rate, noack, ack_vht, true);
                            }
                            // 누적: 더 앞선 쪽을 남깁니다.
                            let newer = pend.as_ref().is_none_or(|p| ackno.wrapping_sub(p.3.0) as i32 >= 0);
                            if pend.is_some() {
                                relay.stats.ack_merged.fetch_add(1, Relaxed);
                            } else {
                                pend_since = now_ns();
                            }
                            if newer {
                                pend = Some((f.to_vec(), rate, noack, (ackno, flow)));
                            }
                        }
                        None => {
                            if let Some((d, rate, noack, _)) = pend.take() {
                                relay.stats.ack_paced.fetch_add(1, Relaxed);
                                (released_ns, unanswered) = (now_ns(), pace.after > 0 && !noack);
                                ack_latency(relay, &relay.ack_air_us);
                                air(&mut pool, &d, rate, noack, ack_vht, true);
                            }
                            if ack.is_some() {
                                ack_latency(relay, &relay.ack_air_us);
                            }
                            let dst: [u8; 6] = f[4..10].try_into().unwrap();
                            // 순수 ACK가 아닌 큰 QoS 데이터(TID 0, +HTC 없음, 아직 A-MSDU 아님)를 A-MSDU를
                            // 받는 Block Ack 합의 안의 유니캐스트 상대에게.
                            let mergeable = amsdu_max > 0
                                && relay.tx_ba
                                && ack.is_none()
                                && f.len() >= BULK
                                && f[0] == 0x88
                                && f[1] & 0x80 == 0
                                && dst[0] & 1 == 0
                                && f[24] & 0x8f == 0
                                && relay.amsdu_ok(&dst);
                            if mergeable {
                                // 서브프레임: DA, SA, 길이(빅 엔디언), 페이로드, 다음 것 앞은 4바이트 경계.
                                let payload = &f[26..];
                                let fits = merge.as_ref().is_some_and(|(m, d, k, ..)| {
                                    *d == dst && *k < 8 && 26 + (m.len() - 26).next_multiple_of(4) + 14 + payload.len() <= amsdu_max
                                });
                                if fits {
                                    let m = merge.as_mut().unwrap();
                                    while !(m.0.len() - 26).is_multiple_of(4) {
                                        m.0.push(0);
                                    }
                                    m.0.extend_from_slice(&f[4..16]);
                                    m.0.extend_from_slice(&(payload.len() as u16).to_be_bytes());
                                    m.0.extend_from_slice(payload);
                                    m.2 += 1;
                                } else {
                                    if let Some((d, r, na)) = merge.take().map(merged) {
                                        air(&mut pool, &d, r, na, vht, false);
                                    }
                                    let mut m = Vec::with_capacity(amsdu_max);
                                    m.extend_from_slice(&f[..26]);
                                    m[24] |= 0x80;
                                    m.extend_from_slice(&f[4..16]);
                                    m.extend_from_slice(&(payload.len() as u16).to_be_bytes());
                                    m.extend_from_slice(payload);
                                    merge = Some((m, dst, 1, rate, noack));
                                }
                            } else {
                                if let Some((d, r, na)) = merge.take().map(merged) {
                                    air(&mut pool, &d, r, na, vht, false);
                                }
                                air(&mut pool, f, rate, noack, vht, false);
                            }
                        }
                    }
                }
                // 이미 기다리는 프레임은 이번 묶음에 합쳐 무선이 한꺼번에 받게 합니다.
                if pool.len() < BATCH && pending(&relay.sock) {
                    continue;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {}
            Err(_) => {}
        }
        if let Some((d, r, na)) = merge.take().map(merged) {
            air(&mut pool, &d, r, na, vht, false);
        }
        flush(&mut pool);
    }
    flush(&mut pool);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_tcp_ack_waits_in_the_chip() {
        const US: i64 = 1000;
        let pace = AckPace {
            after: 60 * US,
            quiet: 1000 * US,
            hold: 6000 * US,
        };
        let t = AckTimes {
            since: 1000 * US,
            sent: 500 * US,
            unanswered: false,
            data_end: 900 * US,
            last_rx: 1000 * US,
        };
        // 데이터 PPDU가 끝난 뒤 곧. PPDU의 끝을 모르는 칩은 조용해질 때.
        assert_eq!(pace.due(&t), 960 * US);
        assert_eq!(AckPace { after: 0, ..pace }.due(&t), 2000 * US);
        // 넘긴 뒤 끝난 데이터 PPDU가 없으면 조용해질 때, 프레임이 이어지면 잡아 두는 한도까지.
        let t = AckTimes { data_end: 400 * US, ..t };
        assert_eq!(pace.due(&t), 2000 * US);
        let t = AckTimes { last_rx: 9000 * US, ..t };
        assert_eq!(pace.due(&t), 7000 * US);
        // 앞의 것에 답이 없는 동안은 넘기지 않지만, 끝없이 기다리지도 않습니다.
        let t = AckTimes {
            unanswered: true,
            data_end: 900 * US,
            ..t
        };
        assert_eq!(pace.due(&t), 500 * US + AckPace::ANSWER);
    }

    const OURS: [u8; 6] = [2, 0, 0, 0, 0, 1];
    const PHONE: [u8; 6] = [0xaa, 1, 2, 3, 4, 5];

    /// 중계기와, 호스트에 올라온 프레임들의 순서 번호를 읽는 소켓.
    fn relay() -> (Relay, UdpSocket) {
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        host.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let relay = Relay {
            peer: Mutex::new(Some(host.local_addr().unwrap())),
            tx_ba: true,
            ..Relay::idle(OURS, sock, 149)
        };
        (relay, host)
    }

    #[test]
    fn a_weaker_rate_is_said_once_for_data_and_acks() {
        let (relay, _host) = relay();
        let (data, ack) = (Vht::new(2, 7), Vht::new(2, 5));
        assert!(!relay.step_changed(PHONE, data, 0), "the usual rate isn't news");
        // 데이터만 느려지고 ACK는 그대로: 번갈아 보내도 한 번만.
        let said = (0..10).filter(|i| relay.step_changed(PHONE, if i % 2 == 0 { data } else { ack }, usize::from(i % 2 == 0)));
        assert_eq!(said.count(), 1);
        assert!(relay.step_changed(PHONE, data, 0), "back to the usual rate");
    }

    #[test]
    fn rates_step_down_earlier_when_we_send_weaker() {
        let first = (50.0, Vht::new(2, 5));
        let steps = |weaker: fn(Vht) -> f32| {
            let steps = rate_steps(first, Vht::new(2, 7), weaker);
            steps.iter().map(|(below, v)| (*below, v.nss, v.mcs)).collect::<Vec<_>>()
        };
        let usual = [(50.0, 2, 5), (40.0, 2, 3), (32.0, 2, 1), (26.0, 1, 1)];
        assert_eq!(steps(|_| 0.0), usual, "149 and the RTL8912AU");
        // 이슈 2의 어댑터가 44에서: 2스트림은 6 dB, 1스트림은 3 dB 약합니다.
        let weaker = steps(|v| if v.nss == 2 { 6.0 } else { 3.0 });
        assert_eq!(weaker, [(56.0, 2, 5), (46.0, 2, 3), (38.0, 2, 1), (32.0, 1, 1), (23.0, 1, 0)]);
    }

    fn numbered(sn: u16) -> [u8; 2] {
        sn.to_le_bytes()
    }

    /// 지금까지 호스트로 간 것 (2바이트씩).
    fn up(relay: &Relay, host: &UdpSocket) -> Vec<u16> {
        relay.flush_up();
        let mut buf = [0u8; 4096];
        match host.recv(&mut buf) {
            Ok(n) => buf[..n].as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect(),
            Err(_) => Vec::new(),
        }
    }

    #[test]
    fn a_session_outlives_the_crowd() {
        let mut t = BaTable::default();
        let p = t.peer(&PHONE);
        (p.up, p.next_sn) = (true, 700);
        // 사람이 많은 곳: 한도보다 많은 기기가 지나가는 동안 폰에는 계속 보냅니다.
        for i in 0..500u16 {
            let [a, b] = i.to_be_bytes();
            t.peer(&[2, 9, 9, 9, a, b]);
            assert!(t.peer(&PHONE).up, "lost after {i} others");
        }
        assert_eq!(t.peer(&PHONE).next_sn, 700);
        assert_eq!(t.0.len(), BA_PEERS);
        assert!(t.known(&[2, 8, 8, 8, 8, 8]).is_none());
    }

    #[test]
    fn frames_come_up_in_order_once() {
        let (r, host) = relay();
        let now = Instant::now();
        for sn in [10, 12, 13, 11, 12, 14] {
            r.ro_input(&numbered(sn), &PHONE, 0, sn, now);
        }
        assert_eq!(up(&r, &host), [10, 11, 12, 13, 14]);
    }

    /// 폰이 보낸 QoS 데이터 하나. 같은 번호가 count번 오면 첫 번 말고는 재전송입니다.
    fn heard_again(r: &Relay, sn: u16, count: u32) {
        let mut f = [0u8; 40];
        f[0] = 0x88;
        f[4..10].copy_from_slice(&OURS);
        f[10..16].copy_from_slice(&PHONE);
        f[22..24].copy_from_slice(&(sn << 4).to_le_bytes());
        for i in 0..count {
            f[1] = if i == 0 { 0 } else { 0x08 };
            r.check_answered(&f);
        }
    }

    #[test]
    fn only_a_deaf_adapter_is_brought_up_again() {
        let restarts = |r: &Relay| r.restart.load(Relaxed);
        let (r, _host) = relay();
        r.peers.lock().unwrap().insert(PHONE, (60.0, Instant::now()));
        // 채널을 옮기는 순간에 걸린 몇 프레임만 거듭 왔고 나머지는 한 번에 닿았습니다.
        for sn in 0..470 {
            heard_again(&r, sn, 1);
        }
        for sn in 470..480 {
            heard_again(&r, sn, 8);
        }
        assert!(!restarts(&r));
        // 응답이 닿지 않습니다: 모든 프레임이 거듭 옵니다.
        *r.answers.lock().unwrap() = AnswerWindow::new();
        for sn in 480..483 {
            assert!(!restarts(&r));
            heard_again(&r, sn, 8);
        }
        assert!(restarts(&r));
    }

    #[test]
    fn a_block_ack_request_moves_the_window() {
        let (r, host) = relay();
        let now = Instant::now();
        for sn in [10, 12, 13] {
            r.ro_input(&numbered(sn), &PHONE, 0, sn, now);
        }
        assert_eq!(up(&r, &host), [10]);
        // iPhone이 11을 포기했습니다: 20바이트짜리 BAR.
        let bar = bar_frame(&OURS, &PHONE, 12);
        assert_eq!(bar.len(), 20);
        r.on_rx(&frame(&bar));
        assert_eq!(up(&r, &host), [12, 13]);
    }

    #[test]
    fn a_new_session_starts_at_its_own_number() {
        let (r, host) = relay();
        let now = Instant::now();
        for sn in 0..100 {
            r.ro_input(&numbered(sn), &PHONE, 0, sn, now);
        }
        assert_eq!(up(&r, &host).len(), 100);
        // 같은 상대가 0부터 다시: 옛 세션의 0-99와 헷갈리지 않고 모두, 차례로.
        r.ro_session(&PHONE, 0, 0, now + Duration::from_millis(300));
        for sn in [1, 0, 2, 3] {
            r.ro_input(&numbered(sn), &PHONE, 0, sn, now + Duration::from_millis(301));
        }
        assert_eq!(up(&r, &host), [0, 1, 2, 3]);
        // 재전송된 같은 요청은 나아가던 세션을 되돌리지 않습니다.
        r.ro_session(&PHONE, 0, 0, now + Duration::from_millis(302));
        r.ro_input(&numbered(4), &PHONE, 0, 4, now + Duration::from_millis(303));
        assert_eq!(up(&r, &host), [4]);
    }

    #[test]
    fn strangers_do_not_pile_up() {
        let (r, _host) = relay();
        let now = Instant::now();
        r.ro_input(&numbered(5), &PHONE, 0, 5, now);
        for i in 0..5000u16 {
            let [a, b] = i.to_be_bytes();
            let later = now + Duration::from_micros(i as u64);
            r.ro_input(&numbered(1), &[2, 7, 7, 7, a, b], 0, 1, later);
            r.ro_input(&numbered(6 + i % 4000), &PHONE, 0, 6 + i % 4000, later);
        }
        let map = r.ro.lock().unwrap();
        assert!(map.len() <= RO_MAX && map.contains_key(&ro_key(&PHONE, 0)));
        drop(map);
        r.forget_quiet(now + Duration::from_secs(60));
        assert!(r.ro.lock().unwrap().is_empty());
    }

    fn frame(data: &[u8]) -> RxFrame<'_> {
        RxFrame {
            data,
            crc_err: false,
            icv_err: false,
            rate: 4,
            ppdu_cnt: 1,
            ampdu_end: false,
            dropped: None,
            phy: None,
            tsf_low: 0,
        }
    }

    /// 짧거나 엉터리인 프레임은 무엇이든 조용히 지나갑니다.
    #[test]
    fn any_frame_is_survivable() {
        let (r, _host) = relay();
        let mut x = 0x9e37_79b9u32;
        for len in 0..80usize {
            for fc in 0..=255u8 {
                let mut f: Vec<u8> = (0..len)
                    .map(|_| {
                        x ^= x << 13;
                        x ^= x >> 17;
                        x ^= x << 5;
                        x as u8
                    })
                    .collect();
                if len > 0 {
                    f[0] = fc;
                }
                if len >= 10 {
                    f[4..10].copy_from_slice(&OURS);
                }
                if len >= 16 {
                    f[10] &= !1;
                }
                if len >= 26 {
                    f[24] = [3, f[24]][(x & 1) as usize];
                }
                r.on_rx(&frame(&f));
                let _ = pure_ack(&f);
            }
        }
    }

    /// AWDL 데이터의 MSDU: 포트에서 포트로 가는 TCP.
    fn tcp(ports: [u8; 4], ack: u32, flags: u8, payload: usize) -> Vec<u8> {
        let mut m = vec![0xaa, 0xaa, 0x03, 0x00, 0x17, 0xf2, 0x08, 0x00, 0, 0, 0, 0, 0, 0, 0x86, 0xdd];
        let mut ip = [0u8; 40];
        ip[4..6].copy_from_slice(&(20 + payload as u16).to_be_bytes());
        ip[6] = 6;
        m.extend(ip);
        let mut t = [0u8; 20];
        t[..4].copy_from_slice(&ports);
        t[8..12].copy_from_slice(&ack.to_be_bytes());
        t[12] = 5 << 4;
        t[13] = flags;
        m.extend(t);
        m.extend(vec![0; payload]);
        m
    }

    fn qos(msdus: &[Vec<u8>]) -> Vec<u8> {
        let mut f = vec![0u8; 26];
        f[0] = 0x88;
        f[4..10].copy_from_slice(&PHONE);
        if let [one] = msdus {
            f.extend(one);
            return f;
        }
        f[24] |= 0x80;
        for m in msdus {
            while !(f.len() - 26).is_multiple_of(4) {
                f.push(0);
            }
            f.extend([0u8; 12]);
            f.extend((m.len() as u16).to_be_bytes());
            f.extend(m);
        }
        f
    }

    #[test]
    fn only_acks_of_one_connection_are_merged() {
        let (a, b) = ([0x22, 0x43, 1, 1], [0x22, 0x43, 2, 2]);
        const ACK: u8 = 0x10;
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK, 0)])), Some((7, (PHONE, a))));
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK, 0), tcp(a, 9, ACK, 0)])), Some((9, (PHONE, a))));
        // 다른 연결의 ACK나 데이터가 함께 있으면 버려도 되는 프레임이 아닙니다.
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK, 0), tcp(b, 9, ACK, 0)])), None);
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK, 0), tcp(a, 7, ACK, 100)])), None);
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK, 100)])), None);
        assert_eq!(pure_ack(&qos(&[tcp(a, 7, ACK | 1, 0)])), None);
    }
}
