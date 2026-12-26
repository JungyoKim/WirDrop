//! 아일랜드에 띄우는 카드들입니다. 한 전송은 받기 요청부터 끝까지 태그 하나(recv-{id}, send-{job})의
//! 카드로 보이고, 같은 태그의 새 카드가 앞의 카드를 바꿉니다. 카드의 버튼을 누르면 그 버튼의 인자
//! ("accept:3" 같은)가 허브로 갑니다 ([HubEvent::Pressed]).
use std::path::{Path, PathBuf};

use tokio::sync::mpsc::UnboundedSender;
use wirdrop_island::{Button, Card, Glyph, Handle, Island, Kind, Position, Progress, Tint};

use super::hub::HubEvent;
use super::rate;
use super::text::{describe, file_line, goods_line, names, reason_text, wants_to_share, worth_retrying};
use crate::ipc::{Goods, IncomingInfo, SendState};

pub struct Cards {
    island: Island,
}

impl Cards {
    /// 아일랜드를 at 자리에 띄울 준비를 합니다. 띄울 수 없으면 None이고, 그때는 트레이 아이콘의
    /// 메뉴가 대신 묻고 알립니다.
    pub fn start(events: UnboundedSender<HubEvent>, at: &str) -> Option<Cards> {
        let island = Island::start(move |args| {
            let _ = events.send(HubEvent::Pressed(args));
        })
        .map_err(|e| tracing::error!("no island: {e}"))
        .ok()?;
        island.place(Position::from_key(at).unwrap_or_default());
        Some(Cards { island })
    }

    pub fn remove(&self, tag: &str) {
        self.island.remove(tag);
    }

    /// 다른 스레드가 아일랜드로 물을 때 쓰는 손잡이 (로그인의 Apple ID, 암호, 확인 코드).
    pub fn handle(&self) -> Handle {
        self.island.handle()
    }

    /// 아일랜드를 key 자리로 옮기고, 그 자리에 한 번 띄워 보여 줍니다.
    pub fn place(&self, key: &str) {
        self.island.place(Position::from_key(key).unwrap_or_default());
        self.island.show(Card {
            tag: "island-at".into(),
            kind: Kind::Info,
            glyph: Some(Glyph::Info),
            title: t!("알림 위치", "Notification position").into(),
            detail: t!("알림이 여기에 나타납니다.", "Notifications appear here.").into(),
            brief: t!("알림 위치", "Notification position").into(),
            ..Card::default()
        });
    }

    /// 카드를 띄웁니다. 방해 금지 모드가 아니면 열릴 때 Windows 알림음을 냅니다.
    fn show(&self, card: Card) {
        self.island.show(Card {
            chime: !crate::win::do_not_disturb(),
            ..card
        });
    }

    /// 받기 요청을 묻습니다. 답할 때까지 떠 있습니다. "항상 수락"은 Apple ID를 증명한 사람에게만 있습니다.
    pub fn ask(&self, req: &IncomingInfo) {
        let id = req.id;
        let what = describe(&req.files);
        let size: u64 = req.files.iter().filter_map(|f| f.size).sum();
        let status = if size > 0 {
            format!("{} · {}", names(&req.files), crate::win::size(size))
        } else {
            names(&req.files)
        };
        let mut buttons = vec![Button::new(t!("거절", "Decline"), &format!("decline:{id}"), false)];
        if req.apple_id {
            buttons.push(Button::new(t!("항상 수락", "Always Accept"), &format!("always:{id}"), false));
        }
        buttons.push(Button::new(t!("수락", "Accept"), &format!("accept:{id}"), true));
        self.show(Card {
            tag: format!("recv-{id}"),
            kind: Kind::Ask,
            glyph: Some(Glyph::device(&req.model)),
            picture: req.icon.clone(),
            title: req.sender.clone(),
            detail: wants_to_share(&what),
            status,
            brief: req.sender.clone(),
            buttons,
            ..Card::default()
        });
    }

    /// 수락한 요청을 받는 중: 진행률과 멈춤 버튼이 있는 카드입니다.
    pub fn receiving(&self, req: &IncomingInfo) {
        let id = req.id;
        let total: u64 = req.files.iter().filter_map(|f| f.size).sum();
        self.show(Card {
            tag: format!("recv-{id}"),
            kind: Kind::Transfer,
            glyph: Some(Glyph::Receive),
            picture: req.icon.clone(),
            title: tf!("{sender}에서 받는 중", "Receiving from {sender}", sender = req.sender),
            detail: format!("{} · {}", describe(&req.files), names(&req.files)),
            brief: t!("받는 중", "Receiving").into(),
            progress: Some(rate::bar(0, total, None, t!("받는 중…", "Receiving…"))),
            launch: Some(format!("recvdir:{id}")),
            cancel: Some(format!("stop:{id}")),
            ..Card::default()
        });
    }

    pub fn receive_progress(&self, id: u64, progress: Progress) {
        self.island.progress(&format!("recv-{id}"), progress);
    }

    /// 다 받았습니다: 받은 곳을 여는 버튼이 있는 마지막 카드로 바뀝니다.
    pub fn received(&self, id: u64, sender: &str, paths: &[PathBuf], icon: Option<&Path>, summary: &str) {
        let tag = format!("recv-{id}");
        let Some(first) = paths.first() else {
            self.remove(&tag);
            return;
        };
        // 하나면 그 파일을, 여럿이면 담긴 폴더를 엽니다.
        let open = if paths.len() > 1 { first.parent().unwrap_or(first) } else { first };
        let reveal = first.display().to_string();
        self.show(Card {
            tag,
            kind: Kind::Result,
            glyph: Some(Glyph::Done),
            tint: Tint::Green,
            picture: if thumbnailable(first) {
                Some(first.clone())
            } else {
                icon.map(Path::to_path_buf)
            },
            title: tf!("{sender}에서 받았습니다", "Received from {sender}", sender),
            detail: file_line(paths),
            status: summary.to_string(),
            brief: t!("받았습니다", "Received").into(),
            buttons: vec![
                Button::new(t!("열기", "Open"), &format!("open:{}", open.display()), true),
                Button::new(t!("폴더 열기", "Show in Folder"), &format!("reveal:{reveal}"), false),
            ],
            launch: Some(format!("reveal:{reveal}")),
            ..Card::default()
        });
    }

    /// 받다가 끊겼습니다.
    pub fn receive_failed(&self, id: u64, req: Option<&IncomingInfo>, sender: &str, reason: &str) {
        self.show(Card {
            tag: format!("recv-{id}"),
            kind: Kind::Result,
            glyph: Some(Glyph::Failed),
            tint: Tint::Red,
            title: tf!("{sender}에서 받지 못했습니다", "Couldn't receive from {sender}", sender),
            detail: req.map(|r| format!("{} · {}", describe(&r.files), names(&r.files))).unwrap_or_default(),
            status: reason_text(reason),
            brief: t!("받지 못했습니다", "Not received").into(),
            ..Card::default()
        });
    }

    /// 저장할 곳에 자리가 모자라 받지 않았습니다.
    pub fn no_room(&self, req: &IncomingInfo, why: &str) {
        self.show(Card {
            tag: format!("recv-{}", req.id),
            kind: Kind::Result,
            glyph: Some(Glyph::Failed),
            tint: Tint::Orange,
            title: tf!(
                "{sender}에서 받을 자리가 없습니다",
                "No room for files from {sender}",
                sender = req.sender
            ),
            detail: format!("{} · {}", describe(&req.files), names(&req.files)),
            status: why.into(),
            brief: t!("저장 공간 부족", "No room").into(),
            ..Card::default()
        });
    }

    /// 알림 한 장. buttons는 (글자, 누르면 허브로 갈 인자)이고 첫 버튼이 기본 버튼입니다.
    pub fn info(&self, tag: &str, title: &str, body: &str, buttons: &[(&str, &str)]) {
        let glyph = match tag {
            "adapter" => Glyph::NoWifi,
            t if t.starts_with("sign") || t.starts_with("apple") => Glyph::Lock,
            "send" => Glyph::Doc,
            _ => Glyph::Info,
        };
        self.show(Card {
            tag: tag.into(),
            kind: Kind::Info,
            glyph: Some(glyph),
            title: title.into(),
            detail: body.into(),
            brief: title.into(),
            buttons: button_row(buttons),
            ..Card::default()
        });
    }

    /// Apple ID 로그인이 진행 중입니다 ("signin" 카드, 진행 상황 글만 바뀝니다).
    pub fn signing_in(&self, status: &str) {
        self.show(Card {
            tag: "signin".into(),
            kind: Kind::Transfer,
            glyph: Some(Glyph::Lock),
            title: t!("Apple ID 로그인 중", "Signing in to Apple ID").into(),
            brief: t!("로그인 중", "Signing in").into(),
            progress: Some(rate::waiting(status)),
            ..Card::default()
        });
    }

    /// 로그인이 끝났습니다 (ok: 성공). 물어보고 진행하던 "signin" 카드가 결과로 바뀝니다.
    pub fn signed_in(&self, ok: bool, title: &str, body: &str, buttons: &[(&str, &str)]) {
        self.show(Card {
            tag: "signin".into(),
            kind: Kind::Result,
            glyph: Some(if ok { Glyph::Done } else { Glyph::Failed }),
            tint: if ok { Tint::Green } else { Tint::Red },
            title: title.into(),
            detail: body.into(),
            brief: title.into(),
            buttons: button_row(buttons),
            ..Card::default()
        });
    }

    /// Windows App Runtime이 없어 기기 목록을 열 수 없습니다: 설치할지 묻습니다 ("runtime" 카드).
    pub fn ask_runtime(&self) {
        self.show(Card {
            tag: "runtime".into(),
            kind: Kind::Ask,
            glyph: Some(Glyph::Info),
            title: t!("Windows App Runtime이 필요합니다", "Windows App Runtime needed").into(),
            detail: t!(
                "기기 목록과 메뉴에 쓰는 Microsoft 구성 요소 (125 MB)",
                "Microsoft's component for the device list and menus (125 MB)."
            )
            .into(),
            brief: t!("설치 필요", "Setup needed").into(),
            buttons: vec![
                Button::new(t!("나중에", "Not Now"), "runtime-later", false),
                Button::new(t!("설치", "Install"), "runtime", true),
            ],
            ..Card::default()
        });
    }

    /// 그것을 받거나 설치하는 중. 받는 동안은 멈출 수 있습니다.
    pub fn runtime_going(&self, progress: Progress, stoppable: bool) {
        self.show(Card {
            tag: "runtime".into(),
            kind: Kind::Transfer,
            glyph: Some(Glyph::Receive),
            title: "Windows App Runtime".into(),
            brief: t!("설치 중", "Installing").into(),
            progress: Some(progress),
            cancel: stoppable.then(|| "runtime-stop".into()),
            ..Card::default()
        });
    }

    pub fn runtime_progress(&self, progress: Progress) {
        self.island.progress("runtime", progress);
    }

    /// 설치했습니다. 보내려던 것이 있으면 (unsent) 이어서 기기를 고르게 합니다: 그사이 사용자는 다른
    /// 일을 하고 있을 수 있어, 메뉴를 바로 띄우지 않고 누르기를 기다립니다.
    pub fn runtime_ready(&self, unsent: bool) {
        self.show(Card {
            tag: "runtime".into(),
            kind: if unsent { Kind::Ask } else { Kind::Result },
            glyph: Some(Glyph::Done),
            tint: Tint::Green,
            title: t!("Windows App Runtime을 설치했습니다", "Windows App Runtime installed").into(),
            detail: t!("이제 기기 목록과 메뉴가 열립니다.", "The device list and menus work now.").into(),
            brief: t!("설치했습니다", "Installed").into(),
            buttons: if unsent {
                vec![
                    Button::new(t!("나중에", "Not Now"), "runtime-later", false),
                    Button::new(t!("보낼 기기 고르기", "Choose Device"), "runtime-share", true),
                ]
            } else {
                Vec::new()
            },
            ..Card::default()
        });
    }

    pub fn runtime_failed(&self, why: &str) {
        self.show(Card {
            tag: "runtime".into(),
            kind: Kind::Result,
            glyph: Some(Glyph::Failed),
            tint: Tint::Red,
            title: t!("Windows App Runtime을 설치하지 못했습니다", "Windows App Runtime not installed").into(),
            detail: why.into(),
            brief: t!("설치하지 못했습니다", "Not installed").into(),
            buttons: vec![
                Button::new(t!("다운로드 페이지", "Download Page"), &format!("url:{}", crate::runtime::PAGE), false),
                Button::new(t!("다시 시도", "Try Again"), "runtime", true),
            ],
            ..Card::default()
        });
    }

    /// 웹 주소가 아닌 링크를 받았습니다: 여는 버튼 없이 보여만 줍니다.
    pub fn link_text(&self, id: u64, sender: &str, url: &str) {
        self.show(Card {
            tag: format!("recv-{id}"),
            kind: Kind::Result,
            glyph: Some(Glyph::Link),
            title: tf!("{sender}에서 링크를 받았습니다", "Link from {sender}", sender),
            detail: url.chars().take(200).collect(),
            brief: t!("링크", "Link").into(),
            ..Card::default()
        });
    }

    /// 링크를 받았습니다: 여는 버튼이 있는 마지막 카드입니다. 지켜볼 전송이 없으니 받는 중 카드는
    /// 없습니다.
    pub fn link(&self, id: u64, sender: &str, url: &str) {
        let arg = format!("url:{url}");
        self.show(Card {
            tag: format!("recv-{id}"),
            kind: Kind::Result,
            glyph: Some(Glyph::Link),
            title: tf!("{sender}에서 링크를 받았습니다", "Link from {sender}", sender),
            detail: url.into(),
            brief: t!("링크", "Link").into(),
            buttons: vec![Button::new(t!("열기", "Open"), &arg, true)],
            launch: Some(arg),
            ..Card::default()
        });
    }

    /// 보내기 카드 (send-{job}): 상태가 바뀔 때마다 같은 카드가 바뀝니다. speed는 진행 중에,
    /// summary는 다 보냈을 때 씁니다. 취소하면 카드를 내립니다.
    pub fn send_state(&self, job: u64, target: &str, goods: &Goods, state: &SendState, speed: Option<f64>, summary: &str) {
        if *state == SendState::Cancelled {
            self.remove(&format!("send-{job}"));
            return;
        }
        self.show(send_card(job, target, goods, state, speed, summary));
    }
}

/// (글자, 인자) 목록을 버튼 줄로. 첫 버튼이 기본 버튼입니다.
fn button_row(buttons: &[(&str, &str)]) -> Vec<Button> {
    buttons
        .iter()
        .enumerate()
        .map(|(i, (label, args))| Button::new(label, args, i == 0))
        .collect()
}

/// 보내기의 상태별 카드.
fn send_card(job: u64, target: &str, goods: &Goods, state: &SendState, speed: Option<f64>, summary: &str) -> Card {
    let going = tf!("{target}에 보내는 중", "Sending to {target}", target);
    let waiting = |brief: &str, status: &str| {
        (
            Kind::Transfer,
            Glyph::Send,
            Tint::Blue,
            going.clone(),
            brief.to_string(),
            String::new(),
            Some(rate::waiting(status)),
        )
    };
    let (kind, glyph, tint, title, brief, status, progress) = match state {
        SendState::Queued => waiting(t!("준비 중", "Preparing"), t!("USB 어댑터를 준비하는 중…", "Preparing the USB adapter…")),
        SendState::Waiting => waiting(t!("기기를 찾는 중", "Looking"), t!("기기를 찾는 중…", "Looking for the device…")),
        SendState::Packing => waiting(t!("준비 중", "Preparing"), t!("보낼 파일을 준비하는 중…", "Preparing the files…")),
        SendState::Asking => waiting(t!("수락 대기 중", "Waiting"), t!("수락을 기다리는 중…", "Waiting for acceptance…")),
        SendState::Accepted => waiting(t!("보내는 중", "Sending"), t!("보내는 중…", "Sending…")),
        SendState::Progress { sent, total } => (
            Kind::Transfer,
            Glyph::Send,
            Tint::Blue,
            going.clone(),
            t!("보내는 중", "Sending").into(),
            String::new(),
            Some(rate::bar(*sent, *total, speed, t!("보내는 중…", "Sending…"))),
        ),
        SendState::Delivered => (
            Kind::Result,
            Glyph::Done,
            Tint::Green,
            tf!("{target}에 보냈습니다", "Sent to {target}", target),
            t!("보냈습니다", "Sent").into(),
            summary.to_string(),
            None,
        ),
        SendState::Declined => (
            Kind::Result,
            Glyph::Failed,
            Tint::Orange,
            tf!("{target}에서 거절했습니다", "{target} declined", target),
            t!("거절됨", "Declined").into(),
            String::new(),
            None,
        ),
        SendState::Failed { reason } => (
            Kind::Result,
            Glyph::Failed,
            Tint::Red,
            tf!("{target}에 보내지 못했습니다", "Couldn't send to {target}", target),
            t!("보내지 못했습니다", "Not sent").into(),
            reason_text(reason),
            None,
        ),
        SendState::Cancelled => (Kind::Info, Glyph::Info, Tint::Gray, String::new(), String::new(), String::new(), None),
    };
    let picture = goods.files().first().filter(|f| thumbnailable(f)).cloned();
    let buttons = match state {
        SendState::Failed { reason } if worth_retrying(reason) => {
            vec![Button::new(t!("다시 보내기", "Send Again"), &format!("again:{job}"), true)]
        }
        _ => Vec::new(),
    };
    // 진행 중인 보내기는 멈출 수 있습니다 (카드의 ■).
    let cancel = (kind == Kind::Transfer).then(|| format!("cancel:{job}"));
    Card {
        tag: format!("send-{job}"),
        kind,
        glyph: Some(glyph),
        tint,
        picture,
        title,
        detail: goods_line(goods),
        status,
        brief,
        progress,
        cancel,
        buttons,
        ..Card::default()
    }
}

/// 셸이 미리보기를 만들어 주는 사진이나 동영상.
fn thumbnailable(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "mov" | "mp4" | "m4v"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::{FileInfo, NOT_FOUND};

    /// 카드를 하나씩 띄워 보여 줍니다: 새 언어에서 글이 잘리지 않는지 볼 때 씁니다.
    ///
    ///     WIRDROP_LANG=de cargo test -p wirdrop-app -- --ignored --exact --nocapture tray::cards::tests::every_card
    ///
    /// ISLAND_AT은 띄울 자리(top, bottom-right, ...), CARD_FOR는 하나를 보여 주는 밀리초입니다.
    #[test]
    #[ignore = "puts cards on the screen, to look at"]
    fn every_card() {
        let env = |name: &str, usual: &str| std::env::var(name).unwrap_or_else(|_| usual.into());
        let shown_for = std::time::Duration::from_millis(env("CARD_FOR", "2500").parse().unwrap());
        let (events, _answers) = tokio::sync::mpsc::unbounded_channel();
        let cards = Cards::start(events, &env("ISLAND_AT", "top")).unwrap();
        let photo = |n: u32| FileInfo {
            name: format!("IMG_402{n}.HEIC"),
            size: Some(4_130_000),
            kind: "public.heic".into(),
        };
        let phone = "John's iPhone";
        let req = |id: u64| IncomingInfo {
            id,
            sender: phone.into(),
            model: "iPhone17,1".into(),
            files: vec![photo(1), photo(2), photo(3)],
            own: false,
            apple_id: true,
            person: String::new(),
            icon: None,
        };
        let files = Goods::Files(vec!["C:\\Users\\me\\Report.pdf".into(), "C:\\Users\\me\\Notes.txt".into()]);
        let link = Goods::Link("https://www.example.com/news/2026".into());
        let speed = Some(12_700_000.0);
        let took = rate::summary(79_751_788, std::time::Duration::from_secs(95));
        let failed = |reason: &str| SendState::Failed { reason: reason.into() };
        let next = |name: &str| {
            println!("CARD {name}");
            std::thread::sleep(shown_for);
        };

        cards.ask(&req(1));
        next("ask");
        cards.receiving(&req(1));
        cards.receive_progress(1, rate::bar(5_000_000, 79_751_788, speed, ""));
        next("receiving");
        cards.received(1, phone, &["C:\\IMG_4021.txt".into(), "C:\\b".into()], None, &took);
        next("received");
        cards.receive_failed(2, Some(&req(2)), phone, "connection closed");
        next("receive-failed");
        let (need, left) = ("12.4 GB", "3.1 GB");
        cards.no_room(
            &req(3),
            &tf!("{need}가 필요한데 {left} 남았습니다.", "It needs {need}, and {left} is left.", need, left),
        );
        next("no-room");
        cards.link(4, phone, "https://www.example.com/news/2026");
        next("link");
        cards.send_state(1, phone, &files, &SendState::Waiting, None, "");
        next("send-waiting");
        let sending = SendState::Progress {
            sent: 5_000_000,
            total: 79_751_788,
        };
        cards.send_state(1, phone, &files, &sending, speed, "");
        next("sending");
        cards.send_state(1, phone, &files, &SendState::Delivered, None, &took);
        next("sent");
        cards.send_state(2, phone, &link, &failed(NOT_FOUND), None, "");
        next("send-failed");
        cards.signing_in(t!(
            "iCloud 구성 요소를 받는 중… (처음 한 번, 160 MB)",
            "Downloading iCloud components… (once, 160 MB)"
        ));
        next("signing-in");
        cards.ask_runtime();
        next("runtime-ask");
        cards.runtime_going(rate::bar(41_000_000, 125_485_368, speed, ""), true);
        next("runtime-download");
        cards.runtime_going(rate::waiting(t!("설치하는 중…", "Installing…")), false);
        next("runtime-setup");
        cards.runtime_ready(true);
        next("runtime-ready");
        cards.runtime_failed(t!(
            "인터넷 연결을 확인하고 다시 해 보세요.",
            "Check the internet connection and try again."
        ));
        next("runtime-failed");
        let handle = cards.handle();
        std::thread::spawn(move || crate::signin::island_code(&handle, false));
        next("code");
    }
}
