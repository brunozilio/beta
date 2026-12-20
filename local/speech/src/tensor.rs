use apple::gpu::{Buffer, Gpu, Library, Pass, Work};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const ROWS: usize = 32;
const SOURCE: &str = concat!(
    include_str!("kernels/common.metal"),
    include_str!("kernels/conv.metal"),
    include_str!("kernels/shape.metal"),
    include_str!("kernels/norm.metal"),
    include_str!("kernels/sequence.metal"),
    include_str!("kernels/wave.metal"),
    include_str!("kernels/hear.metal"),
);

type Shelf = Rc<RefCell<HashMap<usize, Vec<Buffer>>>>;

pub fn wide(columns: usize) -> usize {
    columns.next_multiple_of(8)
}

struct Held {
    buffer: Option<Buffer>,
    shelf: Option<Shelf>,
}

impl Drop for Held {
    fn drop(&mut self) {
        if let (Some(buffer), Some(shelf)) = (self.buffer.take(), &self.shelf) {
            let size = buffer.words();
            shelf.borrow_mut().entry(size).or_default().push(buffer);
        }
    }
}

#[derive(Clone)]
pub struct Tensor {
    held: Rc<Held>,
    pub rows: usize,
    pub columns: usize,
}

impl Tensor {
    pub fn buffer(&self) -> Result<&Buffer, String> {
        self.held
            .buffer
            .as_ref()
            .ok_or_else(|| "a tensor lost its buffer".to_string())
    }

    pub fn read(&self) -> Result<Vec<f32>, String> {
        let stride = wide(self.columns);
        let all = self.buffer()?.read(self.rows * stride)?;
        let rows = all.chunks(stride).flat_map(|row| &row[..self.columns]);
        Ok(rows.copied().collect())
    }
}

pub struct Machine {
    gpu: Gpu,
    library: Library,
    shelf: Shelf,
}

pub struct Run<'a> {
    machine: &'a Machine,
    pass: Pass,
}

fn padded(values: &[f32], rows: usize, columns: usize) -> Vec<f32> {
    let stride = wide(columns);
    let mut all = vec![0.0; rows.next_multiple_of(ROWS) * stride];
    for (to, from) in all.chunks_mut(stride).zip(values.chunks(columns)) {
        to[..columns].copy_from_slice(from);
    }
    all
}

impl Machine {
    pub fn open() -> Result<Self, String> {
        let gpu = Gpu::open()?;
        let library = gpu.library(SOURCE)?;
        Ok(Machine {
            gpu,
            library,
            shelf: Shelf::default(),
        })
    }

    fn kept(&self, buffer: Buffer, rows: usize, columns: usize, shelf: Option<Shelf>) -> Tensor {
        Tensor {
            held: Rc::new(Held {
                buffer: Some(buffer),
                shelf,
            }),
            rows,
            columns,
        }
    }

    pub fn tensor(&self, values: &[f32], rows: usize, columns: usize) -> Result<Tensor, String> {
        if rows == 0 || columns == 0 || values.len() != rows * columns {
            return Err(format!(
                "{} values do not make {rows} rows of {columns}",
                values.len()
            ));
        }
        let all = padded(values, rows, columns);
        let mut buffer = self.gpu.buffer(all.len())?;
        buffer.write(&all)?;
        Ok(self.kept(buffer, rows, columns, None))
    }

    pub fn raw(&self, values: &[f32]) -> Result<Tensor, String> {
        let mut buffer = self.gpu.buffer(values.len())?;
        buffer.write(values)?;
        Ok(self.kept(buffer, 1, values.len(), None))
    }

    pub fn index(&self, values: &[u32]) -> Result<Tensor, String> {
        let mut buffer = self.gpu.buffer(values.len())?;
        buffer.write_words(values)?;
        Ok(self.kept(buffer, 1, values.len(), None))
    }

    pub fn run(&self) -> Result<Run<'_>, String> {
        Ok(Run {
            machine: self,
            pass: self.gpu.pass()?,
        })
    }
}

impl Run<'_> {
    pub fn machine(&self) -> &Machine {
        self.machine
    }

    pub fn blank(&self, rows: usize, columns: usize) -> Result<Tensor, String> {
        let size = rows.next_multiple_of(ROWS) * wide(columns);
        let found = self
            .machine
            .shelf
            .borrow_mut()
            .get_mut(&size)
            .and_then(Vec::pop);
        let buffer = match found {
            Some(buffer) => buffer,
            None => self.machine.gpu.buffer(size)?,
        };
        let shelf = Some(Rc::clone(&self.machine.shelf));
        Ok(self.machine.kept(buffer, rows, columns, shelf))
    }

    pub fn call(&self, work: Work, tensors: &[&Tensor], values: &[u32]) -> Result<(), String> {
        let buffers: Vec<&Buffer> = tensors
            .iter()
            .map(|tensor| tensor.buffer())
            .collect::<Result<_, _>>()?;
        self.pass.run(&self.machine.library, work, &buffers, values)
    }

    pub fn finish(self) -> Result<(), String> {
        self.pass.finish()
    }
}

#[cfg(test)]
mod tests;
