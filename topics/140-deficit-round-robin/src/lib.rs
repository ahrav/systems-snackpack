//! FIFO scheduling by request count or charged cost.
//!
//! Positive u32 costs and quanta keep each carried deficit below a u32 cost.
//! Visits are atomic; callers enqueue between visits. Empty queues reset credit.
//! ```
//! use deficit_round_robin::{Policy, Scheduler};
//! let mut s = Scheduler::new(vec![1500, 1500], Policy::Drr);
//! for _ in 0..6 { s.enqueue(0, 500); }
//! for _ in 0..2 { s.enqueue(1, 1500); }
//! let mut order = Vec::new();
//! while s.visit(|i, _| order.push(i)) {}
//! assert_eq!(order, [0, 0, 0, 1, 0, 0, 0, 1]);
//! ```
use std::collections::VecDeque;

/// Dispatch by request count or by accumulated cost credit.
#[derive(Clone, Copy)]
pub enum Policy {
    /// One FIFO job per active visit.
    RoundRobin,
    /// Add quantum and dispatch every head job that fits.
    Drr,
}

/// Single-owner scheduler. Tenant IDs index the configured quanta.
pub struct Scheduler {
    queues: Vec<VecDeque<u32>>,
    quantum: Vec<u32>,
    deficit: Vec<u64>,
    active: VecDeque<usize>,
    policy: Policy,
}

impl Scheduler {
    /// Construct with positive quanta. Panics on a zero quantum.
    pub fn new(quantum: Vec<u32>, policy: Policy) -> Self {
        assert!(quantum.iter().all(|&q| q > 0));
        Self {
            queues: vec![VecDeque::new(); quantum.len()],
            deficit: vec![0; quantum.len()],
            active: VecDeque::new(),
            quantum,
            policy,
        }
    }

    /// Append a positive cost. Panics on a zero cost or invalid tenant.
    pub fn enqueue(&mut self, tenant: usize, cost: u32) {
        assert!(cost > 0);
        if self.queues[tenant].is_empty() {
            self.active.push_back(tenant);
        }
        self.queues[tenant].push_back(cost);
    }

    /// Complete one active visit, emitting departures. Returns false when idle.
    ///
    /// A DRR visit can emit zero jobs when credit is below the head cost.
    pub fn visit(&mut self, mut emit: impl FnMut(usize, u32)) -> bool {
        let Some(i) = self.active.pop_front() else {
            return false;
        };
        match self.policy {
            Policy::RoundRobin => emit(i, self.queues[i].pop_front().unwrap()),
            Policy::Drr => {
                self.deficit[i] += u64::from(self.quantum[i]);
                while let Some(&cost) = self.queues[i].front() {
                    if u64::from(cost) > self.deficit[i] {
                        break;
                    }
                    self.deficit[i] -= u64::from(cost);
                    self.queues[i].pop_front();
                    emit(i, cost);
                }
            }
        }
        if self.queues[i].is_empty() {
            self.deficit[i] = 0;
        } else {
            self.active.push_back(i);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credit_carries_and_empty_resets() {
        let mut s = Scheduler::new(vec![1000], Policy::Drr);
        s.enqueue(0, 1500);
        let mut out = Vec::new();
        s.visit(|_, c| out.push(c));
        assert!(out.is_empty());
        s.visit(|_, c| out.push(c));
        assert_eq!(out, [1500]);
        assert_eq!(s.deficit, [0]);
        s.enqueue(0, 1500);
        s.visit(|_, c| out.push(c));
        assert_eq!(out, [1500]);
        s.visit(|_, c| out.push(c));
        assert_eq!(out, [1500, 1500]);
    }

    #[test]
    fn active_membership_and_reactivation_order() {
        let mut s = Scheduler::new(vec![2, 2], Policy::Drr);
        s.enqueue(1, 1);
        s.enqueue(1, 1);
        s.enqueue(0, 3);
        let mut out = Vec::new();
        s.visit(|i, _| out.push(i));
        s.enqueue(1, 2);
        s.visit(|i, _| out.push(i));
        s.visit(|i, _| out.push(i));
        s.visit(|i, _| out.push(i));
        assert_eq!(out, [1, 1, 1, 0]);
        assert!(!s.visit(|_, _| panic!("idle")));
    }

    #[test]
    fn weighted_service_and_residual_identity() {
        let mut s = Scheduler::new(vec![7, 14], Policy::Drr);
        for i in 0..2 {
            for k in 0..1000 {
                s.enqueue(i, 1 + (k % 11));
            }
        }
        let mut sent = [0_u64; 2];
        for round in 1..=100 {
            for _ in 0..2 {
                s.visit(|i, c| sent[i] += u64::from(c));
            }
            for (i, &service) in sent.iter().enumerate() {
                assert_eq!(service + s.deficit[i], round * u64::from(s.quantum[i]));
                assert!(s.deficit[i] < u64::from(*s.queues[i].front().unwrap()));
            }
        }
    }

    #[test]
    fn maximum_values_use_wide_credit() {
        let mut s = Scheduler::new(vec![u32::MAX - 1], Policy::Drr);
        s.enqueue(0, u32::MAX);
        assert!(s.visit(|_, _| panic!("insufficient credit")));
        let mut out = Vec::new();
        s.visit(|_, c| out.push(c));
        assert_eq!(out, [u32::MAX]);
        assert_eq!(s.deficit, [0]);
    }

    #[test]
    #[should_panic]
    fn zero_quantum_rejected() {
        Scheduler::new(vec![0], Policy::Drr);
    }

    #[test]
    #[should_panic]
    fn zero_cost_rejected() {
        Scheduler::new(vec![1], Policy::Drr).enqueue(0, 0);
    }
}
