//! Locates relative timestamp bucketing and next-threshold helpers.
use crate::engine::{Query, index::Index, one};
use iced_x86::{Instruction, Mnemonic};
use serde::{Deserialize, Serialize};

const MONTHS_PER_DAY_NUM: f64 = 4800.0;
const MONTHS_PER_DAY_DEN: f64 = 146097.0;
const NEXT_THRESHOLD_SECS: f64 = 44.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timestamps {
    pub bucket: usize,
    pub next_threshold: usize,
}

pub fn find(index: &Index) -> Result<Timestamps, String> {
    let query = Query::new(index);
    let rel_fns = index.naming("crates/intl/src/relative.rs");
    let mut bucket_candidates = Vec::new();
    let mut next_candidates = Vec::new();
    let mut seen_callees = Vec::new();

    for &func in &rel_fns {
        let code = index.code(func);
        if code
            .iter()
            .any(|ins| query.loads_f64(ins, Mnemonic::Movsd, NEXT_THRESHOLD_SECS))
        {
            next_candidates.push(func);
        }
        for callee in query.distinct_callees(func) {
            if seen_callees.contains(&callee) {
                continue;
            }
            seen_callees.push(callee);
            let callee_code = index.code(callee);
            if is_bucket_fn(query, &callee_code) {
                bucket_candidates.push(callee);
            }
        }
    }

    Ok(Timestamps {
        bucket: one(bucket_candidates, "relative timestamp bucket")?,
        next_threshold: one(next_candidates, "relative timestamp next threshold")?,
    })
}

fn is_bucket_fn(query: Query<'_>, code: &[Instruction]) -> bool {
    let has_mul = code
        .iter()
        .any(|ins| query.loads_f64(ins, Mnemonic::Mulsd, MONTHS_PER_DAY_NUM));
    let has_div = code
        .iter()
        .any(|ins| query.loads_f64(ins, Mnemonic::Divsd, MONTHS_PER_DAY_DEN));
    has_mul && has_div
}
