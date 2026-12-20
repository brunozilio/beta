#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const LINEAR: u32 = u32::from_be_bytes(*b"lpcm");
const FLOAT_PACKED: u32 = 1 | 8;
const SAMPLE: u32 = 4;
const TAIL_PARTS: u32 = 5;
const STUCK: Duration = Duration::from_secs(5);

type Queue = *mut c_void;

#[repr(C)]
struct Format {
    rate: f64,
    kind: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    channel_bits: u32,
    reserved: u32,
}

#[repr(C)]
struct Piece {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

type Played = extern "C" fn(*mut c_void, Queue, *mut Piece);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewOutput(
        format: *const Format,
        played: Played,
        user: *mut c_void,
        run_loop: *mut c_void,
        mode: *mut c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, bytes: u32, piece: *mut *mut Piece) -> i32;
    fn AudioQueueEnqueueBuffer(
        queue: Queue,
        piece: *mut Piece,
        packets: u32,
        descriptions: *const c_void,
    ) -> i32;
    fn AudioQueueFreeBuffer(queue: Queue, piece: *mut Piece) -> i32;
    fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
    fn AudioQueueStop(queue: Queue, now: u8) -> i32;
    fn AudioQueueDispose(queue: Queue, now: u8) -> i32;
}

#[derive(Default)]
struct Waiting {
    pieces: Mutex<usize>,
    played: Condvar,
}

pub struct Speaker {
    queue: Queue,
    waiting: Arc<Waiting>,
    rate: u32,
}

extern "C" fn played(user: *mut c_void, queue: Queue, piece: *mut Piece) {
    let waiting = unsafe { &*user.cast::<Waiting>() };
    unsafe { AudioQueueFreeBuffer(queue, piece) };
    if let Ok(mut pieces) = waiting.pieces.lock() {
        *pieces = pieces.saturating_sub(1);
    }
    waiting.played.notify_all();
}

fn checked(code: i32, doing: &str) -> Result<(), String> {
    match code {
        0 => Ok(()),
        _ => Err(format!(
            "could not {doing} (sound error {code}); check the sound output of this Mac"
        )),
    }
}

impl Speaker {
    pub fn open(rate: u32) -> Result<Self, String> {
        let format = Format {
            rate: f64::from(rate),
            kind: LINEAR,
            flags: FLOAT_PACKED,
            packet_bytes: SAMPLE,
            packet_frames: 1,
            frame_bytes: SAMPLE,
            channels: 1,
            channel_bits: SAMPLE * 8,
            reserved: 0,
        };
        let waiting = Arc::new(Waiting::default());
        let user = Arc::as_ptr(&waiting).cast_mut().cast();
        let none = std::ptr::null_mut();
        let mut queue: Queue = none;
        let code = unsafe { AudioQueueNewOutput(&format, played, user, none, none, 0, &mut queue) };
        checked(code, "open the speaker")?;
        Ok(Speaker {
            queue,
            waiting,
            rate,
        })
    }

    pub fn play(&self, samples: &[f32]) -> Result<(), String> {
        for part in samples.chunks(self.rate.max(1) as usize) {
            self.enqueue(part)?;
        }
        checked(
            unsafe { AudioQueueStart(self.queue, std::ptr::null()) },
            "start the speaker",
        )
    }

    fn enqueue(&self, samples: &[f32]) -> Result<(), String> {
        let bytes = u32::try_from(std::mem::size_of_val(samples))
            .map_err(|_| "a piece of sound is too long")?;
        let mut piece: *mut Piece = std::ptr::null_mut();
        let code = unsafe { AudioQueueAllocateBuffer(self.queue, bytes, &mut piece) };
        checked(code, "keep a piece of sound")?;
        unsafe {
            std::ptr::copy_nonoverlapping(samples.as_ptr(), (*piece).data.cast(), samples.len());
            (*piece).size = bytes;
        }
        self.count(1)?;
        let code = unsafe { AudioQueueEnqueueBuffer(self.queue, piece, 0, std::ptr::null()) };
        if code != 0 {
            unsafe { AudioQueueFreeBuffer(self.queue, piece) };
            self.count(-1)?;
        }
        checked(code, "play a piece of sound")
    }

    fn count(&self, by: isize) -> Result<(), String> {
        let mut pieces = self
            .waiting
            .pieces
            .lock()
            .map_err(|_| "the speaker broke")?;
        *pieces = pieces.saturating_add_signed(by);
        Ok(())
    }

    pub fn finish(self) -> Result<(), String> {
        self.play(&vec![0.0; (self.rate / TAIL_PARTS) as usize])?;
        let mut pieces = self
            .waiting
            .pieces
            .lock()
            .map_err(|_| "the speaker broke")?;
        while *pieces > 0 {
            let (held, late) = self
                .waiting
                .played
                .wait_timeout(pieces, STUCK)
                .map_err(|_| "the speaker broke")?;
            if late.timed_out() {
                return Err(
                    "the speaker stopped answering; check the sound output of this Mac".to_string(),
                );
            }
            pieces = held;
        }
        drop(pieces);
        checked(unsafe { AudioQueueStop(self.queue, 0) }, "finish the sound")
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}
