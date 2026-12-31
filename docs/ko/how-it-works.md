# WirDrop의 동작 원리

[← README로 돌아가기](../../readme/README.ko.md) · [English](../how-it-works.md)

AirDrop은 두 층으로 되어 있습니다. 아래에는 Apple 기기끼리 맺는 Wi-Fi 링크인 AWDL(Apple Wireless
Direct Link)이 있어, 기기들이 원래 채널과 공용 채널을 오갑니다. 그 위에서 Bluetooth LE 광고로 주변
기기를 깨우고, mDNS로 찾고, HTTPS(기기마다 Apple이 발급한 인증서를 쓰는 TLS)로 묻고 보냅니다.
Windows의 Wi-Fi 드라이버는 AWDL을 할 수 없어서 WirDrop은 자체 무선을 씁니다.

## 구성

```mermaid
flowchart LR
    phone[iPhone] <-- "AWDL, 5 GHz 채널 149나 44,<br/>큰 파일은 6 GHz 채널 17" --> nano["BE6500UA 또는 T3U Nano"]
    nano <-- "USB (WinUSB)" --> usbfwd["usbfwd (wirdrop-radio)<br/>RTL8912AU와 RTL8812BU 드라이버: 하드웨어 ACK와<br/>Block Ack, A-MPDU, 수신 재정렬, TCP ACK 조절"]
    usbfwd <-- "루프백 UDP" --> node["owly-awdl<br/>AWDL 노드"]
    node <-- "IPv6" --> awdl0["Wintun 어댑터 awdl0"]
    awdl0 <--> tcp["Windows TCP/IP"]
    tcp <--> app["owly-airdrop<br/>mDNS, TLS, /Discover /Ask /Upload"]
```

- **usbfwd**(`crates/radio`)는 WirDrop의 사용자 모드 드라이버 wirdrop-radio로 랜카드를 다룹니다.
  Realtek 칩 두 가지를 지원합니다: ipTIME BE6500UA의 RTL8912AU(USB `0BDA:8912`)와 TP-Link
  Archer T3U Nano의 RTL8812BU(USB `2357:012E`). Windows 내장 WinUSB 드라이버와 이야기하므로
  이 드라이버는 커널에서 돌지 않고 Secure Boot도 켠 채로 씁니다. 칩 초기화는 Linux
  [rtw89](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw89)와
  [rtw88](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw88)에서
  BSD-3-Clause로 옮겼고, Realtek의 재배포 가능한 펌웨어를 씁니다. BE6500UA는 꽂으면 먼저 Realtek
  Windows 드라이버가 든 가상 CD로 나타나는데, WirDrop이 이를 꺼내 무선 랜카드로 다시 잡히게 합니다.
  두 랜카드가 모두 꽂혀 있으면 BE6500UA를 씁니다.
- **wirdrop**(`crates/wirdrop`)은 [owly](https://github.com/t4t5/owly)의 AWDL 노드를 그 무선과
  awdl0이라는 [Wintun](https://www.wintun.net) 어댑터 사이에서 돌리고, 그렇게 생긴 IPv6 링크
  위에서 owly의 AirDrop 보내기와 받기를 돌립니다.
- **WirDrop.exe**(`crates/app`)는 트레이 앱, 엔진, 업데이트를 맡습니다. 엔진은 WirDropEngine
  서비스에서 돌기 때문에 시작할 때마다 관리자 권한을 묻지 않습니다. 서비스의 권한은 꼭 필요한
  곳에만 씁니다: 무선 랜카드, awdl0, 방화벽 규칙, Bluetooth 광고, 트레이 앱과의 연결, 업데이트
  설치. 파일은 로그인한 사용자의 권한으로 읽고 씁니다
  (`crates/wirdrop/src/rights.rs`).
- **아일랜드**(`crates/island`)는 Windows.UI.Composition과 Direct2D로 카드를 그립니다. 윤곽은
  합성기의 애니메이션이고 내용은 바뀔 때만 다시 그리므로, 움직이는 동안에도 거의 자원을 쓰지
  않습니다. 글꼴은 Pretendard, 아이콘은 Framework7 Icons입니다.
- **메뉴**(`crates/menu`)는 트레이 아이콘과 기기 목록의 메뉴입니다. 모양과 동작은 WinUI 3의
  메뉴와 같지만 아일랜드처럼 WirDrop이 직접 그립니다. 치수와 색, 움직이는 시간은 WinUI의 소스에서
  옮기고 실제 WinUI 메뉴와 픽셀로 견주었습니다. WinUI 3를 쓰면 125 MB짜리 Windows App Runtime을
  설치해야 하고 메뉴 하나에 메모리 65 MB를 쥐지만, 이 메뉴는 따로 설치할 것이 없고 열려 있는
  동안에도 12 MB쯤만 씁니다.
- **파일 탐색기 메뉴**의 AirDrop 항목은 작은 DLL(`crates/shell`)이 넣습니다.

## Apple ID

Apple ID가 없으면 iPhone은 모든 사람(10분)으로 받기일 때만 PC를 봅니다. 트레이 메뉴의 Apple ID에서
Apple ID로 로그인하면 Mac과 같은 방식으로 AirDrop 신원을 받습니다.

1. 암호로 Apple에 로그인하고, 계정이 요구하면 확인 코드를 넣습니다.
2. Apple(aidc.apple.com)에서 AirDrop 인증서를 받습니다.
3. iPhone이 서로 아는 사이인지 확인할 수 있도록 iCloud 연락처의 해시를 만듭니다.

암호는 저장하지 않습니다. 로그인으로 생긴 세션이 인증서는 만료 전에, 그 기록은 일주일마다
갱신합니다. 그래서 Apple이 더는 받지 않는 로그인은 기록이 끝나기 몇 주 전에 드러납니다. 이 세션은
Windows 계정용으로 보호(DPAPI)해 둡니다. Apple 서버는 요청마다 기기의 보증을 요구하는데, 이것은
iCloud for Windows의 구성 요소가 만듭니다. WirDrop은 첫 로그인 때 이를 Apple에서 받아(약 160 MB)
iCloud를 설치하지 않고 풀어서 씁니다.

iCloud for Windows나 iTunes를 한 번도 켠 적 없는 PC는 Apple에 기기로 등록되어 있지 않아, 그 구성
요소가 보증을 만들지 못합니다. WirDrop은 첫 로그인 전에 그 두 프로그램과 같은 방식으로 한 번
등록합니다: Apple이 질문을 보내면 iCloud의 코드가 답하고, Apple이 이 PC를 기록합니다. 암호는 쓰지
않고, 이미 등록된 PC는 그대로 둡니다. Apple은 로그인마다 그때 등록된 PC에 묶으므로, 다시 등록하면
이 PC의 로그인이 모두 끊깁니다. 그래서 그 구성 요소가 등록되지 않은 PC라고 답할 때, 로그인하는
중에만 등록하고 갱신 중에는 하지 않습니다. 로그인마다 만들 때의 기기 ID도 함께 간직합니다.

PC를 같이 쓰는 사람마다 Apple ID를 하나씩 더할 수 있습니다. Mac에서 사용자마다 Apple ID가 있는 것과
같습니다. 어느 폰에서든 PC는 한 번만 보입니다. 주인의 폰에는 내 기기로, 다른 사람에게는 이름으로
보입니다.

## 채널

Apple 기기들이 AirDrop으로 만나는 채널은 나라에 따라 149이거나 44입니다. 149가 막힌 곳(사우디아라비아,
일본)과 약하게만 허용되는 곳(유럽 대부분)에서는 44를 씁니다. WirDrop은 Windows 설정의 국가 또는
지역으로 하나를 고르고, 기기가 들린 채널을 기억합니다. 기기를 찾는 동안 아무도 들리지 않으면 다른
채널도 잠시 들어 보므로, Windows의 지역이 실제 나라와 달라도 맞는 채널을 찾습니다.

## 속도

iPhone 17 Pro와 BE6500UA로 1.26 GB 영상을 주고받았을 때입니다. 양방향 모두 Wi-Fi 6(HE, 2스트림)를
씁니다:

| 방향 | 걸린 시간 |
|---|---|
| iPhone → PC, 가까이, 6 GHz | 9.2~12.2초 (103~136 MB/s) |
| iPhone → PC, 5 m, 6 GHz | 17초 (73 MB/s) |
| iPhone → PC, 1 m, 149번만 | 19~21초 (60~67 MB/s) |
| PC → iPhone, 1 m | 15.7~20.5초 (61~80 MB/s, 대개 67~79), iPhone은 1초 안에 수락 |

가까이서 6 GHz로 잰 값은 조건이 가장 좋을 때입니다. iPhone이 붙은 Wi-Fi도 149번이었습니다. 그
Wi-Fi가 161번이면 iPhone이 전송 시간의 일부를 거기에 쓰는데, 이때 시험 버전으로 15~17초(74, 83
MB/s)가 걸렸습니다. 지금은 WirDrop도 161번으로 따라가지만, 그 속도는 아직 재지 않았습니다.

149번에서 WirDrop(usbfwd와 엔진을 합쳐)은 받을 때 CPU 코어 하나의 70~85%, 보낼 때 20~30%를
썼습니다. 작업 관리자에서는 24스레드 CPU의 약 3%와 1%로 보입니다. 0.2.12가 50~58 MB/s로 받을 때 잰
값이고, 더 많이 들어오는 6 GHz에서는 재지 않았습니다.

T3U Nano로 80 MB(79.75 MB) 영상을 주고받았을 때:

| 방향 | WirDrop | 처음 동작한 버전 |
|---|---|---|
| iPhone → PC | 3.1~3.6초 (22~26 MB/s) | 22초 |
| PC → iPhone | iPhone이 수락한 뒤 3.1~3.3초 (24~26 MB/s) | 14.1초 |

149번에서의 한계는 공용 채널입니다. iPhone은 전송 시간의 일부(우리 측정에서 65~90%)만 이 채널에
머물고, 자리를 비운 동안에는 아무것도 오가지 않습니다.

iPhone이 BE6500UA를 쓰는 PC로 큰 파일을 보내면, WirDrop이 6 GHz(17번, 160 MHz)로 옮기자고 하고
iPhone은 0.3초 안에 옮겨 갑니다. 그 뒤로는 둘이 6 GHz와 5 GHz 채널을 자리마다 오가므로(한 번에
3~4 ms) 다른 기기도 여전히 서로를 찾습니다. 6 GHz Wi-Fi가 있는 iPhone이어야 하고, 채널 149를 쓰는
나라이면서 공유기 없이 기기끼리 6 GHz를 쓸 수 있는 곳이어야 합니다. 한국과 미국은 되고 중국은 안
됩니다. 옮길지는 iPhone이 정하고, 신호가 약하면 149번에 남습니다. iPhone으로 보낼 때는 6 GHz를 쓰지
않습니다. 끄려면 WirDrop을 종료하고 `%LOCALAPPDATA%\WirDrop\settings.json`에 `"six_ghz": false`를
넣은 뒤 다시 켜세요.

Wi-Fi에 붙은 iPhone은 전송 중에도 일부 시간을 그 Wi-Fi의 채널에 씁니다. 그 채널이 149와 같은
80 MHz 안의 153, 157, 161이면, WirDrop은 전송하는 동안 그 시간마다 iPhone을 따라 그 채널로
갑니다(랜카드의 주 채널만 바꾸어 1 ms도 안 걸립니다). Wi-Fi가 153번인 iPhone 17 Pro와 T3U Nano로
1.26 GB 영상을 받는 데 173초(7.3 MB/s)가 51초(24.4 MB/s)로 줄었고, Wi-Fi가 149번일 때와 같았습니다.

BE6500UA에서는 다른 80 MHz에 있는 36, 40, 44, 48번으로도 따라갑니다. 이때는 옮기는 데 3 ms가
걸립니다. Wi-Fi가 36번인 iPhone과 1.26 GB 영상을 주고받았더니 받기는 52 MB/s, 보내기는 67 MB/s로,
Wi-Fi가 153번일 때와 비슷했습니다. 전송하는 동안 2초마다 따라가기를 켜고 꺼 보니, 받기는 켰을 때
50 MB/s, 껐을 때 38 MB/s였습니다. 이 값들과 아래 100번의 값은 0.3.0으로 쟀고, 그 뒤로 받기는 11~15%
빨라졌습니다.

레이더를 살펴야 하는 52~144번으로는 따라가지 않습니다. 그 가운데 100번에서 재 보니 따라갈 것도
없었습니다. Wi-Fi가 36번이나 153번일 때 iPhone이 그 채널에 두던 자리가 100번에서는 비어 있었고,
그동안 iPhone은 AirDrop을 하지 않았습니다. 그래도 같은 영상을 37 MB/s로 받았습니다.

## 알려진 한계

- 랜카드 두 모델(BE6500UA, T3U Nano)과 5 GHz 채널 149를 쓰고, 전송 중에는 iPhone을 따라 153, 157,
  161도 씁니다. BE6500UA는 이때 36, 40, 44, 48도 씁니다. 채널 44를 쓰는 나라에서는 44와, 전송 중에
  36, 40, 48을 씁니다. 44의 T3U Nano는 일본의 한 사용자가 iPhone과 Mac으로 쓰고 있습니다. 이
  채널에서는 149보다 약하게 보내서, 몇 미터 떨어진 얇은 미닫이문 너머로 작은 파일은 갔지만 욕실에 둔
  iPhone으로 보낸 더 큰 파일은 끝까지 가지 못했습니다. BE6500UA는 44에서 아직 iPhone 없이만
  확인했습니다. 6 GHz는 한국에서 iPhone 17 Pro로만 확인했습니다.
- iPhone이 대체로 같은 방에 있어야 합니다. 옆방에서는 PC의 신호가 iPhone에 약하게 닿아, iPhone이
  12초 뒤 PC가 떠난 것으로 보고 전송을 끝냈습니다. 1.26 GB로 다섯 번 해 본 결과가 모두 같았습니다.
- 속도는 iPhone이 그 채널들에 머무는 시간에 달려 있고, 그 시간은 iPhone이 정합니다. Wi-Fi가 다른
  채널인 iPhone과는 149(또는 44)에 있을 때만 주고받습니다.
- 가끔 iPhone의 공유 시트를 다시 열어야 PC가 보입니다.
