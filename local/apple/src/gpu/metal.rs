#![allow(unsafe_code)]

use super::Work;
use crate::objc::{Id, Owned, Pool, described, send, string};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

const WORD: usize = 4;
const SHARED: usize = 0;
const COMPLETED: usize = 4;
const MOST_VALUES: usize = 1024;

#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> Id;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    width: usize,
    height: usize,
    depth: usize,
}

pub struct Gpu {
    device: Owned,
    queue: Owned,
}

pub struct Library {
    device: Owned,
    library: Owned,
    pipelines: RefCell<HashMap<String, Owned>>,
}

pub struct Buffer {
    held: Owned,
    words: usize,
}

pub struct Pass {
    commands: Owned,
    encoder: Owned,
    ended: bool,
    sent: bool,
}

impl Gpu {
    pub fn open() -> Result<Self, String> {
        let device = Owned::taken(unsafe { MTLCreateSystemDefaultDevice() })
            .ok_or("this Mac offers no GPU to the program")?;
        let queue = Owned::taken(send!(device.id(), c"newCommandQueue"; Id))
            .ok_or("the GPU refused a command queue; close other programs and try again")?;
        Ok(Gpu { device, queue })
    }

    pub fn library(&self, source: &str) -> Result<Library, String> {
        let _pool = Pool::new();
        let source = string(source)?;
        let mut error: Id = std::ptr::null_mut();
        let made = send!(self.device.id(), c"newLibraryWithSource:options:error:",
            source => Id, std::ptr::null_mut() => Id, &mut error => *mut Id; Id);
        let library = Owned::taken(made)
            .ok_or_else(|| format!("the GPU code did not compile: {}", described(error)))?;
        let device = Owned::kept(self.device.id()).ok_or("the GPU went away")?;
        Ok(Library {
            device,
            library,
            pipelines: RefCell::new(HashMap::new()),
        })
    }

    pub fn buffer(&self, words: usize) -> Result<Buffer, String> {
        let bytes = words
            .max(1)
            .checked_mul(WORD)
            .ok_or("a GPU buffer is too large")?;
        let made = send!(self.device.id(), c"newBufferWithLength:options:",
            bytes => usize, SHARED => usize; Id);
        let held = Owned::taken(made).ok_or_else(|| {
            format!("the GPU has no room for {bytes} bytes; close other programs and try again")
        })?;
        Ok(Buffer { held, words })
    }

    pub fn pass(&self) -> Result<Pass, String> {
        let _pool = Pool::new();
        let commands = Owned::kept(send!(self.queue.id(), c"commandBuffer"; Id))
            .ok_or("the GPU refused a command buffer")?;
        let encoder = Owned::kept(send!(commands.id(), c"computeCommandEncoder"; Id))
            .ok_or("the GPU refused a command encoder")?;
        Ok(Pass {
            commands,
            encoder,
            ended: false,
            sent: false,
        })
    }
}

impl Library {
    fn pipeline(&self, name: &str) -> Result<Id, String> {
        if let Some(found) = self.pipelines.borrow().get(name) {
            return Ok(found.id());
        }
        let _pool = Pool::new();
        let function = send!(self.library.id(), c"newFunctionWithName:", string(name)? => Id; Id);
        let function =
            Owned::taken(function).ok_or_else(|| format!("no GPU kernel is named {name}"))?;
        let mut error: Id = std::ptr::null_mut();
        let made = send!(self.device.id(), c"newComputePipelineStateWithFunction:error:",
            function.id() => Id, &mut error => *mut Id; Id);
        let pipeline = Owned::taken(made)
            .ok_or_else(|| format!("the GPU refused the kernel {name}: {}", described(error)))?;
        let id = pipeline.id();
        self.pipelines
            .borrow_mut()
            .insert(name.to_string(), pipeline);
        Ok(id)
    }
}

impl Buffer {
    pub fn words(&self) -> usize {
        self.words
    }

    fn start(&self) -> *mut c_void {
        send!(self.held.id(), c"contents"; *mut c_void)
    }

    fn fits(&self, count: usize) -> Result<(), String> {
        match count <= self.words {
            true => Ok(()),
            false => Err(format!(
                "{count} values do not fit a GPU buffer of {}",
                self.words
            )),
        }
    }

    pub fn write(&mut self, values: &[f32]) -> Result<(), String> {
        self.fits(values.len())?;
        let to = self.start().cast::<f32>();
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), to, values.len()) };
        Ok(())
    }

    pub fn write_words(&mut self, values: &[u32]) -> Result<(), String> {
        self.fits(values.len())?;
        let to = self.start().cast::<u32>();
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), to, values.len()) };
        Ok(())
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        let to = self.start().cast::<u8>();
        unsafe { std::slice::from_raw_parts_mut(to, self.words * WORD) }
    }

    pub fn read(&self, count: usize) -> Result<Vec<f32>, String> {
        self.fits(count)?;
        let from = self.start().cast::<f32>();
        Ok(unsafe { std::slice::from_raw_parts(from, count) }.to_vec())
    }
}

fn size(of: [usize; 2]) -> Size {
    Size {
        width: of[0],
        height: of[1],
        depth: 1,
    }
}

impl Pass {
    pub fn run(
        &self,
        library: &Library,
        work: Work,
        buffers: &[&Buffer],
        values: &[u32],
    ) -> Result<(), String> {
        if work.groups.contains(&0) {
            return self.bind(library, &work, buffers, values).map(|_| ());
        }
        let encoder = self.bind(library, &work, buffers, values)?;
        send!(encoder, c"dispatchThreadgroups:threadsPerThreadgroup:",
            size(work.groups) => Size, size(work.threads) => Size; ());
        Ok(())
    }

    pub fn run_from(
        &self,
        library: &Library,
        work: Work,
        buffers: &[&Buffer],
        values: &[u32],
        grid: (&Buffer, usize),
    ) -> Result<(), String> {
        let (from, word) = grid;
        from.fits(word + 3)?;
        let encoder = self.bind(library, &work, buffers, values)?;
        send!(encoder, c"dispatchThreadgroupsWithIndirectBuffer:indirectBufferOffset:threadsPerThreadgroup:",
            from.held.id() => Id, word * WORD => usize, size(work.threads) => Size; ());
        Ok(())
    }

    fn bind(
        &self,
        library: &Library,
        work: &Work,
        buffers: &[&Buffer],
        values: &[u32],
    ) -> Result<Id, String> {
        if self.ended {
            return Err(format!(
                "{} came after its pass was sent; start another",
                work.kernel
            ));
        }
        if values.is_empty() || values.len() > MOST_VALUES {
            return Err(format!("{} takes 1 to {MOST_VALUES} values", work.kernel));
        }
        let pipeline = library.pipeline(work.kernel)?;
        let room = send!(pipeline, c"maxTotalThreadsPerThreadgroup"; usize);
        let asked = work.threads[0] * work.threads[1];
        if asked == 0 || asked > room {
            return Err(format!(
                "{} asks {asked} threads of {room}; this GPU cannot run it",
                work.kernel
            ));
        }
        let encoder = self.encoder.id();
        send!(encoder, c"setComputePipelineState:", pipeline => Id; ());
        for (index, buffer) in buffers.iter().enumerate() {
            send!(encoder, c"setBuffer:offset:atIndex:",
                buffer.held.id() => Id, 0 => usize, index => usize; ());
        }
        send!(encoder, c"setBytes:length:atIndex:",
            values.as_ptr().cast() => *const c_void, values.len() * WORD => usize,
            buffers.len() => usize; ());
        Ok(encoder)
    }

    pub fn send(&mut self) {
        let _pool = Pool::new();
        self.end();
        if !self.sent {
            send!(self.commands.id(), c"commit"; ());
            self.sent = true;
        }
    }

    pub fn finish(mut self) -> Result<(), String> {
        let _pool = Pool::new();
        self.send();
        send!(self.commands.id(), c"waitUntilCompleted"; ());
        match send!(self.commands.id(), c"status"; usize) {
            COMPLETED => Ok(()),
            _ => Err(format!(
                "the GPU stopped: {}",
                described(send!(self.commands.id(), c"error"; Id))
            )),
        }
    }

    fn end(&mut self) {
        if !self.ended {
            send!(self.encoder.id(), c"endEncoding"; ());
            self.ended = true;
        }
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        self.end();
    }
}
