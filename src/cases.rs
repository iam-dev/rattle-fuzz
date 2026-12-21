use crate::project::Property;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use sha2::{Digest, Sha256};
fn number(r: &mut impl Rng, lo: u64, hi: u64) -> u64 {
    match r.random_range(0..10) {
        0 => lo,
        1 => hi,
        2 => lo.saturating_add(1).min(hi),
        3 => hi.saturating_sub(1).max(lo),
        _ => r.random_range(lo..=hi),
    }
}
pub fn stream(p: &Property, seed: u64) -> impl Iterator<Item = Vec<u64>> + '_ {
    let key = Sha256::new()
        .chain_update(b"rf-v1")
        .chain_update(seed.to_le_bytes())
        .chain_update(p.name.as_bytes())
        .finalize();
    let mut r = ChaCha8Rng::from_seed(key.into());
    p.fixtures
        .iter()
        .cloned()
        .chain(std::iter::repeat_with(move || {
            if let Some(depth) = p.args[0].depth {
                let len = r.random_range(0..=depth);
                (0..len).map(|_| number(&mut r, 0, 255)).collect()
            } else {
                p.args
                    .iter()
                    .map(|a| number(&mut r, a.min, a.max()))
                    .collect()
            }
        }))
}

// Try deleting contiguous action chunks before reducing individual values.
// Every candidate strictly decreases length or a component and respects bounds.
pub fn smaller<'a>(p: &'a Property, x: &'a [u64]) -> impl Iterator<Item = Vec<u64>> + 'a {
    let chunks = std::iter::successors(Some(if p.vector() { x.len() } else { 0 }), |&n| {
        (n > 1).then(|| n.div_ceil(2))
    })
    .filter(|&n| n > 0)
    .flat_map(move |n| {
        (0..x.len()).step_by(n).map(move |i| {
            let mut v = x.to_vec();
            v.drain(i..(i + n).min(x.len()));
            v
        })
    });
    let values = x.iter().enumerate().flat_map(move |(i, &v)| {
        let min = if p.vector() { 0 } else { p.args[i].min };
        let mut candidates = vec![
            min,
            min.saturating_add(1),
            min + (v - min) / 2,
            v.saturating_sub(1),
        ];
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .into_iter()
            .filter(move |&y| y >= min && y < v)
            .map(move |y| {
                let mut result = x.to_vec();
                result[i] = y;
                result
            })
    });
    chunks.chain(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str) -> Property {
        serde_json::from_value(serde_json::json!({"name":name,"args":[{"type":"u64","min":9}],"smoke":[9],"fixtures":[[42]]})).unwrap()
    }
    #[test]
    fn distinct_stable_streams() {
        let draw = |name| stream(&sample(name), 98).take(16).collect::<Vec<_>>();
        let a = draw("first");
        assert_eq!(a[0], vec![42]);
        assert_eq!(a, draw("first"));
        assert_ne!(a, draw("second"));
    }
    #[test]
    fn values_and_reductions_stay_in_bounds() {
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let p = sample("wide");
        for _ in 0..100 {
            assert_eq!(number(&mut rng, u64::MAX, u64::MAX), u64::MAX);
            let v = number(&mut rng, 9, u64::MAX);
            assert!(v >= 9);
            for candidate in smaller(&p, &[v]) {
                assert!(candidate[0] < v && p.valid(&candidate))
            }
        }
        assert!(smaller(&p, &[9]).next().is_none());
    }
}
