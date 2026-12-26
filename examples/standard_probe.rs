use bigdecimal::{BigDecimal as D, Zero};
use rustcalc::standard::Operator;

fn main() {
    for _ in 0..9 {
        for n in [12, 101, 1234567, 42] {
            let start = std::time::Instant::now();
            let mut last = D::zero();
            for _ in 0..50000 {
                let [a, b, c, d] =
                    std::hint::black_box([n, 7, 3, if n == 42 { 5 } else { 4 }]).map(D::from);
                let v = Operator::Add.apply(a, b.clone()).unwrap();
                let v = Operator::Multiply.apply(v, c).unwrap();
                let v = Operator::Divide.apply(v, d).unwrap();
                last = std::hint::black_box(Operator::Subtract.apply(v, b).unwrap());
            }
            let t = start.elapsed().as_nanos() as f64 / 50000.;
            assert_eq!(
                last * if n == 42 { 5i32 } else { 4 },
                3 * n - if n == 42 { 14 } else { 7 }
            );
            print!("{t:.2} ");
        }
        println!();
    }
}
