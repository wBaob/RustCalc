//! Calculation speed without drawing or history updates.
//! Run with `cargo bench`, or `cargo bench -- scientific` for one group.

use bigdecimal::BigDecimal as D;
use criterion::{Criterion, criterion_group, criterion_main};
use rustcalc::standard::Operator;
use rustcalc::{Angle, precise};
use std::hint::black_box;

fn standard(c: &mut Criterion) {
    let mut group = c.benchmark_group("standard");
    for n in [12, 101, 1234567, 42] {
        let divisor = if n == 42 { 5 } else { 4 };
        group.bench_function(format!("({n} + 7) × 3 ÷ {divisor} − 7"), |b| {
            b.iter(|| {
                let [a, plus, times, by] = black_box([n, 7, 3, divisor]).map(D::from);
                let value = Operator::Add.apply(a, plus.clone()).unwrap();
                let value = Operator::Multiply.apply(value, times).unwrap();
                let value = Operator::Divide.apply(value, by).unwrap();
                Operator::Subtract.apply(value, plus).unwrap()
            })
        });
    }
    group.finish();
}

fn scientific(c: &mut Criterion) {
    let mut group = c.benchmark_group("scientific");
    group.sample_size(20);
    for expression in [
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
        "fact(0.5)",
    ] {
        group.bench_function(expression, |b| {
            b.iter(|| precise::compute(black_box(expression), Angle::Degrees).unwrap())
        });
    }
    group.finish();
}

criterion_group!(benches, standard, scientific);
criterion_main!(benches);
