//! Fit one legal SNES BG tilemap row. Callers split at row, bank and ownership boundaries.
use std::ops::RangeInclusive;

#[derive(Default, Clone, Copy)]
struct Fit {
    clocks: u64,
    count: usize,
    next: usize,
}

fn fit(cells: &[usize], setup: u32, per_cell: u32) -> Result<Vec<RangeInclusive<usize>>, String> {
    if per_cell == 0 || cells.iter().any(|&c| c >= 32) || cells.windows(2).any(|w| w[0] >= w[1]) {
        return Err(
            "expected nonzero cell cost and increasing distinct indices in one 32-cell row".into(),
        );
    }
    let mut suffix = vec![Fit::default(); cells.len() + 1];
    for first in (0..cells.len()).rev() {
        let mut best = None;
        for last in first..cells.len() {
            let next = suffix[last + 1];
            let width = (cells[last] - cells[first] + 1) as u64;
            let clocks = u64::from(setup) + width * u64::from(per_cell) + next.clocks;
            // On equal cost, retain fewer writes to the VRAM address port.
            let candidate = Fit {
                clocks,
                count: next.count + 1,
                next: last + 1,
            };
            if best.is_none_or(|prev: Fit| (clocks, candidate.count) < (prev.clocks, prev.count)) {
                best = Some(candidate);
            }
        }
        suffix[first] = best.unwrap();
    }
    let mut spans = Vec::new();
    let mut first = 0;
    while first < cells.len() {
        let next = suffix[first].next;
        spans.push(cells[first]..=cells[next - 1]);
        first = next;
    }
    Ok(spans)
}

pub(crate) fn run(args: &[String]) -> Result<String, String> {
    let cost = |flag| {
        crate::flag_value(args, flag)
            .ok_or_else(|| format!("expected {flag} <clocks>"))?
            .parse::<u32>()
            .map_err(|_| format!("invalid {flag}"))
    };
    let setup = cost("--setup")?;
    let per_cell = cost("--cell")?;
    let list =
        crate::flag_value(args, "--dirty").ok_or("expected --dirty <comma-separated indices>")?;
    let cells = if list.is_empty() {
        vec![]
    } else {
        list.split(',')
            .map(|s| s.parse::<usize>().map_err(|_| format!("invalid cell {s}")))
            .collect::<Result<Vec<_>, _>>()?
    };
    let spans = fit(&cells, setup, per_cell)?;
    let words: usize = spans.iter().map(|s| s.end() - s.start() + 1).sum();
    let price = |writes: usize, words: usize| {
        writes as u64 * u64::from(setup) + words as u64 * u64::from(per_cell)
    };
    Ok(format!(
        "Input cost model: setup {setup}, cell {per_cell}. Spans {spans:?}, {words} words, {} clocks; separate {} clocks, full row {} clocks.",
        price(spans.len(), words),
        price(cells.len(), cells.len()),
        price(1, 32)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_rows_match_every_possible_partition() {
        for mask in 1..256 {
            let cells: Vec<_> = (0..8).filter(|i| mask & (1 << i) != 0).collect();
            for (s, b) in [(0, 5), (3, 7), (4, 2), (48, 16), (u32::MAX, 1)] {
                let spans = fit(&cells, s, b).unwrap();
                let cost = |n: usize, w: usize| u64::from(s) * n as u64 + u64::from(b) * w as u64;
                let actual = cost(
                    spans.len(),
                    spans.iter().map(|r| r.end() - r.start() + 1).sum(),
                );
                let mut best = u64::MAX;
                for cuts in 0..1 << (cells.len() - 1) {
                    let mut words = 1;
                    let mut spans = 1;
                    for (i, pair) in cells.windows(2).enumerate() {
                        if cuts & (1 << i) != 0 {
                            spans += 1;
                            words += 1;
                        } else {
                            words += pair[1] - pair[0];
                        }
                    }
                    best = best.min(cost(spans, words));
                }
                assert_eq!(actual, best);
            }
        }
        assert!(fit(&[], 48, 16).unwrap().is_empty());
        for cells in [&[31, 32][..], &[4, 4], &[3, 1]] {
            assert!(fit(cells, 48, 16).is_err());
        }
    }
}
