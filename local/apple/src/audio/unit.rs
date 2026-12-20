#![allow(unsafe_code)]

use super::sound::{Description, Piece, Pieces, SAMPLE, format};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering};

const ENABLE_IO: u32 = 2003;
const STREAM_FORMAT: u32 = 8;
const INPUT_CALLBACK: u32 = 2005;
const RENDER_CALLBACK: u32 = 23;
const GLOBAL: u32 = 0;
const INPUT: u32 = 1;
const OUTPUT: u32 = 2;
const SPEAKER: u32 = 0;
const MICROPHONE: u32 = 1;
const MOST_HEARD_SECONDS: usize = 60;

type Unit = *mut c_void;

type Render = extern "C" fn(*mut c_void, *mut u32, *const c_void, u32, u32, *mut Pieces) -> i32;

#[repr(C)]
struct Callback {
    call: Render,
    user: *mut c_void,
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioComponentFindNext(after: *mut c_void, description: *const Description) -> *mut c_void;
    fn AudioComponentInstanceNew(component: *mut c_void, unit: *mut Unit) -> i32;
    fn AudioComponentInstanceDispose(unit: Unit) -> i32;
    fn AudioUnitSetProperty(
        unit: Unit,
        id: u32,
        scope: u32,
        element: u32,
        data: *const c_void,
        size: u32,
    ) -> i32;
    fn AudioUnitInitialize(unit: Unit) -> i32;
    fn AudioUnitUninitialize(unit: Unit) -> i32;
    fn AudioOutputUnitStart(unit: Unit) -> i32;
    fn AudioOutputUnitStop(unit: Unit) -> i32;
    fn AudioUnitRender(
        unit: Unit,
        flags: *mut u32,
        stamp: *const c_void,
        bus: u32,
        frames: u32,
        data: *mut Pieces,
    ) -> i32;
}

struct Shared {
    unit: AtomicPtr<c_void>,
    room: Mutex<Vec<f32>>,
    heard: Mutex<Vec<f32>>,
    ahead: Mutex<VecDeque<f32>>,
    most: usize,
}

pub struct Duplex {
    unit: Unit,
    shared: Box<Shared>,
}

unsafe impl Send for Duplex {}
unsafe impl Sync for Duplex {}

extern "C" fn heard(
    user: *mut c_void,
    flags: *mut u32,
    stamp: *const c_void,
    bus: u32,
    frames: u32,
    _data: *mut Pieces,
) -> i32 {
    let shared = unsafe { &*user.cast::<Shared>() };
    let Ok(mut room) = shared.room.try_lock() else {
        return 0;
    };
    room.resize(frames as usize, 0.0);
    let mut pieces = Pieces {
        count: 1,
        first: Piece {
            channels: 1,
            bytes: frames * SAMPLE,
            data: room.as_mut_ptr().cast(),
        },
    };
    let unit = shared.unit.load(Ordering::Acquire);
    let code = unsafe { AudioUnitRender(unit, flags, stamp, bus, frames, &mut pieces) };
    if code == 0
        && let Ok(mut kept) = shared.heard.try_lock()
        && kept.len() + room.len() <= shared.most
    {
        kept.extend_from_slice(&room);
    }
    0
}

extern "C" fn played(
    user: *mut c_void,
    _flags: *mut u32,
    _stamp: *const c_void,
    _bus: u32,
    frames: u32,
    data: *mut Pieces,
) -> i32 {
    let shared = unsafe { &*user.cast::<Shared>() };
    let piece = unsafe { &mut (*data).first };
    if piece.data.is_null() {
        return 0;
    }
    let count = (piece.bytes / SAMPLE).min(frames) as usize;
    let out = unsafe { std::slice::from_raw_parts_mut(piece.data.cast::<f32>(), count) };
    match shared.ahead.try_lock() {
        Ok(mut ahead) => out
            .iter_mut()
            .for_each(|sample| *sample = ahead.pop_front().unwrap_or(0.0)),
        Err(_) => out.fill(0.0),
    }
    0
}

fn checked(code: i32, doing: &str) -> Result<(), String> {
    match code {
        0 => Ok(()),
        _ => Err(format!(
            "could not {doing} (sound error {code}); check the microphone and the sound output of this Mac"
        )),
    }
}

fn set<T>(
    unit: Unit,
    (id, scope, element): (u32, u32, u32),
    value: &T,
    doing: &str,
) -> Result<(), String> {
    let size = std::mem::size_of::<T>() as u32;
    let data = (value as *const T).cast();
    checked(
        unsafe { AudioUnitSetProperty(unit, id, scope, element, data, size) },
        doing,
    )
}

fn made() -> Result<Unit, String> {
    let description = Description {
        kind: u32::from_be_bytes(*b"auou"),
        subtype: u32::from_be_bytes(*b"vpio"),
        maker: u32::from_be_bytes(*b"appl"),
        flags: 0,
        mask: 0,
    };
    let component = unsafe { AudioComponentFindNext(std::ptr::null_mut(), &description) };
    if component.is_null() {
        return Err("this Mac offers no voice processing for the microphone".to_string());
    }
    let mut unit: Unit = std::ptr::null_mut();
    checked(
        unsafe { AudioComponentInstanceNew(component, &mut unit) },
        "open the microphone",
    )?;
    Ok(unit)
}

impl Duplex {
    pub fn open(rate: u32) -> Result<Self, String> {
        let unit = made()?;
        let shared = Box::new(Shared {
            unit: AtomicPtr::new(unit),
            room: Mutex::new(Vec::new()),
            heard: Mutex::new(Vec::new()),
            ahead: Mutex::new(VecDeque::new()),
            most: rate as usize * MOST_HEARD_SECONDS,
        });
        let duplex = Duplex { unit, shared };
        duplex.wire(rate)?;
        Ok(duplex)
    }

    fn wire(&self, rate: u32) -> Result<(), String> {
        let unit = self.unit;
        let user = (&*self.shared as *const Shared).cast_mut().cast();
        set(
            unit,
            (ENABLE_IO, INPUT, MICROPHONE),
            &1u32,
            "turn on the microphone",
        )?;
        set(
            unit,
            (ENABLE_IO, OUTPUT, SPEAKER),
            &1u32,
            "turn on the speaker",
        )?;
        set(
            unit,
            (STREAM_FORMAT, OUTPUT, MICROPHONE),
            &format(rate),
            "set the microphone format",
        )?;
        set(
            unit,
            (STREAM_FORMAT, INPUT, SPEAKER),
            &format(rate),
            "set the speaker format",
        )?;
        let listening = Callback { call: heard, user };
        set(
            unit,
            (INPUT_CALLBACK, GLOBAL, SPEAKER),
            &listening,
            "listen to the microphone",
        )?;
        let playing = Callback { call: played, user };
        set(
            unit,
            (RENDER_CALLBACK, INPUT, SPEAKER),
            &playing,
            "feed the speaker",
        )?;
        checked(
            unsafe { AudioUnitInitialize(unit) },
            "prepare the microphone",
        )?;
        checked(
            unsafe { AudioOutputUnitStart(unit) },
            "start the microphone",
        )
    }

    pub fn heard(&self) -> Vec<f32> {
        match self.shared.heard.lock() {
            Ok(mut kept) => std::mem::take(&mut *kept),
            Err(_) => Vec::new(),
        }
    }

    pub fn play(&self, samples: &[f32]) -> Result<(), String> {
        let mut ahead = self.shared.ahead.lock().map_err(|_| "the speaker broke")?;
        ahead.extend(samples);
        Ok(())
    }

    pub fn hush(&self) {
        if let Ok(mut ahead) = self.shared.ahead.lock() {
            ahead.clear();
        }
    }

    pub fn playing(&self) -> bool {
        self.shared
            .ahead
            .lock()
            .is_ok_and(|ahead| !ahead.is_empty())
    }
}

impl Drop for Duplex {
    fn drop(&mut self) {
        unsafe {
            AudioOutputUnitStop(self.unit);
            AudioUnitUninitialize(self.unit);
            AudioComponentInstanceDispose(self.unit);
        }
    }
}
