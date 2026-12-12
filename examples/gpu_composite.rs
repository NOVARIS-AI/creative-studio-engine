use creative_studio_engine::{
    gpu_compute::PremultipliedRgba,
    wgpu_backend::WgpuCompositor,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let compositor = WgpuCompositor::new_blocking()?;
    let source = vec![
        PremultipliedRgba {
            r: 0.5,
            g: 0.0,
            b: 0.0,
            a: 0.5,
        };
        4
    ];
    let destination = vec![
        PremultipliedRgba {
            r: 0.0,
            g: 0.0,
            b: 0.25,
            a: 0.5,
        };
        4
    ];
    let output = compositor.composite(2, 2, &source, &destination)?;
    println!("GPU adapter: {}", compositor.adapter_name());
    println!("First composited pixel: {:?}", output[0]);
    Ok(())
}
