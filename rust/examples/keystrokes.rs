//! How long a check takes, so a form can run one on every keystroke:
//!
//!     cargo run --release --example keystrokes

use std::hint::black_box;
use std::time::Instant;

use laravel_bank::{bic, iban, routing};

fn time(name: &str, run: impl Fn()) {
    run();
    let times = 200_000;
    let start = Instant::now();
    for _ in 0..times {
        run();
    }
    println!("{name:<44} {:8.2} µs", start.elapsed().as_secs_f64() * 1e6 / f64::from(times));
}

fn main() {
    let number = "GB82WEST12345698765432";
    time("an IBAN", || {
        black_box(iban::check(black_box(number)));
    });
    time("an IBAN typed a key at a time (22 checks)", || {
        for n in 1..=number.len() {
            black_box(iban::check(black_box(&number[..n])));
        }
    });
    time("a BIC", || {
        black_box(bic::check(black_box("DEUTDEFF500")));
    });
    time("a US routing number", || {
        black_box(routing::check("us_aba", black_box("011000015")).unwrap());
    });
}
