//! UI Automation runs only on the Chrome worker. Read control metadata, never
//! names, values, URLs, or the full document tree.
use crate::ffi::*;
use pilot::Area;
use std::{
    ptr,
    time::{Duration, Instant},
};

const PROVIDER_TIMEOUT_MS: u32 = 50;
const CACHE_TTL: Duration = Duration::from_secs(3);

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

// All successful COM getters below return an owned reference, including
// GetParentElement when the walk stops at a document or a window.
struct Owned(*mut ComObject);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { com_release(self.0) };
    }
}

impl Owned {
    fn from_result(hr: HRESULT, obj: *mut ComObject) -> Option<Self> {
        (hr >= 0 && !obj.is_null()).then(|| Self(obj))
    }

    unsafe fn get<T: Default>(&self, slot: usize) -> Option<T> {
        let method: unsafe extern "system" fn(*mut ComObject, *mut T) -> HRESULT =
            unsafe { std::mem::transmute(*(*self.0).vtbl.add(slot)) };
        let mut out = T::default();
        (unsafe { method(self.0, &mut out) } >= 0).then_some(out)
    }

    unsafe fn object(&self, slot: usize) -> Option<Self> {
        let object = unsafe { self.get::<*mut ComObject>(slot) }?;
        Self::from_result(0, object)
    }

    fn parent(&self, walker: &Self) -> Option<Self> {
        let f: unsafe extern "system" fn(
            *mut ComObject,
            *mut ComObject,
            *mut *mut ComObject,
        ) -> HRESULT = unsafe { std::mem::transmute(*(*walker.0).vtbl.add(3)) };
        let mut out = ptr::null_mut();
        Self::from_result(unsafe { f(walker.0, self.0, &mut out) }, out)
    }

    fn class_name(&self) -> Option<String> {
        let bstr = unsafe { self.get::<*mut u16>(30) }?;
        if bstr.is_null() {
            return Some(String::new());
        }
        let len = (unsafe { SysStringLen(bstr) } as usize).min(128);
        let result = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(bstr, len) });
        unsafe { SysFreeString(bstr) };
        Some(result)
    }

    fn runtime_id(&self) -> Option<Vec<i32>> {
        let array = unsafe { self.get::<*mut SafeArray>(4) }?;
        if array.is_null() {
            return None;
        }
        let a = unsafe { &*array };
        let len = a.rgsabound[0].c_elements as usize;
        let id = (a.c_dims == 1
            && a.cb_elements == 4
            && (1..=32).contains(&len)
            && !a.pv_data.is_null())
        .then(|| unsafe { std::slice::from_raw_parts(a.pv_data.cast::<i32>(), len) }.to_vec());
        unsafe { SafeArrayDestroy(array) };
        id
    }

    fn set_timeouts(&self) -> Option<()> {
        // IUIAutomation2::put_ConnectionTimeout / put_TransactionTimeout.
        for slot in [61, 63] {
            let set: unsafe extern "system" fn(*mut ComObject, u32) -> HRESULT =
                unsafe { std::mem::transmute(*(*self.0).vtbl.add(slot)) };
            if unsafe { set(self.0, PROVIDER_TIMEOUT_MS) } < 0 {
                return None;
            }
        }
        Some(())
    }
}

#[derive(Default)]
pub struct RegionCache {
    entries: Vec<(Vec<i32>, Area, Instant)>,
}

impl RegionCache {
    fn find(&mut self, id: &[i32], now: Instant) -> Option<Area> {
        self.entries
            .retain(|(_, _, at)| now.saturating_duration_since(*at) <= CACHE_TTL);
        let index = self.entries.iter().position(|(key, _, _)| key == id)?;
        self.entries.swap(0, index);
        Some(self.entries[0].1)
    }

    fn remember(&mut self, id: Vec<i32>, area: Area, now: Instant) {
        self.entries.retain(|(key, _, _)| *key != id);
        self.entries.truncate(1);
        self.entries.insert(0, (id, area, now));
    }
}

pub struct Automation {
    walker: Owned,
    client: Owned,
    _apartment: Apartment,
}

impl Automation {
    pub fn new() -> Option<Self> {
        if unsafe { CoInitializeEx(ptr::null_mut(), COINIT_MULTITHREADED) } < 0 {
            return None;
        }
        let apartment = Apartment;
        let mut obj = ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_CUI_AUTOMATION8,
                ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IUI_AUTOMATION2,
                &mut obj,
            )
        };
        let client = Owned::from_result(hr, obj)?;
        client.set_timeouts()?;
        let walker = unsafe { client.object(14) }?;
        Some(Self {
            walker,
            client,
            _apartment: apartment,
        })
    }

    pub fn focused(&self, top: HWND, pid: u32, cache: &mut RegionCache) -> Option<Area> {
        let elem = unsafe { self.client.object(8) }?;
        if unsafe { elem.get::<i32>(20) }? as u32 != pid {
            return None;
        }
        let kind = unsafe { elem.get::<i32>(21) }?;
        let class = elem.class_name()?;
        if kind == UIA_DOCUMENT_CONTROL_TYPE_ID || class == "Chrome_RenderWidgetHostHWND" {
            return Some(Area::Page);
        }
        let edit = kind == UIA_EDIT_CONTROL_TYPE_ID && class == "OmniboxViewViews";
        let id = elem.runtime_id();
        let start = Instant::now();
        if let Some(hit) = id.as_deref().and_then(|id| cache.find(id, start))
            && (hit == Area::Address) == edit
        {
            return Some(hit);
        }
        let area = self.walk(elem, top, edit, start)?;
        if let Some(id) = id {
            cache.remember(id, area, start);
        }
        Some(area)
    }

    fn walk(&self, mut cur: Owned, top: HWND, edit: bool, start: Instant) -> Option<Area> {
        let mut native_bar = false;
        for _ in 0..24 {
            if start.elapsed() > Duration::from_millis(u64::from(PROVIDER_TIMEOUT_MS)) {
                return None;
            }
            cur = cur.parent(&self.walker)?;
            let kind = unsafe { cur.get::<i32>(21) }?;
            if kind == UIA_DOCUMENT_CONTROL_TYPE_ID {
                return Some(Area::Page);
            }
            if kind == UIA_WINDOW_CONTROL_TYPE_ID {
                return (edit && native_bar && unsafe { cur.get::<HWND>(36) }? == top)
                    .then_some(Area::Address);
            }
            let class = cur.class_name()?;
            if class == "Chrome_RenderWidgetHostHWND" {
                return Some(Area::Page);
            }
            native_bar |= class == "LocationBarView" || class == "ToolbarView";
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_are_bounded_and_expire_even_when_another_element_remains_hot() {
        let start = Instant::now();
        let mut c = RegionCache::default();
        c.remember(vec![1], Area::Address, start);
        c.remember(vec![2], Area::Page, start);
        assert_eq!(c.find(&[1], start), Some(Area::Address));
        c.remember(vec![3], Area::Page, start + Duration::from_secs(2));
        assert_eq!(c.find(&[2], start), None);
        assert_eq!(c.find(&[1], start + Duration::from_secs(4)), None);
        assert_eq!(
            c.find(&[3], start + Duration::from_secs(4)),
            Some(Area::Page)
        );
    }
}
