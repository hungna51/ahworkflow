//! KH-32 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; item 27, K10): cache prices live in
//! `models-options.json`; an empty one is the input price.

use std::collections::BTreeMap;

use ahw_core::ai::models::{ModelOptions, Models};

#[test]
fn kh32_empty_cache_prices_are_the_input_price_and_a_set_one_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let models = Models::open(dir.path().join("models.json"));
    let options = ModelOptions::default();
    let p = options.cache_prices(3.0);
    assert_eq!((p.read, p.write_5m, p.write_1h), (3.0, 3.0, 3.0));

    let set = ModelOptions {
        price_cache_read: Some(0.2),
        ..ModelOptions::default()
    };
    models
        .save_options(&BTreeMap::from([("m1".to_owned(), set)]))
        .unwrap();
    let again = Models::open(dir.path().join("models.json")).load_options();
    let p = again["m1"].cache_prices(3.0);
    assert_eq!((p.read, p.write_5m, p.write_1h), (0.2, 3.0, 3.0));
}
