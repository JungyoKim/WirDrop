//! 한 줄 입력의 글: 커서, 선택, 되돌리기, 그리고 한글처럼 조합 중인 글자. 화면과는 상관없이 글만
//! 다룹니다. 자리는 모두 UTF-16 단위로 셉니다 (DirectWrite와 입력기가 그렇게 셉니다).
use std::ops::Range;

/// 되돌리기가 기억하는 만큼.
const DEPTH: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
struct Moment {
    text: Vec<u16>,
    caret: usize,
    anchor: usize,
}

/// 잇달아 하면 한 번에 되돌리는 일.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Streak {
    Typing,
    Erasing,
}

#[derive(Default)]
pub struct Edit {
    now: Moment,
    undo: Vec<Moment>,
    redo: Vec<Moment>,
    streak: Option<Streak>,
    /// 조합 중인 글자가 차지하는 자리.
    composing: Option<Range<usize>>,
}

/// 낱말로 옮겨 다닐 때 글자를 나누는 법.
#[derive(PartialEq)]
enum Class {
    Space,
    Word,
    Mark,
}

fn class(unit: u16) -> Class {
    // 짝을 이루는 단위(이모지 따위)는 낱말로 칩니다.
    match char::from_u32(u32::from(unit)) {
        Some(c) if c.is_whitespace() => Class::Space,
        Some(c) if c.is_alphanumeric() || c == '_' => Class::Word,
        Some(_) => Class::Mark,
        None => Class::Word,
    }
}

impl Edit {
    /// 모두 선택된 text.
    pub fn new(text: &str) -> Edit {
        let text: Vec<u16> = line(text);
        Edit {
            now: Moment {
                caret: text.len(),
                anchor: 0,
                text,
            },
            ..Edit::default()
        }
    }

    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.now.text)
    }

    pub fn is_empty(&self) -> bool {
        self.now.text.is_empty()
    }

    pub fn caret(&self) -> usize {
        self.now.caret
    }

    pub fn selection(&self) -> Range<usize> {
        self.now.caret.min(self.now.anchor)..self.now.caret.max(self.now.anchor)
    }

    pub fn selected(&self) -> String {
        String::from_utf16_lossy(&self.now.text[self.selection()])
    }

    pub fn composing(&self) -> Option<Range<usize>> {
        self.composing.clone()
    }

    /// 커서를 to로 옮깁니다. extend면 선택을 늘립니다.
    pub fn place(&mut self, to: usize, extend: bool) {
        self.streak = None;
        self.now.caret = to.min(self.now.text.len());
        if !extend {
            self.now.anchor = self.now.caret;
        }
    }

    pub fn home(&mut self, extend: bool) {
        self.place(0, extend);
    }

    pub fn end(&mut self, extend: bool) {
        self.place(self.now.text.len(), extend);
    }

    pub fn select_all(&mut self) {
        self.now.anchor = 0;
        self.place(self.now.text.len(), true);
    }

    /// at에 있는 낱말(과 뒤따르는 빈칸)을 선택합니다.
    pub fn select_word(&mut self, at: usize) {
        let text = &self.now.text;
        let Some(last) = text.len().checked_sub(1) else { return };
        let at = at.min(last);
        let kind = class(text[at]);
        let start = text[..at].iter().rposition(|u| class(*u) != kind).map_or(0, |i| i + 1);
        let mut end = at + text[at..].iter().take_while(|u| class(**u) == kind).count();
        if kind == Class::Word {
            end += text[end..].iter().take_while(|u| class(**u) == Class::Space).count();
        }
        self.now.anchor = start;
        self.place(end, true);
    }

    /// 커서에서 왼쪽 또는 오른쪽으로 한 글자(word면 한 낱말) 떨어진 자리. stops는 글자의 경계들.
    fn beyond(&self, left: bool, word: bool, stops: &[usize]) -> usize {
        let (text, at) = (&self.now.text, self.now.caret);
        match (left, word) {
            (true, false) => stops.iter().rev().copied().find(|s| *s < at).unwrap_or(0),
            (false, false) => stops.iter().copied().find(|s| *s > at).unwrap_or(text.len()),
            // 왼쪽 낱말의 처음: 빈칸을 지나 같은 종류가 이어지는 데까지.
            (true, true) => {
                let end = text[..at].iter().rposition(|u| class(*u) != Class::Space).map_or(0, |i| i + 1);
                let Some(last) = end.checked_sub(1) else { return 0 };
                let kind = class(text[last]);
                text[..end].iter().rposition(|u| class(*u) != kind).map_or(0, |i| i + 1)
            }
            // 다음 낱말의 처음: 이 낱말과 그 뒤의 빈칸을 지나.
            (false, true) => {
                let Some(first) = text.get(at) else { return text.len() };
                let kind = class(*first);
                let end = at + text[at..].iter().take_while(|u| class(**u) == kind).count();
                end + text[end..].iter().take_while(|u| class(**u) == Class::Space).count()
            }
        }
    }

    /// 화살표: 선택이 있으면 (늘리는 중이 아니면) 그 끝으로 갑니다.
    pub fn step(&mut self, left: bool, word: bool, extend: bool, stops: &[usize]) {
        let selected = self.selection();
        let to = if !extend && !word && !selected.is_empty() {
            if left { selected.start } else { selected.end }
        } else {
            self.beyond(left, word, stops)
        };
        self.place(to, extend);
    }

    /// 바꾸기 전의 모습을 되돌리기에 남깁니다. 같은 일이 이어지는 동안은 처음 것만 남깁니다.
    fn remember(&mut self, streak: Option<Streak>) {
        if streak.is_none() || self.streak != streak {
            if self.undo.len() == DEPTH {
                self.undo.remove(0);
            }
            self.undo.push(self.now.clone());
        }
        self.redo.clear();
        self.streak = streak;
    }

    fn replace(&mut self, range: Range<usize>, with: &[u16]) {
        let end = range.start + with.len();
        self.now.text.splice(range, with.iter().copied());
        self.now.caret = end;
        self.now.anchor = end;
    }

    /// 입력한 글자로 선택을 바꿉니다.
    pub fn typed(&mut self, unit: u16) {
        let selected = self.selection();
        self.remember(selected.is_empty().then_some(Streak::Typing));
        self.streak = Some(Streak::Typing);
        self.replace(selected, &[unit]);
    }

    /// 붙여넣은 글로 선택을 바꿉니다: 첫 줄만.
    pub fn paste(&mut self, text: &str) {
        let text = line(text);
        if !text.is_empty() {
            self.remember(None);
            self.replace(self.selection(), &text);
        }
    }

    /// 선택을 지웁니다. 없으면 커서 왼쪽(back)이나 오른쪽의 한 글자 또는 한 낱말을.
    pub fn erase(&mut self, back: bool, word: bool, stops: &[usize]) {
        let mut range = self.selection();
        let single = range.is_empty();
        if single {
            let to = self.beyond(back, word, stops);
            range = to.min(self.now.caret)..to.max(self.now.caret);
        }
        if !range.is_empty() {
            self.remember((single && !word).then_some(Streak::Erasing));
            self.replace(range, &[]);
        }
    }

    pub fn clear(&mut self) {
        if !self.is_empty() {
            self.remember(None);
            self.replace(0..self.now.text.len(), &[]);
        }
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, before));
            self.streak = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, after));
            self.streak = None;
        }
    }

    /// 조합 중인 글을 text로 바꿉니다. cursor는 그 안에서 커서의 자리.
    pub fn compose(&mut self, text: &[u16], cursor: usize) {
        let range = match self.composing.take() {
            Some(range) => range,
            None => {
                self.remember(None);
                self.selection()
            }
        };
        let start = range.start;
        self.replace(range, text);
        self.now.caret = start + cursor.min(text.len());
        self.now.anchor = self.now.caret;
        self.composing = Some(start..start + text.len());
    }

    /// 조합이 text로 끝났습니다.
    pub fn composed(&mut self, text: &[u16]) {
        self.compose(text, text.len());
        self.composing = None;
    }

    /// 조합을 그만둡니다: 남은 글자는 확정되지 않은 것이라 지웁니다.
    pub fn compose_end(&mut self) {
        if let Some(range) = self.composing.take()
            && !range.is_empty()
        {
            self.replace(range, &[]);
        }
    }
}

/// text의 첫 줄, 보이지 않는 제어 문자를 빼고.
fn line(text: &str) -> Vec<u16> {
    let first = text.split(['\r', '\n']).next().unwrap_or_default();
    first.chars().filter(|c| !c.is_control()).collect::<String>().encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops(e: &Edit) -> Vec<usize> {
        let mut at = 0;
        let mut all = vec![0];
        for c in e.text().chars() {
            at += c.len_utf16();
            all.push(at);
        }
        all
    }

    fn typed(e: &mut Edit, text: &str) {
        for unit in text.encode_utf16() {
            e.typed(unit);
        }
    }

    #[test]
    fn typing_replaces_the_selected_name() {
        let mut e = Edit::new("MY-PC");
        assert_eq!(e.selected(), "MY-PC");
        typed(&mut e, "집");
        assert_eq!((e.text().as_str(), e.caret()), ("집", 1));
        e.undo();
        assert_eq!((e.text().as_str(), e.selected().as_str()), ("MY-PC", "MY-PC"));
        e.redo();
        assert_eq!(e.text(), "집");
    }

    #[test]
    fn a_run_of_typing_is_undone_at_once() {
        let mut e = Edit::new("");
        typed(&mut e, "abc");
        e.place(3, false);
        typed(&mut e, "de");
        e.undo();
        assert_eq!(e.text(), "abc");
        e.undo();
        assert_eq!(e.text(), "");
        e.undo();
        assert_eq!(e.text(), "");
    }

    #[test]
    fn arrows_stop_at_whole_characters_and_words() {
        let mut e = Edit::new("a😀 b-c");
        e.end(false);
        let s = stops(&e);
        e.step(true, true, false, &s);
        assert_eq!(e.caret(), 6);
        e.step(true, true, false, &s);
        assert_eq!(e.caret(), 5);
        e.step(true, true, false, &s);
        assert_eq!(e.caret(), 4);
        e.step(true, false, false, &s);
        e.step(true, false, false, &s);
        assert_eq!(e.caret(), 1);
        e.step(false, false, true, &s);
        assert_eq!(e.selected(), "😀");
        e.step(true, false, false, &s);
        assert_eq!((e.caret(), e.selection().is_empty()), (1, true));
        e.step(false, true, false, &s);
        assert_eq!(e.caret(), 4);
    }

    #[test]
    fn erasing_takes_a_character_a_word_or_the_selection() {
        let mut e = Edit::new("내 PC 😀");
        e.end(false);
        e.erase(true, false, &stops(&e));
        assert_eq!(e.text(), "내 PC ");
        e.erase(true, true, &stops(&e));
        assert_eq!(e.text(), "내 ");
        e.home(false);
        e.erase(false, false, &stops(&e));
        assert_eq!(e.text(), " ");
        e.select_all();
        e.erase(true, false, &stops(&e));
        assert_eq!(e.text(), "");
        e.erase(true, false, &stops(&e));
        assert_eq!(e.text(), "");
    }

    #[test]
    fn a_double_click_takes_the_word_and_its_space() {
        let mut e = Edit::new("John's PC 방");
        e.select_word(8);
        assert_eq!(e.selected(), "PC ");
        e.select_word(4);
        assert_eq!(e.selected(), "'");
        e.select_word(99);
        assert_eq!(e.selected(), "방");
        let mut e = Edit::new("");
        e.select_word(0);
        assert_eq!(e.caret(), 0);
    }

    #[test]
    fn pasting_takes_the_first_line_only() {
        let mut e = Edit::new("PC");
        e.home(false);
        e.paste("내\t방\r\n둘째 줄");
        assert_eq!((e.text().as_str(), e.caret()), ("내방PC", 2));
        e.paste("\r\n");
        assert_eq!(e.text(), "내방PC");
    }

    #[test]
    fn hangul_is_composed_in_place() {
        let mut e = Edit::new("PC");
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        e.compose(&u("ㅎ"), 1);
        e.compose(&u("하"), 1);
        e.compose(&u("한"), 1);
        assert_eq!((e.text().as_str(), e.composing()), ("한", Some(0..1)));
        // 다음 글자가 시작되면 앞 글자가 확정됩니다.
        e.composed(&u("한"));
        e.compose(&u("ㄱ"), 1);
        assert_eq!((e.text().as_str(), e.composing(), e.caret()), ("한ㄱ", Some(1..2), 2));
        e.composed(&u("그"));
        e.compose_end();
        assert_eq!((e.text().as_str(), e.composing()), ("한그", None));
        e.compose(&u("ㅁ"), 1);
        e.compose_end();
        assert_eq!(e.text(), "한그");
    }
}
