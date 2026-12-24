mod common;

use std::fs;

use common::*;
use vector_index::data::generate;
use vector_index::random::Random;
use vector_index::{Config, Error, Index, Query, Strategy, repair_checksum};

/// A small index that has every part: several layers, copies and attributes.
fn sample() -> Index {
    let data = generate(CLUSTERED, 120, 3, 5, 0);
    let mut index = build(&data, Config { m: 3, ef_construction: 20, ..Config::default() });
    for i in 0..5 {
        index.insert(data.vector(i), 77).unwrap();
    }
    assert!(index.level(index.entry().unwrap()) >= 2);
    index
}

#[test]
fn a_loaded_index_is_equal_and_gives_equal_answers() {
    let (index, queries) = small(CLUSTERED, 1);
    let loaded = Index::from_bytes(&index.to_bytes()).unwrap();
    assert_eq!(loaded.to_bytes(), index.to_bytes());
    for strategy in [Strategy::Exact, Strategy::Post, Strategy::Through, Strategy::TwoHop, Strategy::Auto] {
        for i in 0..queries.len() {
            let query = Query::new(queries.vector(i), 10).filter(0..=399).strategy(strategy);
            assert_eq!(loaded.searcher().search(&query).unwrap(), index.searcher().search(&query).unwrap());
        }
    }
}

#[test]
fn an_empty_index_can_be_saved() {
    let empty = Index::new(5, Config::default()).unwrap();
    let mut loaded = Index::from_bytes(&empty.to_bytes()).unwrap();
    assert!(loaded.is_empty());
    loaded.insert(&[0.0; 5], 1).unwrap();
}

#[test]
fn saving_halfway_does_not_change_the_final_index() {
    let data = generate(CLUSTERED, 1000, 8, 3, 0);
    let whole = build(&data, Config::default());
    let mut half = Index::new(8, Config::default()).unwrap();
    for i in 0..1000 {
        if i == 500 {
            half = Index::from_bytes(&half.to_bytes()).unwrap();
        }
        half.insert(data.vector(i), attribute(i)).unwrap();
    }
    assert!(half.to_bytes() == whole.to_bytes());
}

#[test]
fn every_truncation_is_refused() {
    let bytes = sample().to_bytes();
    for length in 0..bytes.len() {
        assert!(Index::from_bytes(&bytes[..length]).is_err(), "length {length}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(Index::from_bytes(&longer).is_err());
}

#[test]
fn every_changed_byte_is_refused() {
    let mut bytes = sample().to_bytes();
    for position in 0..bytes.len() {
        for change in [0x01, 0x80, 0xFF] {
            bytes[position] ^= change;
            assert!(Index::from_bytes(&bytes).is_err(), "position {position}");
            bytes[position] ^= change;
        }
    }
    assert!(Index::from_bytes(&bytes).is_ok());
}

/// A wrong file with a right checksum. It may load, if the change is harmless, but it must
/// never panic, neither while loading nor while searching.
#[test]
fn a_wrong_file_with_a_valid_checksum_does_not_panic() {
    let original = sample().to_bytes();
    let mut random = Random::new(1);
    let (mut loaded, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let mut bytes = original.clone();
        for _ in 0..=random.below(3) {
            let position = 12 + random.below(bytes.len() as u64 - 16) as usize;
            bytes[position] = random.next_u64() as u8;
        }
        repair_checksum(&mut bytes);
        match Index::from_bytes(&bytes) {
            Ok(index) => {
                loaded += 1;
                for strategy in [Strategy::Through, Strategy::TwoHop, Strategy::Auto] {
                    let query = Query::new(&[0.5; 3], 10).filter(0..=300).strategy(strategy);
                    index.searcher().search(&query).unwrap();
                }
            }
            Err(_) => refused += 1,
        }
    }
    assert!(loaded > 1000 && refused > 1000, "{loaded} loaded, {refused} refused");
}

#[test]
fn a_huge_count_is_refused_before_memory_is_reserved() {
    let original = sample().to_bytes();
    for field in 0..9 {
        let mut bytes = original.clone();
        bytes[12 + field * 8..20 + field * 8].copy_from_slice(&(u64::MAX - 1).to_le_bytes());
        repair_checksum(&mut bytes);
        let result = Index::from_bytes(&bytes);
        // Field 4 is the seed. Another seed means other levels, so that is refused as well.
        assert!(matches!(result, Err(Error::Damaged(_))), "field {field}");
    }
}

#[test]
fn another_version_and_another_file_type_have_their_own_errors() {
    let mut bytes = sample().to_bytes();
    bytes[8] = 9;
    assert!(matches!(Index::from_bytes(&bytes), Err(Error::Version(9))));
    assert!(matches!(Index::from_bytes(b"\x89PNG\r\n\x1a\n and more"), Err(Error::Damaged(_))));
}

#[test]
fn save_replaces_the_file_and_leaves_nothing_behind() {
    let folder = std::env::temp_dir().join(format!("vector-index-test-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("sample.vindex");
    fs::write(&path, b"old content").unwrap();
    let index = sample();
    index.save(&path).unwrap();
    assert!(Index::load(&path).unwrap().to_bytes() == index.to_bytes());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    assert!(matches!(Index::load(folder.join("missing")), Err(Error::Io(_))));
    fs::remove_dir_all(&folder).unwrap();
}

/// A search would read the links of that node on a layer where it has none.
#[test]
fn a_link_to_a_node_below_its_layer_is_refused() {
    let index = sample();
    let mut bytes = index.to_bytes();
    let low = (0..120).find(|id| index.level(*id) == 0).unwrap();
    // The upper links are the last array but one. Five copies of eight bytes and the checksum follow.
    let blocks: usize = (0..120).map(|id| index.level(id)).sum();
    let start = bytes.len() - 4 - 5 * 8 - blocks * (3 + 1) * 4;
    let length = u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap());
    assert!((1..=3).contains(&length));
    bytes[start + 4..start + 8].copy_from_slice(&low.to_le_bytes());
    repair_checksum(&mut bytes);
    assert!(matches!(Index::from_bytes(&bytes), Err(Error::Damaged(what)) if what.contains("not on its layer")));
}
