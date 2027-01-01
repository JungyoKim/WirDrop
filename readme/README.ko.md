<div align="center">

<img src="../assets/banner.png" alt="WirDrop" width="600">

### Windows 11에서 쓰는 AirDrop

파일 탐색기에서 iPhone과 iPad로 파일을 보내고, iPhone 공유 시트에서 보낸 파일을 PC로 받습니다.<br>
따로 여는 창 없이 트레이 아이콘, 오른쪽 클릭 메뉴, 화면 가장자리의 Dynamic Island로 씁니다.

[![최신 릴리스](https://img.shields.io/github/v/release/JungyoKim/WirDrop?label=release)](https://github.com/JungyoKim/WirDrop/releases/latest)
[![CI](https://github.com/JungyoKim/WirDrop/actions/workflows/ci.yml/badge.svg)](https://github.com/JungyoKim/WirDrop/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](../LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)

<a href="https://github.com/JungyoKim/WirDrop/releases/latest"><img src="https://img.shields.io/badge/Windows%EC%9A%A9_%EB%8B%A4%EC%9A%B4%EB%A1%9C%EB%93%9C-0078D4?style=for-the-badge" alt="Windows용 다운로드" height="38"></a>

[English](../README.md) · **한국어**

</div>

<table>
<tr>
<td width="40%">
<h3>한 번에 받기</h3>
iPhone이 이 PC로 공유하면 화면 가장자리에서 카드가 흘러나옵니다. 내 기기와 항상 수락으로 정한
사람은 묻지 않고 바로 받습니다. 받은 것은 클립보드에도 올라가, Ctrl+V로 대화창이나 문서에 바로
붙여 넣을 수 있습니다.
</td>
<td><img src="../assets/screenshots/ko/receive.png" alt="아일랜드의 AirDrop 받기 요청"></td>
</tr>
<tr>
<td>
<h3>탐색기에서 보내기</h3>
파일이나 폴더를 오른쪽 클릭해 <b>AirDrop</b>을 고르고 iPhone이나 iPad를 누르세요. 기기는 찾는
대로 목록에 나타나고 사라집니다. 복사해 둔 링크, 그림, 글자는 트레이 메뉴의 <b>클립보드
보내기</b>로 보냅니다.
</td>
<td><img src="../assets/screenshots/ko/send.png" alt="탐색기 메뉴의 AirDrop과 기기 목록"></td>
</tr>
<tr>
<td>
<h3>진행 상황 한눈에</h3>
보내고 받는 동안 속도와 남은 시간을 보여 주고, 방해되지 않게 작은 알약으로 줄어듭니다. 정지
버튼으로 언제든 멈춥니다.
</td>
<td><img src="../assets/screenshots/ko/progress.png" alt="보내는 중, 작은 알약, 보낸 뒤"></td>
</tr>
<tr>
<td>
<h3>메뉴 하나로 모든 설정</h3>
누가 보낼 수 있는지, 받은 파일이 갈 폴더, iPhone에 보이는 이 PC의 모습, 아일랜드가 뜨는 자리까지
트레이 아이콘에서 정합니다.
</td>
<td><img src="../assets/screenshots/ko/menu.png" alt="트레이 메뉴"></td>
</tr>
<tr>
<td>
<h3>원하면 Apple ID로</h3>
아일랜드에서 로그인하면 이 PC가 내 기기로 보이고, Mac처럼 연락처만 받기를 쓸 수 있습니다.
로그인은 선택이고 암호는 저장하지 않습니다.
</td>
<td><img src="../assets/screenshots/ko/apple-id.png" alt="아일랜드에서 Apple ID 로그인"></td>
</tr>
</table>

## 필요한 것

- Bluetooth가 있는 Windows 11 PC (64비트 Intel 또는 AMD)
- USB 무선 랜카드: **ipTIME BE6500UA** 또는 **TP-Link Archer T3U Nano**. 꽂혀 있는 동안
  WirDrop의 AirDrop 전용 무선이 되므로, 인터넷은 평소 쓰던 Wi-Fi로 그대로 합니다. 랜카드 자체
  드라이버는 설치하지 않아도 됩니다.
- AirDrop을 쓰는 iPhone이나 iPad

## 시작하기

1. [Releases](https://github.com/JungyoKim/WirDrop/releases/latest)에서 **WirDrop-Setup**을 받아
   실행합니다. 관리자 권한을 한 번 묻습니다. 아직 코드 서명이 없어 SmartScreen이 먼저 경고할 수
   있으니 **추가 정보**, **실행**을 차례로 누르세요.
2. 랜카드를 꽂습니다. 준비되면 트레이 아이콘이 파란색이 됩니다.
3. iPhone에서 **공유**, **AirDrop**을 누르고 이 PC를 고릅니다. PC에서 보낼 때는 파일을 오른쪽
   클릭해 **AirDrop**을 고릅니다.

화면 문구는 Windows 표시 언어를 따릅니다: 한국어, 영어, 일본어, 중국어(간체, 번체), 독일어,
프랑스어, 스페인어가 있습니다.

업데이트는 보내거나 받는 중이 아닐 때 알아서 설치됩니다. 트레이 메뉴에 지금 버전이 보이고, 새 버전이
기다리고 있거나 설치되는 중이면 그것도 보입니다.

<details>
<summary><b>왜 USB 어댑터가 필요한가요?</b></summary>

AirDrop은 Apple 고유의 Wi-Fi 링크인 AWDL로 동작하는데, Windows의 Wi-Fi 드라이버는 이를 지원하지
않습니다. WirDrop은 일반 앱에서 Windows 내장 WinUSB 드라이버를 거쳐 랜카드를 직접 다룹니다. 더하는
커널 드라이버는 WireGuard의 가상 네트워크 어댑터인 [Wintun](https://www.wintun.net) 하나이고,
서명되어 있어 Secure Boot도 켠 채로 씁니다. WirDrop을 제거하면 USB 어댑터는 다시 Windows가 씁니다.
</details>

<details>
<summary><b>얼마나 빠른가요?</b></summary>

BE6500UA는 가까이 있는 iPhone 17 Pro에서 1.26 GB 영상을 6 GHz로 받을 때 조건이 가장 좋으면 약
10초(120 MB/s)가 걸립니다. 6 GHz를 쓸 수 없는 곳에서는 약 20초(64 MB/s)입니다. 보내는 데는 약
17초(75 MB/s)가 걸립니다. T3U Nano로는 80 MB 영상이 양방향 모두 약 3초(22~26 MB/s)입니다.

AirDrop이 채널 149를 쓰는 한국에서 잰 값입니다. iPhone은 같은 방에 두세요. 옆방에서는 큰 파일이
중간에 끊겼습니다. [동작 원리](../docs/ko/how-it-works.md#속도)를 보세요.
</details>

<details>
<summary><b>Apple ID로 로그인해도 안전한가요?</b></summary>

WirDrop은 Mac과 같은 방식으로 로그인하고, AirDrop 인증서를 갱신하는 세션만 Windows 계정용으로
보호해 보관합니다. 암호는 저장하지 않습니다. 로그인은 선택이며, 로그인하지 않아도 iPhone이 모든
사람으로 받기일 때는 PC가 보입니다. [Apple ID](../docs/ko/how-it-works.md#apple-id)를 보세요.
</details>

<details>
<summary><b>키보드나 화면 읽기 프로그램으로 쓸 수 있나요?</b></summary>

아일랜드가 떠 있을 때 **Win+Alt+A**를 누르면 버튼으로 이동합니다. Tab이나 화살표로 고르고, Enter나
Space로 누르고, Esc로 돌아갑니다. 화면 읽기 프로그램은 UI Automation으로 아일랜드를 읽습니다.
</details>

<details>
<summary><b>여러 사람이 PC를 같이 써도 되나요?</b></summary>

네. Mac에서 사용자마다 Apple ID가 있는 것처럼 각자 Apple ID를 더할 수 있습니다. 어느 폰에서든 PC는
한 번만 보입니다. 주인의 폰에는 내 기기로, 다른 사람에게는 이름으로 보입니다.
</details>

<details>
<summary><b>잘 안 될 때는 무엇을 보내면 되나요?</b></summary>

트레이 메뉴에서 **로그 모으기**를 고르세요. 바탕 화면에 `WirDrop-logs.zip`이 생깁니다. 이름과 주소,
파일 이름은 가려져 있고 Apple ID 로그인 정보는 들어 있지 않습니다. WirDrop이 어디로 보내지는 않으니,
열어 본 뒤 [이슈](https://github.com/JungyoKim/WirDrop/issues)에 붙여 주세요.
</details>

## 더 알아보기

- [모든 화면](../docs/ko/screens.md): WirDrop이 보여 주는 모든 카드와 메뉴
- [동작 원리](../docs/ko/how-it-works.md): AirDrop 링크, Apple ID 로그인, 속도와 한계
- [빌드하기](../docs/ko/building.md): 소스에서 빌드, 릴리스, 점검, 라이선스
- [개인정보처리방침](../docs/ko/privacy.md): PC에 남는 것, 그리고 Apple과 GitHub, 주변 기기가 받는 것

> WirDrop은 Apple과 관계가 없으며 Apple의 승인을 받지 않았습니다. AirDrop은 Apple Inc.의
> 상표입니다. WirDrop은 실험 단계의 프로젝트이며, iOS와 macOS용 USB 전송 앱인 WireDrop과도 관계가
> 없습니다.

## 감사

AWDL과 AirDrop은 t4t5의 [owly](https://github.com/t4t5/owly)가 구현했고,
[omdrop-windows](https://github.com/ZyphrZero/omdrop-windows)가 처음 Windows로 옮겼습니다. 무선
드라이버는 Linux [rtw89](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw89)와
[rtw88](https://github.com/torvalds/linux/tree/master/drivers/net/wireless/realtek/rtw88)에서
옮겼고, OpenIPC의 [devourer](https://github.com/OpenIPC/devourer)가 사용자 모드 Realtek 드라이버가
가능함을 보여 주었습니다. 네트워크는 [Wintun](https://www.wintun.net)이 맡고, 트레이 메뉴는
[TranslucentTB](https://github.com/TranslucentTB/TranslucentTB)를 본보기로 삼았습니다. 이 모두는
[Open Wireless Link](https://owlink.org) 프로젝트의 AWDL과 AirDrop 분석 위에 서 있고, Apple ID
로그인은 AltServer, SideStore, pypush 등이 공개한 연구를 따릅니다.

## 라이선스

MIT입니다. [LICENSE](../LICENSE)를 보세요. 무선 드라이버에는 rtw88과 rtw89의 BSD-3-Clause
코드와 자체 라이선스의 Realtek 펌웨어가 함께 들어 있습니다.
[crates/radio/NOTICE.md](../crates/radio/NOTICE.md)를 보세요. 메뉴의 치수와 색은 Microsoft의
WinUI(MIT)에서 옮겼습니다([crates/menu/NOTICE.md](../crates/menu/NOTICE.md)). 함께 설치되는 `wintun.dll`에는
[WireGuard의 라이선스](https://git.zx2c4.com/wintun/tree/prebuilt-binaries-license.txt)가 적용됩니다.
