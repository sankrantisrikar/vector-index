mod common;

use std::thread;

use common::*;
use vector_index::data::{Shape, generate};
use vector_index::{Config, Error, Event, Index, Query, Selection, Strategy};

const STRATEGIES: [Strategy; 5] =
    [Strategy::Exact, Strategy::Post, Strategy::Through, Strategy::TwoHop, Strategy::Auto];
const ALL: std::ops::RangeInclusive<u32> = 0..=u32::MAX;

#[test]
fn recall_stays_above_its_floor_for_every_seed() {
    for seed in 0..10 {
        for (shape, floor) in [(CLUSTERED, 0.97), (Shape::Uniform, 0.93)] {
            let (index, queries) = small(shape, seed);
            let mut searcher = index.searcher();
            let mut found = 0;
            for i in 0..queries.len() {
                let answer = searcher.search(&Query::new(queries.vector(i), 10)).unwrap();
                let truth = plain_exact(&index, queries.vector(i), 10, ALL);
                found += truth.iter().filter(|near| answer.contains(near)).count();
            }
            let recall = found as f64 / (10 * queries.len()) as f64;
            assert!(recall >= floor, "seed {seed} {shape:?}: recall {recall}");
        }
    }
}

#[test]
fn a_search_looks_at_a_small_part_of_the_vectors() {
    let data = generate(CLUSTERED, 20_000, 8, 4, 0);
    let index = build(&data, Config { ef_construction: 50, ..Config::default() });
    let mut searcher = index.searcher();
    searcher.search(&Query::new(data.vector(7), 1).effort(10)).unwrap();
    let work = searcher.work();
    assert!(!work.exact && work.distances < 1000, "{work:?}");
}

/// With ef = 1 the walk is greedy. It must not stop at the point where it starts.
#[test]
fn the_upper_layers_lead_close_to_the_query() {
    let data = generate(Shape::Uniform, 5000, 2, 9, 0);
    let index = build(&data, Config::default());
    let (mut start_total, mut middle_total) = (0.0, 0.0);
    for i in 0..50 {
        let mut events: Vec<Event> = vec![];
        let query = Query::new(data.vector(i), 1).effort(1);
        index.searcher().search_observed(&query, &mut events).unwrap();
        let start = events
            .iter()
            .find_map(|event| match event {
                Event::Start { layer: 0, node } => Some(*node),
                _ => None,
            })
            .unwrap();
        start_total += vector_index::squared_l2(data.vector(i), index.vector(start)).sqrt();
        middle_total += vector_index::squared_l2(data.vector(i), &[0.5, 0.5]).sqrt();
    }
    assert!(start_total < middle_total / 5.0, "{start_total} against {middle_total}");
}

#[test]
fn exact_equals_a_plain_sort() {
    let (index, queries) = small(CLUSTERED, 3);
    for range in [ALL, 0..=99, 5..=5, 2000..=3000] {
        for i in 0..20 {
            let query = Query::new(queries.vector(i), 10).filter(range.clone()).strategy(Strategy::Exact);
            let answer = index.searcher().search(&query).unwrap();
            assert_eq!(answer, plain_exact(&index, queries.vector(i), 10, range.clone()));
        }
    }
}

#[test]
fn every_strategy_returns_only_matching_vectors_in_order() {
    let (index, queries) = small(CLUSTERED, 5);
    for strategy in STRATEGIES {
        for range in [0..=0, 0..=9, 100..=399, 0..=999, 5000..=6000] {
            for i in 0..20 {
                let query = Query::new(queries.vector(i), 10).filter(range.clone()).strategy(strategy);
                let answer = index.searcher().search(&query).unwrap();
                assert!(answer.iter().all(|near| range.contains(&index.attribute(near.id))));
                assert!(answer.is_sorted() && answer.len() <= 10, "{strategy:?} {range:?}");
            }
        }
    }
}

#[test]
fn filtered_recall_stays_above_its_floor() {
    for seed in 0..3 {
        let (index, queries) = small(CLUSTERED, seed);
        for strategy in [Strategy::Post, Strategy::Through, Strategy::TwoHop, Strategy::Auto] {
            for range in [0..=99, 0..=499] {
                let recall = recall(&index, &queries, 64, range.clone(), strategy);
                assert!(recall >= 0.9, "seed {seed} {strategy:?} {range:?}: {recall}");
            }
        }
    }
}

#[test]
fn auto_scans_for_a_selective_filter_and_is_then_exact() {
    let (index, queries) = small(CLUSTERED, 6);
    let mut searcher = index.searcher();
    let query = Query::new(queries.vector(0), 10).filter(0..=4);
    let answer = searcher.search(&query).unwrap();
    assert!(searcher.work().exact);
    assert_eq!(answer, plain_exact(&index, queries.vector(0), 10, 0..=4));
}

/// Without diverse links, two far groups lose their connection. If the walk starts in the
/// other group, it finds no match at all, so `Auto` must scan.
#[test]
fn auto_is_complete_when_no_path_leads_to_the_matches() {
    let data = generate(Shape::Uniform, 2000, 2, 1, 0);
    let mut without_path = 0;
    for seed in 0..10 {
        let config = Config { m: 2, ef_construction: 20, selection: Selection::Closest, seed };
        let mut index = Index::new(2, config).unwrap();
        for i in 0..data.len() {
            let group = (i / 1000) as u32;
            index.insert(&[data.vector(i)[0] + 100.0 * group as f32, data.vector(i)[1]], group).unwrap();
        }
        let mut searcher = index.searcher();
        for group in 0..=1 {
            let query = Query::new(&[0.5, 0.5], 10).effort(10).filter(group..=group);
            let through = searcher.search(&query.clone().strategy(Strategy::Through)).unwrap();
            without_path += usize::from(through.len() < 10);
            assert_eq!(searcher.search(&query).unwrap().len(), 10, "seed {seed} group {group}");
        }
    }
    assert!(without_path > 0, "the case does not test the fallback any more");
}

#[test]
fn an_empty_index_and_k_zero_give_an_empty_answer() {
    let empty = Index::new(3, Config::default()).unwrap();
    let mut one = Index::new(3, Config::default()).unwrap();
    one.insert(&[1.0, 2.0, 3.0], 0).unwrap();
    for strategy in STRATEGIES {
        for filter in [None, Some(ALL)] {
            let query = Query { filter, ..Query::new(&[0.0; 3], 5).strategy(strategy) };
            assert!(empty.searcher().search(&query).unwrap().is_empty());
            assert!(one.searcher().search(&Query { k: 0, ..query }).unwrap().is_empty());
        }
    }
}

#[test]
fn k_and_effort_larger_than_the_index_return_everything() {
    let data = generate(CLUSTERED, 200, 4, 2, 0);
    let index = build(&data, Config::default());
    for strategy in STRATEGIES {
        for filter in [None, Some(ALL)] {
            let query = Query { filter, ..Query::new(data.vector(0), usize::MAX).effort(usize::MAX) };
            let answer = index.searcher().search(&query.strategy(strategy)).unwrap();
            assert_eq!(answer, plain_exact(&index, data.vector(0), 200, ALL), "{strategy:?}");
        }
    }
}

#[test]
#[allow(clippy::reversed_empty_ranges)]
fn a_reversed_range_matches_nothing() {
    let (index, queries) = small(CLUSTERED, 1);
    for strategy in STRATEGIES {
        let query = Query::new(queries.vector(0), 10).filter(9..=3).strategy(strategy);
        assert!(index.searcher().search(&query).unwrap().is_empty());
    }
}

#[test]
fn a_thousand_exact_copies_are_all_found_and_block_nothing() {
    let data = generate(CLUSTERED, 1000, 8, 8, 0);
    let mut index = build(&data, Config::default());
    for i in 0..1000 {
        index.insert(data.vector(500), i % 2).unwrap();
    }
    let mut searcher = index.searcher();
    let answer = searcher.search(&Query::new(data.vector(500), 1001)).unwrap();
    assert!(answer.iter().all(|near| near.distance == 0.0));
    assert_eq!(answer[0].id, 500);
    let other = searcher.search(&Query::new(data.vector(3), 1)).unwrap();
    assert_eq!(other[0].id, 3);
    // The node itself does not match, only its copies do.
    let even = Query::new(data.vector(500), 3).filter(0..=0);
    for strategy in STRATEGIES {
        let answer = searcher.search(&even.clone().strategy(strategy)).unwrap();
        assert!(answer.len() == 3 && answer.iter().all(|near| near.distance == 0.0), "{strategy:?}");
    }
    assert_eq!(index.unreachable(), 0);
}

#[test]
fn only_copies_of_one_vector() {
    let mut index = Index::new(2, Config::default()).unwrap();
    for _ in 0..300 {
        index.insert(&[1.0, -0.0], 7).unwrap();
        index.insert(&[1.0, 0.0], 7).unwrap();
    }
    let answer = index.searcher().search(&Query::new(&[0.0, 0.0], 600)).unwrap();
    assert_eq!(answer.iter().map(|near| near.id).collect::<Vec<_>>(), (0..600).collect::<Vec<_>>());
}

#[test]
fn bad_vectors_are_refused_and_change_nothing() {
    let data = generate(CLUSTERED, 50, 4, 2, 0);
    let mut index = build(&data, Config::default());
    let before = index.to_bytes();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.1e15, f32::MIN] {
        let vector = [0.0, 0.0, bad, 0.0];
        assert!(matches!(index.insert(&vector, 0), Err(Error::BadComponent { position: 2, .. })));
        assert!(matches!(index.searcher().search(&Query::new(&vector, 1)), Err(Error::BadComponent { .. })));
    }
    assert!(matches!(index.insert(&[0.0; 3], 0), Err(Error::Dimension { expected: 4, got: 3 })));
    assert!(matches!(index.searcher().search(&Query::new(&[], 1)), Err(Error::Dimension { .. })));
    assert_eq!(index.to_bytes(), before);
}

#[test]
fn the_largest_allowed_components_keep_distances_finite() {
    let mut index = Index::new(65_536, Config::default()).unwrap();
    index.insert(&vec![1e15; 65_536], 0).unwrap();
    let answer = index.searcher().search(&Query::new(&vec![-1e15; 65_536], 1)).unwrap();
    assert!(answer[0].distance.is_finite());
}

#[test]
fn invalid_settings_are_refused() {
    assert!(Index::new(0, Config::default()).is_err());
    assert!(Index::new(65_537, Config::default()).is_err());
    assert!(Index::new(4, Config { m: 1, ..Config::default() }).is_err());
    assert!(Index::new(4, Config { m: 16, ef_construction: 15, ..Config::default() }).is_err());
}

#[test]
fn eight_threads_get_the_same_answers_as_one() {
    let (index, queries) = small(CLUSTERED, 11);
    let search_all = |strategy| {
        let mut searcher = index.searcher();
        (0..queries.len())
            .map(|i| searcher.search(&Query::new(queries.vector(i), 10).filter(0..=299).strategy(strategy)).unwrap())
            .collect::<Vec<_>>()
    };
    let expected: Vec<_> = STRATEGIES.iter().map(|strategy| search_all(*strategy)).collect();
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for _ in 0..5 {
                    for (strategy, expected) in STRATEGIES.iter().zip(&expected) {
                        assert_eq!(&search_all(*strategy), expected);
                    }
                }
            });
        }
    });
}
