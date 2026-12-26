//! 이 PC의 Bluetooth: 꺼져 있으면 받는 기기를 깨우는 광고(wirdrop::ble)가 나가지 않아, AirDrop이
//! 이미 깨어 있는 iPhone만 찾습니다. 엔진은 서비스라 사용자의 라디오를 바꿀 수 없으므로 트레이가 보고 켭니다.
//! 부르는 동안 막으니 따로 스레드에서 부르세요.
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::core::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bluetooth {
    On,
    Off,
    /// 이 PC에 Bluetooth가 없습니다.
    Missing,
}

pub fn state() -> Result<Bluetooth> {
    let states: Vec<RadioState> = radios()?.iter().map(Radio::State).collect::<Result<_>>()?;
    Ok(judge(&states))
}

/// 하나라도 켜져 있으면 켜진 것입니다. 모르는 상태를 꺼졌다고 하지는 않습니다.
fn judge(states: &[RadioState]) -> Bluetooth {
    if states.is_empty() {
        Bluetooth::Missing
    } else if states.iter().all(|s| matches!(*s, RadioState::Off | RadioState::Disabled)) {
        Bluetooth::Off
    } else {
        Bluetooth::On
    }
}

/// 켭니다. Windows가 허락하지 않았으면 false.
pub fn turn_on() -> Result<bool> {
    if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
        return Ok(false);
    }
    let mut on = false;
    for radio in radios()? {
        on |= radio.SetStateAsync(RadioState::On)?.join()? == RadioAccessStatus::Allowed;
    }
    Ok(on)
}

fn radios() -> Result<Vec<Radio>> {
    let all = Radio::GetRadiosAsync()?.join()?;
    Ok(all.into_iter().filter(|r| r.Kind() == Ok(RadioKind::Bluetooth)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_only_when_every_radio_is() {
        assert_eq!(judge(&[]), Bluetooth::Missing);
        assert_eq!(judge(&[RadioState::Off]), Bluetooth::Off);
        assert_eq!(judge(&[RadioState::Disabled]), Bluetooth::Off);
        assert_eq!(judge(&[RadioState::Off, RadioState::On]), Bluetooth::On);
        assert_eq!(judge(&[RadioState::Unknown]), Bluetooth::On);
    }

    /// 켜져 있을 때만 켜 봅니다: 이 PC의 Bluetooth를 바꾸지 않습니다.
    /// cargo test -p wirdrop-app this_pcs_radio -- --ignored --nocapture
    #[test]
    #[ignore = "asks this PC's Bluetooth"]
    fn this_pcs_radio() {
        let now = state().unwrap();
        eprintln!("Bluetooth: {now:?}");
        if now == Bluetooth::On {
            assert!(turn_on().unwrap(), "Windows doesn't let WirDrop turn it on");
        }
    }
}
