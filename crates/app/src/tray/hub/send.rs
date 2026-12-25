//! 보내기: 작업을 엔진에 넘기고 상태를 카드로 보여 줍니다. 기기를 아직 안 골랐으면 마우스 자리에 기기 메뉴를 엽니다.
use super::*;

impl Hub {
    fn nothing_to_send(&self) {
        self.notify(
            "send",
            t!("보낼 파일이 없습니다", "Nothing to send"),
            t!("보낼 수 있는 파일이나 폴더가 없습니다.", "There are no files or folders to send."),
            &[],
        );
    }

    pub(super) fn new_job(&mut self, target: TargetRef, goods: Goods) {
        let Some(goods) = goods.present() else {
            self.nothing_to_send();
            return;
        };
        let job = self.next_job;
        self.next_job += 1;
        let model = self.targets.values().find(|t| t.name == target.name).and_then(|t| t.model.clone());
        self.settings.note_recent(&target.name, model);
        self.save();
        tracing::info!("job {job}: {} to {}", goods.summary(), target.name);
        let mut j = Job {
            target,
            goods,
            state: SendState::Queued,
            rate: Rate::default(),
            accepted: None,
            bytes: 0,
        };
        self.check_bluetooth();
        if self.phase == Phase::Ready && self.engine.is_some() {
            self.to_engine(Msg::Send {
                job,
                target: j.target.clone(),
                goods: j.goods.clone(),
            });
            j.state = SendState::Waiting;
        } else {
            self.ensure_engine();
        }
        if let Some(c) = &self.cards {
            c.send_state(job, &j.target.name, &j.goods, &j.state, None, "");
        }
        self.jobs.insert(job, j);
        while self.jobs.len() > 30 {
            let Some((&oldest, _)) = self.jobs.iter().find(|(_, j)| j.state.is_final()) else {
                break;
            };
            self.jobs.remove(&oldest);
        }
        self.push();
    }

    pub(super) fn flush_jobs(&mut self) {
        let queued: Vec<u64> = self.jobs.iter().filter(|(_, j)| j.state == SendState::Queued).map(|(k, _)| *k).collect();
        for job in queued {
            if let Some(j) = self.jobs.get_mut(&job) {
                j.state = SendState::Waiting;
                let msg = Msg::Send {
                    job,
                    target: j.target.clone(),
                    goods: j.goods.clone(),
                };
                self.to_engine(msg);
            }
        }
    }

    pub(super) fn job_update(&mut self, job: u64, state: SendState) {
        // 못 찾은 까닭이 꺼진 Bluetooth면 그렇게 말합니다: 폰을 살펴봐야 소용없습니다.
        let state = match state {
            SendState::Failed { reason } if reason == ipc::NOT_FOUND && self.bluetooth == Some(Bluetooth::Off) => SendState::Failed {
                reason: ipc::BLUETOOTH_OFF.into(),
            },
            state => state,
        };
        let Some(j) = self.jobs.get_mut(&job) else { return };
        if j.state.is_final() {
            return;
        }
        let mut speed = None;
        match &state {
            SendState::Accepted => j.accepted = Some(Instant::now()),
            SendState::Progress { sent, total } => {
                j.rate.add(*sent);
                j.bytes = *total;
                speed = j.rate.speed();
            }
            _ => {}
        }
        let summary = if state == SendState::Delivered && !j.goods.files().is_empty() {
            let bytes = if j.bytes > 0 {
                j.bytes
            } else {
                crate::paths::total_size(j.goods.files())
            };
            rate::summary(bytes, j.accepted.map(|t| t.elapsed()).unwrap_or_default())
        } else {
            String::new()
        };
        if let Some(c) = &self.cards {
            c.send_state(job, &j.target.name, &j.goods, &state, speed, &summary);
        }
        let ended = match &state {
            SendState::Failed { reason } => Some((
                tf!("{target}에 보내지 못했습니다", "Couldn't send to {target}", target = j.target.name),
                text::reason_text(reason),
                text::worth_retrying(reason),
            )),
            SendState::Declined => Some((
                tf!("{target}에서 거절했습니다", "{target} declined", target = j.target.name),
                String::new(),
                false,
            )),
            _ => None,
        };
        if matches!(state, SendState::Delivered | SendState::Declined | SendState::Cancelled) {
            crate::clipboard::forget(&j.goods);
        }
        j.state = state;
        if let Some((title, why, retry)) = ended {
            let again = format!("again:{job}");
            let buttons = [(t!("다시 보내기", "Send Again"), again.as_str())];
            self.notice(
                &format!("send-{job}-end"),
                menu::WARNING_GLYPH,
                &title,
                &why,
                if retry { &buttons } else { &[] },
            );
        }
        self.push();
    }

    /// 끝난 작업의 것을 같은 기기로 다시 보냅니다 (실패 카드의 버튼). 그새 사라진 파일은 빼고
    /// 보냅니다 ([Hub::new_job]).
    pub(super) fn send_again(&mut self, job: u64) {
        let Some(j) = self.jobs.get(&job).filter(|j| j.state.is_final()) else {
            return;
        };
        let (target, goods) = (j.target.clone(), j.goods.clone());
        // 한 번 누르면 끝입니다: 카드도 새 작업의 것으로 바뀝니다.
        self.jobs.remove(&job);
        if let Some(c) = &self.cards {
            c.remove(&format!("send-{job}"));
        }
        self.new_job(target, goods);
    }

    pub(super) fn cancel(&mut self, job: u64) {
        let Some(j) = self.jobs.get_mut(&job) else { return };
        if j.state == SendState::Queued || self.engine.is_none() {
            j.state = SendState::Cancelled;
            crate::clipboard::forget(&j.goods);
            if let Some(c) = &self.cards {
                c.remove(&format!("send-{job}"));
            }
            self.push();
        } else {
            self.to_engine(Msg::Cancel { job });
        }
    }

    /// 보이는 받는 기기 먼저, 그다음 잠들어 있을지 모를 최근 기기.
    pub(super) fn devices(&self) -> Vec<Device> {
        let mut list: Vec<Device> = Vec::new();
        for t in self.targets.values() {
            if !list.iter().any(|d| d.name == t.name) {
                list.push(Device {
                    id: Some(t.id.clone()),
                    name: t.name.clone(),
                    model: t.model.clone(),
                    visible: true,
                });
            }
        }
        list.sort_by(|a, b| a.name.cmp(&b.name));
        for r in &self.settings.recent {
            if !list.iter().any(|d| d.name.eq_ignore_ascii_case(&r.name)) {
                list.push(Device {
                    id: None,
                    name: r.name.clone(),
                    model: r.model.clone(),
                    visible: false,
                });
            }
        }
        list
    }

    /// 아직 기기를 고르지 않은 보낼 것: 찾기를 시작하고 마우스 자리에 기기 메뉴를 엽니다.
    /// 메뉴에는 주변 기기가 오가는 대로 뜨고, 하나를 고르면 보냅니다.
    pub(super) fn share(&mut self, goods: Goods) {
        // 디스크에 없는 폴더(홈)의 빈 곳에서 고른 탐색기 AirDrop은 아무것도 넘기지 않습니다: 그때는
        // 보낼 파일을 묻습니다. 디스크에 있는 폴더면 그 폴더를 통째로 넘깁니다.
        if goods == Goods::Files(Vec::new()) {
            self.choose(None);
            return;
        }
        let Some(goods) = goods.present() else {
            self.nothing_to_send();
            return;
        };
        self.wake();
        self.ui.share(goods);
    }

    /// 클립보드에 있는 것을 읽습니다 (그림을 파일로 만드는 동안 메뉴와 카드가 멈추지 않게 따로
    /// 스레드에서). 찾기는 지금 시작하므로 기기 메뉴가 열릴 때쯤 기기가 들어와 있습니다.
    pub(super) fn read_clipboard(&mut self) {
        self.wake();
        let events = self.events.clone();
        std::thread::spawn(move || {
            let _ = events.send(HubEvent::Clipboard(crate::clipboard::read()));
        });
    }

    pub(super) fn send_clipboard(&mut self, read: io::Result<Option<Goods>>) {
        let why = match read {
            Ok(Some(goods)) => return self.share(goods),
            Ok(None) => t!(
                "파일, 링크, 그림, 글자를 복사한 뒤 다시 골라 주세요.",
                "Copy a file, a link, a picture or some text first."
            )
            .to_string(),
            Err(e) => {
                tracing::warn!("reading the clipboard: {e}");
                e.to_string()
            }
        };
        self.notify("send", t!("클립보드에 보낼 것이 없습니다", "Nothing on the clipboard to send"), &why, &[]);
    }

    /// 보낼 파일을 Windows 파일 대화상자로 folder에서 묻고 (따로 스레드에서), 그다음 마우스 자리에
    /// 기기 메뉴를 엽니다. 찾기는 지금 시작하므로 그때쯤 기기가 들어와 있습니다.
    pub(super) fn choose(&mut self, folder: Option<PathBuf>) {
        self.wake();
        let events = self.events.clone();
        std::thread::spawn(move || {
            let files = crate::win::pick_in(
                0,
                t!("AirDrop으로 보낼 파일", "Files to send with AirDrop"),
                crate::win::Pick::Files,
                folder.as_deref(),
            );
            if !files.is_empty() {
                let _ = events.send(HubEvent::Menu(MenuCmd::SendHere(Goods::Files(files))));
            }
        });
    }
}
