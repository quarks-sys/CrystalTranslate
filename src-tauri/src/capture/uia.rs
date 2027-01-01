/// Stage 1: Windows UI Automation selection extraction (2-8ms, zero clipboard pollution)
pub fn try_get_selected_text_uia() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        use windows::core::Interface;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
        };

        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let need_uninit = hr.is_ok();

        let result = (|| -> Option<String> {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let focused = automation.GetFocusedElement().ok()?;
            let pattern_unk = focused.GetCurrentPattern(UIA_TextPatternId).ok()?;
            let text_pattern: IUIAutomationTextPattern = pattern_unk.cast().ok()?;
            let ranges = text_pattern.GetSelection().ok()?;
            let count = ranges.Length().ok()?;
            if count <= 0 {
                return None;
            }
            let mut combined = String::new();
            for i in 0..count {
                if let Ok(range) = ranges.GetElement(i) {
                    if let Ok(bstr) = range.GetText(16_384) {
                        let piece = bstr.to_string();
                        if !piece.is_empty() {
                            if !combined.is_empty() {
                                combined.push('\n');
                            }
                            combined.push_str(&piece);
                        }
                    }
                }
            }
            if combined.trim().is_empty() {
                None
            } else {
                Some(combined)
            }
        })();

        if need_uninit {
            CoUninitialize();
        }
        result
    }

    #[cfg(not(windows))]
    None
}

/// Whether the focused control is a password box that Windows can recognize
pub fn focus_is_password() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .and_then(|automation| automation.GetFocusedElement())
            .and_then(|element| element.CurrentIsPassword())
            .is_ok_and(|b| b.as_bool());
        if initialized {
            CoUninitialize();
        }
        result
    }

    #[cfg(not(windows))]
    false
}
