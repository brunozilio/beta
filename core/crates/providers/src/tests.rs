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

#[test]
fn every_model_a_vendor_s_tier_names_has_a_price_so_its_cost_is_known() {
    let used = sdk::Usage {
        input: Some(1_000_000),
        ..Default::default()
    };
    for built in all() {
        let pricing = built.provider.pricing();
        for [provider, tier, model] in built.tiers.iter().filter(|[id, ..]| *id != "local") {
            let cost = pricing.cost(model, "2026-12-22", &used);
            assert!(cost.is_some(), "{provider} {tier} {model}");
        }
    }
}
