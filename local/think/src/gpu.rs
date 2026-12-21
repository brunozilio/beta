use apple::gpu::{Buffer, Gpu, Library, Pass, Work};

const SOURCE: &str = concat!(
    include_str!("kernels/common.metal"),
    include_str!("kernels/quant.metal"),
    include_str!("kernels/mix.metal"),
    include_str!("kernels/gdn.metal"),
    include_str!("kernels/attend.metal"),
    include_str!("kernels/experts.metal"),
    include_str!("kernels/gemm.metal"),
    include_str!("kernels/planes.metal"),
    include_str!("kernels/parts.metal"),
    include_str!("kernels/repack.metal"),
    include_str!("kernels/tile.metal"),
    include_str!("kernels/sort.metal"),
    include_str!("kernels/moe.metal"),
    include_str!("kernels/ple.metal"),
    include_str!("kernels/draft.metal"),
    include_str!("kernels/top.metal"),
);

pub struct Device {
    gpu: Gpu,
    library: Library,
}

pub struct Batch<'a> {
    device: &'a Device,
    pass: Pass,
    sent: Vec<Pass>,
}

impl Device {
    pub fn open() -> Result<Device, String> {
        let gpu = Gpu::open()?;
        let library = gpu.library(SOURCE)?;
        Ok(Device { gpu, library })
    }

    pub fn zeros(&self, words: usize) -> Result<Buffer, String> {
        let mut buffer = self.gpu.buffer(words)?;
        buffer.bytes().fill(0);
        Ok(buffer)
    }

    pub fn bytes(&self, count: usize) -> Result<Buffer, String> {
        self.gpu.buffer(count.div_ceil(4))
    }

    pub fn floats(&self, values: &[f32]) -> Result<Buffer, String> {
        let mut buffer = self.gpu.buffer(values.len())?;
        buffer.write(values)?;
        Ok(buffer)
    }

    pub fn batch(&self) -> Result<Batch<'_>, String> {
        Ok(Batch {
            device: self,
            pass: self.gpu.pass()?,
            sent: Vec::new(),
        })
    }
}

impl Batch<'_> {
    pub fn call(
        &self,
        kernel: &str,
        shape: [[usize; 2]; 2],
        buffers: &[&Buffer],
        values: &[u32],
    ) -> Result<(), String> {
        let work = Work {
            kernel,
            groups: shape[0],
            threads: shape[1],
        };
        self.pass.run(&self.device.library, work, buffers, values)
    }

    pub fn call_from(
        &self,
        kernel: &str,
        threads: usize,
        buffers: &[&Buffer],
        values: &[u32],
        grid: (&Buffer, usize),
    ) -> Result<(), String> {
        let work = Work {
            kernel,
            groups: [1, 1],
            threads: [threads, 1],
        };
        self.pass
            .run_from(&self.device.library, work, buffers, values, grid)
    }

    pub fn submit(&mut self) -> Result<(), String> {
        let mut done = std::mem::replace(&mut self.pass, self.device.gpu.pass()?);
        done.send();
        self.sent.push(done);
        Ok(())
    }

    pub fn finish(mut self) -> Result<(), String> {
        self.pass.send();
        for pass in self.sent {
            pass.finish()?;
        }
        self.pass.finish()
    }
}

pub fn words(values: &[usize]) -> Vec<u32> {
    values.iter().map(|value| *value as u32).collect()
}
