#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};

pub type Id = *mut c_void;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "objc")]
unsafe extern "C" {
    pub fn objc_msgSend();
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_getClass(name: *const c_char) -> Id;
    fn objc_retain(object: Id) -> Id;
    fn objc_release(object: Id);
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

macro_rules! send {
    ($to:expr, $name:literal $(, $value:expr => $kind:ty)* ; $out:ty) => {{
        let call: unsafe extern "C" fn($crate::objc::Id, $crate::objc::Id $(, $kind)*) -> $out =
            unsafe { std::mem::transmute($crate::objc::objc_msgSend as *const ()) };
        let selector = $crate::objc::selector($name);
        unsafe { call($to, selector $(, $value)*) }
    }};
}
pub(crate) use send;

pub fn class(name: &CStr) -> Id {
    unsafe { objc_getClass(name.as_ptr()) }
}

pub fn selector(name: &CStr) -> Id {
    unsafe { sel_registerName(name.as_ptr()) }
}

pub struct Owned(Id);

impl Owned {
    pub fn taken(id: Id) -> Option<Self> {
        (!id.is_null()).then_some(Owned(id))
    }

    pub fn kept(id: Id) -> Option<Self> {
        match id.is_null() {
            true => None,
            false => Some(Owned(unsafe { objc_retain(id) })),
        }
    }

    pub fn id(&self) -> Id {
        self.0
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { objc_release(self.0) }
    }
}

pub struct Pool(*mut c_void);

impl Pool {
    pub fn new() -> Self {
        Pool(unsafe { objc_autoreleasePoolPush() })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

pub fn string(text: &str) -> Result<Id, String> {
    let text = CString::new(text).map_err(|_| "a text for the system holds a zero byte")?;
    let class = unsafe { objc_getClass(c"NSString".as_ptr()) };
    let made = send!(class, c"stringWithUTF8String:", text.as_ptr() => *const c_char; Id);
    match made.is_null() {
        true => Err("the system refused a text".to_string()),
        false => Ok(made),
    }
}

pub fn described(error: Id) -> String {
    if error.is_null() {
        return "no reason given".to_string();
    }
    let text = send!(error, c"localizedDescription"; Id);
    if text.is_null() {
        return "no reason given".to_string();
    }
    let bytes = send!(text, c"UTF8String"; *const c_char);
    match bytes.is_null() {
        true => "no reason given".to_string(),
        false => unsafe { CStr::from_ptr(bytes) }
            .to_string_lossy()
            .into_owned(),
    }
}
