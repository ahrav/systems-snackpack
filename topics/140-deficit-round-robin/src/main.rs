//! Trace protocol and fresh-process scheduler benchmark. See README.md.
use deficit_round_robin::{Policy, Scheduler};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn csv(s: &str) -> Vec<u32> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.split(',').map(|n| n.parse().unwrap()).collect()
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "trace") {
        for line in io::stdin().lock().lines() {
            let line = line.unwrap();
            let (quantum, rows) = line.split_once('|').unwrap();
            let mut s = Scheduler::new(csv(quantum), Policy::Drr);
            for (i, row) in rows.split(';').enumerate() {
                for c in csv(row) {
                    s.enqueue(i, c);
                }
            }
            let mut out = Vec::new();
            while s.visit(|i, c| out.push(format!("{i},{c}"))) {}
            println!("{}", out.join(";"));
        }
        return;
    }
    let workload = args.get(1).map(String::as_str).unwrap_or("unequal");
    let policy_arg = args.get(2).map(String::as_str).unwrap_or("1500");
    let (policy, q) = if policy_arg == "rr" {
        (Policy::RoundRobin, 1)
    } else {
        (Policy::Drr, policy_arg.parse().unwrap())
    };
    let repetitions = 20_u64;
    let jobs = 32 * 4096;
    let mut nanos = 0;
    let mut visits = 0;
    let mut total = 0;
    for _ in 0..repetitions {
        let mut s = Scheduler::new(vec![q; 32], policy);
        let mut expected = 0;
        for i in 0..32 {
            for j in 0..4096 {
                let c = match workload {
                    "equal" => 512,
                    "unequal" => {
                        if i % 2 == 0 {
                            500
                        } else {
                            1500
                        }
                    }
                    "variable" => [64, 128, 512, 1500][(i + j) % 4],
                    _ => panic!("unknown workload"),
                };
                s.enqueue(i, c);
                expected += u64::from(c);
            }
        }
        let mut bytes = 0;
        let mut count = 0;
        let start = Instant::now();
        while s.visit(|_, c| {
            bytes += u64::from(c);
            count += 1;
        }) {
            visits += 1;
        }
        nanos += start.elapsed().as_nanos();
        black_box((bytes, count));
        assert_eq!(bytes, expected);
        assert_eq!(count, jobs);
        total += bytes;
    }
    println!(
        "{{\"workload\":\"{workload}\",\"policy\":\"{policy_arg}\",\"ns_per_job\":{},\"visits\":{visits},\"jobs\":{},\"bytes\":{total}}}",
        nanos as f64 / (jobs * repetitions) as f64,
        jobs * repetitions
    );
}
