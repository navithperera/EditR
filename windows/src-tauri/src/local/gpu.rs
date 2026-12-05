//! The graphics cards Phi-4-mini can run on. DirectML would otherwise take whichever card Windows
//! lists first, which on a laptop with a separate card (Intel Arc, NVIDIA, AMD) is often the
//! processor's own graphics. Windows lists them fastest first when asked for high performance, so
//! Automatic takes the first; Settings › On-Device AI offers the others and the processor.
use serde::Serialize;

/// One card, as GenAI's `luid` provider option names it ("high:low") and as the owner sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Adapter {
    pub luid: String,
    pub name: String,
    /// Its own memory in bytes; the processor's graphics share the PC's instead.
    pub memory: u64,
    /// A separate card rather than the processor's graphics.
    pub discrete: bool,
}

/// What runs Phi-4-mini, as kept in the app's settings (`phiAdapter`).
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    /// The fastest card.
    Automatic,
    /// The processor, without DirectML.
    Processor,
    /// A card by its LUID.
    Card(String),
}

impl Choice {
    pub fn from_setting(value: Option<&str>) -> Choice {
        match value {
            None | Some("") | Some("auto") => Choice::Automatic,
            Some("cpu") => Choice::Processor,
            Some(luid) => Choice::Card(luid.to_owned()),
        }
    }
    pub fn setting(&self) -> String {
        match self {
            Choice::Automatic => "auto".into(),
            Choice::Processor => "cpu".into(),
            Choice::Card(luid) => luid.clone(),
        }
    }
    /// The card to load on: none for the processor; a chosen card no longer there means the
    /// fastest one.
    pub fn card<'a>(&self, adapters: &'a [Adapter]) -> Option<&'a Adapter> {
        match self {
            Choice::Processor => None,
            Choice::Card(luid) => adapters
                .iter()
                .find(|a| &a.luid == luid)
                .or(adapters.first()),
            Choice::Automatic => adapters.first(),
        }
    }
}

/// A card with at least this much memory of its own is a separate one.
const DISCRETE: u64 = 1 << 30;

/// The PC's graphics cards, fastest first, without Windows' software renderer.
pub fn adapters() -> Vec<Adapter> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Graphics::Dxgi::*;
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory6>() else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for i in 0.. {
            let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                i,
                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
            ) else {
                break;
            };
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(128);
            let memory = desc.DedicatedVideoMemory as u64;
            found.push(Adapter {
                luid: format!("{}:{}", desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart),
                name: String::from_utf16_lossy(&desc.Description[..end])
                    .trim()
                    .to_owned(),
                memory,
                discrete: memory >= DISCRETE,
            });
        }
        found
    }
    #[cfg(not(windows))]
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(luid: &str, discrete: bool) -> Adapter {
        Adapter {
            luid: luid.into(),
            name: luid.into(),
            memory: if discrete { 4 << 30 } else { 128 << 20 },
            discrete,
        }
    }

    #[test]
    fn the_choice_finds_its_card() {
        let cards = [card("0:5001", true), card("0:6002", false)];
        assert_eq!(Choice::from_setting(None), Choice::Automatic);
        assert_eq!(Choice::Automatic.card(&cards), Some(&cards[0]));
        assert_eq!(Choice::from_setting(Some("cpu")).card(&cards), None);
        let integrated = Choice::from_setting(Some("0:6002"));
        assert_eq!(integrated.card(&cards), Some(&cards[1]));
        assert_eq!(integrated.setting(), "0:6002");
        // A card that was removed falls back to the fastest.
        assert_eq!(Choice::Card("0:9".into()).card(&cards), Some(&cards[0]));
    }

    #[test]
    fn this_pc_lists_its_cards() {
        // Every Windows PC EditR runs on has at least one; nothing is asserted about which.
        for adapter in adapters() {
            assert!(!adapter.name.is_empty());
            assert!(adapter.luid.contains(':'));
        }
    }
}
