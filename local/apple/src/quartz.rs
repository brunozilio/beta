#![allow(unsafe_code)]

use crate::objc::{self, Id, Owned, Pool, send};
use std::ffi::{CStr, c_char, c_void};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub origin: Point,
    pub width: f64,
    pub height: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetActiveDisplayList(most: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayBounds(display: u32) -> Rect;
    fn CGWindowListCopyWindowInfo(options: u32, relative_to: u32) -> Id;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGEventCreateMouseEvent(source: Id, kind: u32, at: Point, button: u32) -> Id;
    fn CGEventCreateKeyboardEvent(source: Id, code: u16, down: bool) -> Id;
    fn CGEventCreateScrollWheelEvent2(
        source: Id,
        units: u32,
        count: u32,
        first: i32,
        second: i32,
        third: i32,
    ) -> Id;
    fn CGEventKeyboardSetUnicodeString(event: Id, length: usize, text: *const u16);
    fn CGEventSetFlags(event: Id, flags: u64);
    fn CGEventSetLocation(event: Id, at: Point);
    fn CGEventSetIntegerValueField(event: Id, field: u32, value: i64);
    fn CGEventPostToPid(pid: i32, event: Id);
    fn CGEventPost(tap: u32, event: Id);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

const ON_SCREEN_WITHOUT_DESKTOP: u32 = 1 | 16;
const CLICK_STATE: u32 = 1;
const WINDOWS_UNDER_POINTER: [u32; 2] = [91, 92];

#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub id: u32,
    pub pid: i32,
    pub layer: i64,
    pub owner: String,
    pub title: String,
    pub bounds: Rect,
}

#[derive(Debug, Clone, Copy)]
pub enum Sent<'a> {
    Mouse {
        kind: u32,
        button: u32,
        at: Point,
        clicks: i64,
        window: u32,
    },
    Scroll {
        at: Point,
        lines: (i32, i32),
    },
    Key {
        code: u16,
        down: bool,
        text: Option<&'a str>,
    },
}

pub fn displays() -> Vec<Rect> {
    let mut found = [0u32; 16];
    let mut count = 0;
    if unsafe { CGGetActiveDisplayList(16, found.as_mut_ptr(), &mut count) } != 0 {
        return Vec::new();
    }
    let found = found.iter().take(count as usize);
    found
        .map(|each| unsafe { CGDisplayBounds(*each) })
        .collect()
}

fn read(text: Id) -> String {
    if text.is_null() {
        return String::new();
    }
    let bytes = send!(text, c"UTF8String"; *const c_char);
    if bytes.is_null() {
        return String::new();
    }
    let text = unsafe { CStr::from_ptr(bytes) };
    text.to_string_lossy().into_owned()
}

fn entry(dictionary: Id, key: &str) -> Id {
    match objc::string(key) {
        Ok(key) => send!(dictionary, c"objectForKey:", key => Id; Id),
        Err(_) => std::ptr::null_mut(),
    }
}

fn number(dictionary: Id, key: &str) -> f64 {
    let value = entry(dictionary, key);
    match value.is_null() {
        true => 0.0,
        false => send!(value, c"doubleValue"; f64),
    }
}

pub fn windows() -> Vec<Listed> {
    let _pool = Pool::new();
    let list = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_WITHOUT_DESKTOP, 0) };
    let Some(list) = Owned::taken(list) else {
        return Vec::new();
    };
    let count = send!(list.id(), c"count"; usize);
    let each = (0..count).map(|at| send!(list.id(), c"objectAtIndex:", at => usize; Id));
    each.map(|window| {
        let bounds = entry(window, "kCGWindowBounds");
        let edge = |key| match bounds.is_null() {
            true => 0.0,
            false => number(bounds, key),
        };
        Listed {
            id: number(window, "kCGWindowNumber") as u32,
            pid: number(window, "kCGWindowOwnerPID") as i32,
            layer: number(window, "kCGWindowLayer") as i64,
            owner: read(entry(window, "kCGWindowOwnerName")),
            title: read(entry(window, "kCGWindowName")),
            bounds: Rect {
                origin: Point {
                    x: edge("X"),
                    y: edge("Y"),
                },
                width: edge("Width"),
                height: edge("Height"),
            },
        }
    })
    .collect()
}

fn running(pid: i32) -> Id {
    let class = objc::class(c"NSRunningApplication");
    send!(class, c"runningApplicationWithProcessIdentifier:", pid => i32; Id)
}

pub fn bundle_of(pid: i32) -> String {
    let _pool = Pool::new();
    let app = running(pid);
    match app.is_null() {
        true => String::new(),
        false => read(send!(app, c"bundleIdentifier"; Id)),
    }
}

pub fn bundle_at(path: &str) -> String {
    let _pool = Pool::new();
    let Ok(path) = objc::string(path) else {
        return String::new();
    };
    let class = objc::class(c"NSBundle");
    let bundle = send!(class, c"bundleWithPath:", path => Id; Id);
    match bundle.is_null() {
        true => String::new(),
        false => read(send!(bundle, c"bundleIdentifier"; Id)),
    }
}

pub fn activate(pid: i32) {
    let _pool = Pool::new();
    let app = running(pid);
    if !app.is_null() {
        send!(app, c"activateWithOptions:", 2 => usize; bool);
    }
}

pub fn may_control() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

pub fn may_capture() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() }
}

fn made(sent: Sent) -> Id {
    let none = std::ptr::null_mut();
    match sent {
        Sent::Mouse {
            kind,
            button,
            at,
            clicks,
            window,
        } => {
            let event = unsafe { CGEventCreateMouseEvent(none, kind, at, button) };
            if !event.is_null() {
                unsafe { CGEventSetIntegerValueField(event, CLICK_STATE, clicks) };
                for field in WINDOWS_UNDER_POINTER {
                    unsafe { CGEventSetIntegerValueField(event, field, i64::from(window)) };
                }
            }
            event
        }
        Sent::Scroll { at, lines } => {
            let event = unsafe { CGEventCreateScrollWheelEvent2(none, 1, 2, lines.0, lines.1, 0) };
            if !event.is_null() {
                unsafe { CGEventSetLocation(event, at) };
            }
            event
        }
        Sent::Key { code, down, text } => {
            let event = unsafe { CGEventCreateKeyboardEvent(none, code, down) };
            if let Some(text) = text.filter(|_| !event.is_null()) {
                let units: Vec<u16> = text.encode_utf16().collect();
                unsafe { CGEventKeyboardSetUnicodeString(event, units.len(), units.as_ptr()) };
            }
            event
        }
    }
}

pub fn post(to: Option<i32>, sent: Sent, flags: u64) -> Result<(), String> {
    let event = made(sent);
    if event.is_null() {
        return Err("the system refused to make an input event".to_string());
    }
    unsafe {
        CGEventSetFlags(event, flags);
        match to {
            Some(pid) => CGEventPostToPid(pid, event),
            None => CGEventPost(0, event),
        }
        CFRelease(event);
    }
    Ok(())
}
