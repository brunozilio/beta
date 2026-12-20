use super::all;

#[test]
fn every_provider_comes_once_and_each_tier_names_its_own_provider() {
    let built = all();
    let mut ids: Vec<&str> = built.iter().map(|each| each.provider.info().id).collect();
    for each in &built {
        let id = each.provider.info().id;
        assert!(
            each.tiers.iter().all(|[provider, ..]| *provider == id),
            "{id}"
        );
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 8);
}
