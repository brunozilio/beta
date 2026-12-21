use super::{Gpu, Work};

const DOUBLE: &str = "#include <metal_stdlib>
using namespace metal;
kernel void twice(device const float *x [[buffer(0)]], device float *y [[buffer(1)]],
                  constant uint &n [[buffer(2)]], uint i [[thread_position_in_grid]]) {
    if (i < n) y[i] = 2 * x[i];
}";

fn twice(threads: usize) -> Result<Vec<f32>, String> {
    let gpu = Gpu::open()?;
    let library = gpu.library(DOUBLE)?;
    let mut from = gpu.buffer(3)?;
    from.write(&[1.0, 2.0, 3.0])?;
    let to = gpu.buffer(3)?;
    let pass = gpu.pass()?;
    let work = Work {
        kernel: "twice",
        groups: [1, 1],
        threads: [threads, 1],
    };
    pass.run(&library, work, &[&from, &to], &[3])?;
    pass.finish()?;
    to.read(3)
}

#[test]
fn a_kernel_runs_and_its_answer_is_read_back() {
    assert_eq!(twice(8), Ok(vec![2.0, 4.0, 6.0]));
}

#[test]
fn more_threads_than_the_gpu_takes_are_refused() {
    assert!(twice(1 << 20).is_err());
}

#[test]
fn code_that_does_not_compile_says_why() {
    let gpu = Gpu::open().expect("a Mac has a GPU");
    let error = gpu.library("kernel void broken(").err().unwrap_or_default();
    assert!(error.contains("did not compile"), "{error}");
}

#[test]
fn a_write_or_a_read_past_the_end_is_refused() {
    let gpu = Gpu::open().expect("a Mac has a GPU");
    let mut buffer = gpu.buffer(2).expect("room for two");
    assert!(buffer.write(&[0.0; 3]).is_err());
    assert!(buffer.read(3).is_err());
    assert_eq!(buffer.words(), 2);
}

#[test]
fn a_pass_left_unfinished_is_dropped_cleanly() {
    let gpu = Gpu::open().expect("a Mac has a GPU");
    drop(gpu.pass().expect("a pass"));
}

#[test]
fn a_grid_written_in_a_buffer_sizes_the_dispatch() -> Result<(), String> {
    let gpu = Gpu::open()?;
    let library = gpu.library(DOUBLE)?;
    let mut from = gpu.buffer(3)?;
    from.write(&[1.0, 2.0, 3.0])?;
    let to = gpu.buffer(3)?;
    let mut grid = gpu.buffer(4)?;
    grid.write_words(&[9, 1, 1, 1])?;
    let pass = gpu.pass()?;
    let work = Work {
        kernel: "twice",
        groups: [0, 0],
        threads: [1, 1],
    };
    pass.run_from(&library, work, &[&from, &to], &[2], (&grid, 1))?;
    pass.finish()?;
    assert_eq!(to.read(3)?, vec![2.0, 0.0, 0.0]);
    Ok(())
}
