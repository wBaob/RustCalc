#![allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
enum Angle {
    Degrees,
    Radians,
    Gradians,
}
#[path = "../src/gui/precise.rs"]
mod precise;
fn main() {
    for _ in 0..8 {
        for (k, e) in [
            "123456789*987654321",
            "1/7",
            "2^100",
            "sqrt(2)",
            "sqrt(2)^2",
            "sin(37)",
            "tan(89)",
            "sin(1000000030)",
            "ln(2)",
            "asin(1/2)",
            "sinh(1)",
            "fact(50)",
            "ln(3)",
            "asin(1/3)",
            "sinh(1.25)",
        ]
        .iter()
        .enumerate()
        {
            let count = if k < 3 { 500 } else { 40 };
            let t = std::time::Instant::now();
            for _ in 0..count {
                std::hint::black_box(
                    precise::compute(std::hint::black_box(e), Angle::Degrees).unwrap(),
                );
            }
            println!(
                "{} {:.1} {}",
                k,
                t.elapsed().as_nanos() as f64 / count as f64,
                precise::display(&precise::compute(e, Angle::Degrees).unwrap())
            );
        }
    }
}
