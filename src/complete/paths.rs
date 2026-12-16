//! Directory candidates for a query, drawn from the same resolution pipeline
//! `dx resolve` uses so the two never disagree.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::resolve::Resolver;

pub fn complete(resolver: &Resolver, query: &str) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut output = Vec::new();

    for path in resolver.collect_completion_candidates(query) {
        if seen.insert(path.clone()) {
            output.push(path);
        }
    }

    output
}
