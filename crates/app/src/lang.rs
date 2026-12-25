//! 화면 문구의 언어: Windows 표시 언어를 따르고, WIRDROP_LANG으로 정할 수 있습니다
//! ([wirdrop_island::lang]). 한국어와 영어는 코드에 나란히 적고, 다른 언어는 words.rs에 영어 문구를
//! 열쇠로 적습니다.
//!
//!     t!("받기", "Receive")
//!     tf!("{sender}에서 받는 중", "Receiving from {sender}", sender = req.sender)
use wirdrop_island::Lang;

/// 지금 언어의 문구 (한국어, 영어 순). 다른 언어는 words.rs에 있어야 컴파일됩니다.
macro_rules! t {
    ($ko:tt, $en:tt $(,)?) => {
        match $crate::lang::lang() {
            wirdrop_island::Lang::Korean => $ko,
            wirdrop_island::Lang::English => $en,
            other => words!($en)[$crate::lang::column(other)],
        }
    };
}

/// 지금 언어의 format! (한국어, 영어 순). 쓰는 값은 이름을 모두 적습니다: 이름만 적으면 같은 이름의
/// 변수입니다.
macro_rules! tf {
    (@value $name:ident) => { $name };
    (@value $name:ident $value:expr) => { $value };
    ($ko:tt, $en:tt, $($name:ident $(= $value:expr)?),+ $(,)?) => {{
        $(let $name = &tf!(@value $name $($value)?);)+
        match $crate::lang::lang() {
            wirdrop_island::Lang::Korean => format!($ko, $($name = $name),+),
            wirdrop_island::Lang::English => format!($en, $($name = $name),+),
            other => formats!($en, $crate::lang::column(other), $($name),+),
        }
    }};
}

/// 지금 언어. 시험은 어느 언어의 PC에서든 한국어나 영어로 돌립니다 ([either]).
pub fn lang() -> Lang {
    match wirdrop_island::lang() {
        other if cfg!(test) && other != Lang::Korean && std::env::var_os("WIRDROP_LANG").is_none() => Lang::English,
        lang => lang,
    }
}

/// words.rs에서 그 언어의 자리.
pub fn column(lang: Lang) -> usize {
    match lang {
        Lang::Japanese => 0,
        Lang::ChineseSimplified => 1,
        Lang::ChineseTraditional => 2,
        Lang::German => 3,
        Lang::French => 4,
        Lang::Spanish => 5,
        Lang::Korean | Lang::English => unreachable!("both are in the code"),
    }
}

/// 소수점을 쉼표로 쓰는 언어면 바꿔 적습니다: "6.3" -> "6,3".
pub fn decimal(number: String) -> String {
    match lang() {
        Lang::German | Lang::French | Lang::Spanish => number.replace('.', ","),
        _ => number,
    }
}

/// 시험에서 지금 언어로 기대하는 것.
#[cfg(test)]
pub fn either<'a>(ko: &'a str, en: &'a str) -> &'a str {
    if lang() == Lang::Korean { ko } else { en }
}
