#![cfg(feature = "network")]

use sinf::network::Networks;

#[test]
fn cached_routes_and_dns_match_live_queries() {
    let Ok(mut networks) = Networks::new_with_refreshed_list() else {
        return;
    };
    assert_eq!(networks.routes_cached(), networks.routes());
    assert_eq!(networks.dns_servers_cached(), networks.dns_servers());
    networks.refresh(false);
    assert_eq!(networks.routes_cached(), networks.routes());
    assert_eq!(networks.dns_servers_cached(), networks.dns_servers());
}
