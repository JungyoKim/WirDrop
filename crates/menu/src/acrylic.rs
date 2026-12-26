//! 메뉴 뒤의 데스크톱 아크릴: 창 뒤의 화면을 흐리게 하고 테마의 색을 입히는 합성기 효과. WinUI의
//! AcrylicBrush와 같은 순서로 섞습니다. 계산은 모두 Windows의 합성기(dwm)가 하므로 이 프로세스는
//! 효과의 설계도만 넘깁니다.
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl};
use windows::UI::Composition::CompositionCapabilities;
use windows::UI::Composition::{CompositionBrush, CompositionEffectSourceParameter, Compositor};
use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_BLEND_MODE, D2D1_BLEND_MODE_COLOR, D2D1_BLEND_MODE_LUMINOSITY, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1Blend, CLSID_D2D1Flood};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, Result, implement};

use crate::style::Acrylic;

/// 합성기에 넘기는 Direct2D 효과의 설계도.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    properties: Vec<IPropertyValue>,
    sources: Vec<IGraphicsEffectSource>,
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::new())
    }

    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }

    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.properties.len() as u32)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        self.properties.get(index as usize).cloned().ok_or_else(|| E_BOUNDS.into())
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        self.sources.get(index as usize).cloned().ok_or_else(|| E_BOUNDS.into())
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

/// 한 색으로 가득 찬 그림 (opacity만큼 불투명).
fn flood(color: D2D1_COLOR_F, opacity: f32) -> Result<IGraphicsEffectSource> {
    let value = PropertyValue::CreateSingleArray(&[color.r, color.g, color.b, color.a * opacity])?;
    let effect: IGraphicsEffect = Effect {
        id: CLSID_D2D1Flood,
        properties: vec![value.cast()?],
        sources: Vec::new(),
    }
    .into();
    effect.cast()
}

fn blend(mode: D2D1_BLEND_MODE, under: IGraphicsEffectSource, over: IGraphicsEffectSource) -> Result<IGraphicsEffect> {
    Ok(Effect {
        id: CLSID_D2D1Blend,
        properties: vec![PropertyValue::CreateUInt32(mode.0 as u32)?.cast()?],
        sources: vec![under, over],
    }
    .into())
}

/// 창 뒤의 화면으로 만든 아크릴. 창에 DWMWA_USE_HOSTBACKDROPBRUSH가 켜져 있어야 합니다.
pub fn brush(compositor: &Compositor, look: &Acrylic) -> Result<CompositionBrush> {
    let behind = CompositionEffectSourceParameter::Create(&HSTRING::from("Behind"))?;
    let lit = blend(D2D1_BLEND_MODE_COLOR, behind.cast()?, flood(look.tint, look.luminosity)?)?;
    let tinted = blend(D2D1_BLEND_MODE_LUMINOSITY, lit.cast()?, flood(look.tint, look.tint_opacity)?)?;
    let brush = compositor.CreateEffectFactory(&tinted)?.CreateBrush()?;
    brush.SetSourceParameter(&HSTRING::from("Behind"), &compositor.CreateHostBackdropBrush()?)?;
    brush.cast()
}

/// WinUI가 아크릴 대신 단색을 쓰는 때: 투명 효과를 껐거나, 배터리를 아끼는 중이거나, 합성기가
/// 효과를 빠르게 그리지 못합니다 (원격 데스크톱).
pub fn allowed() -> bool {
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: power는 지역 변수.
    let saving = unsafe { GetSystemPowerStatus(&mut power) }.is_ok() && power.SystemStatusFlag == 1;
    let effects = UISettings::new().and_then(|s| s.AdvancedEffectsEnabled()).unwrap_or(true);
    let fast = CompositionCapabilities::GetForCurrentView()
        .and_then(|c| c.AreEffectsFast())
        .unwrap_or(true);
    effects && !saving && fast
}
