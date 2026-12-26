//! 메뉴와 기기 목록에 필요한 Windows App Runtime 2가 없을 때: 알리고, 사용자가 누르면 설치하고
//! (crate::runtime), 보내려던 것을 이어서 보냅니다.
use super::*;
use crate::runtime::{self, Failed, SETUP_SIZE};

/// 설치의 진행.
pub enum Step {
    /// 받는 중.
    Got(wirdrop_island::Progress),
    /// 다 받아 설치하는 중: 이제 멈출 수 없습니다.
    Setup,
    /// 끝났습니다. 어느 설치였는지는 그 멈춤 표시로 압니다.
    Done(Arc<AtomicBool>, Result<(), Failed>),
}

impl Hub {
    /// 기기 메뉴를 열 수 없었습니다 (goods: 거기서 보내려던 것). 런타임이 없어서면 설치할지 묻습니다.
    pub(super) fn no_menu(&mut self, goods: Option<Goods>) {
        if let Some(goods) = goods {
            self.drop_unsent();
            self.unsent = Some(goods);
        }
        if self.runtime.is_some() {
            // 설치하는 중입니다: 끝나면 이것으로 이어 갑니다.
            return;
        }
        if wirdrop_menu::runtime_installed() {
            self.drop_unsent();
            self.notify(
                "menus",
                t!("기기 목록을 열지 못했습니다", "Couldn't open the device list"),
                t!("WirDrop을 끄고 다시 켜 주세요.", "Quit WirDrop and open it again."),
                &[],
            );
        } else if let Some(c) = &self.cards {
            c.ask_runtime();
        }
    }

    pub(super) fn install_runtime(&mut self) {
        if self.runtime.is_some() {
            return;
        }
        tracing::info!("installing the Windows App Runtime");
        let stop = Arc::new(AtomicBool::new(false));
        self.runtime = Some(stop.clone());
        if let Some(c) = &self.cards {
            c.runtime_going(rate::bar(0, SETUP_SIZE, None, t!("받는 중…", "Downloading…")), true);
        }
        let events = self.events.clone();
        std::thread::spawn(move || {
            let (mut speed, mut drawn) = (Rate::default(), None::<Instant>);
            let result = runtime::install(&stop, &mut |done| {
                if done >= SETUP_SIZE {
                    let _ = events.send(HubEvent::Runtime(Step::Setup));
                } else if drawn.is_none_or(|t| t.elapsed() >= DRAW_EVERY) {
                    drawn = Some(Instant::now());
                    speed.add(done);
                    let bar = rate::bar(done, SETUP_SIZE, speed.speed(), t!("받는 중…", "Downloading…"));
                    let _ = events.send(HubEvent::Runtime(Step::Got(bar)));
                }
            });
            let _ = events.send(HubEvent::Runtime(Step::Done(stop, result)));
        });
    }

    pub(super) fn runtime_step(&mut self, step: Step) {
        let Some(going) = &self.runtime else { return };
        let result = match step {
            Step::Got(bar) => {
                if let Some(c) = &self.cards {
                    c.runtime_progress(bar);
                }
                return;
            }
            Step::Setup => {
                if let Some(c) = &self.cards {
                    c.runtime_going(rate::waiting(t!("설치하는 중…", "Installing…")), false);
                }
                return;
            }
            // 사용자가 멈춘 앞의 설치가 이제야 끝났습니다.
            Step::Done(which, _) if !Arc::ptr_eq(&which, going) => return,
            Step::Done(_, result) => result,
        };
        self.runtime = None;
        let why = match result {
            Ok(()) => {
                if let Some(c) = &self.cards {
                    c.runtime_ready(self.unsent.is_some());
                }
                return;
            }
            Err(Failed::Stopped) => return,
            Err(Failed::Download(e)) => {
                tracing::warn!("downloading the Windows App Runtime: {e}");
                t!("인터넷 연결을 확인하고 다시 해 보세요.", "Check the internet connection and try again.").to_string()
            }
            Err(Failed::Setup(code)) => {
                let code = format!("{code:#x}");
                tf!(
                    "Microsoft의 설치 프로그램 오류 ({code})",
                    "Error from Microsoft's installer ({code})",
                    code
                )
            }
        };
        if let Some(c) = &self.cards {
            c.runtime_failed(&why);
        }
    }

    /// 받기를 멈춥니다. 스레드는 곧 알아채고 끝나며, 그 결과는 더 보지 않습니다.
    pub(super) fn stop_runtime(&mut self) {
        if let Some(stop) = self.runtime.take() {
            stop.store(true, Ordering::Relaxed);
        }
        self.leave_runtime();
    }

    /// 설치하지 않기로 했습니다: 보내려던 것도 놓습니다.
    pub(super) fn leave_runtime(&mut self) {
        self.drop_unsent();
        if let Some(c) = &self.cards {
            c.remove("runtime");
        }
    }

    /// 설치하기 전에 보내려던 것으로 기기 메뉴를 엽니다.
    pub(super) fn share_unsent(&mut self) {
        if let Some(c) = &self.cards {
            c.remove("runtime");
        }
        if let Some(goods) = self.unsent.take() {
            self.share(goods);
        }
    }

    fn drop_unsent(&mut self) {
        if let Some(goods) = self.unsent.take() {
            crate::clipboard::forget(&goods);
        }
    }
}
