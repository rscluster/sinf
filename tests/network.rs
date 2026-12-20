// This test verifies that networks are not loaded by default.

#![cfg(feature = "network")]

use sinf::network::Networks;

mod common;

#[test]
fn test_networks() {
    let Some(mut networks) = common::skip_unsupported(Networks::new()) else {
        return;
    };
    assert_eq!(networks.len(), 0);
    networks.refresh(false);
    assert_ne!(networks.len(), 0);
}

#[test]
fn test_mac_addr() {
    let Some(mut networks) = common::skip_unsupported(Networks::new()) else {
        return;
    };
    networks.refresh(false);
    assert_ne!(networks.len(), 0);
    assert!(
        networks
            .iter()
            .any(|(_, n)| !n.mac_address().is_unspecified()),
        "no interface reported a MAC address"
    );
}

#[test]
fn test_network_link_details_accessors() {
    let Some(mut networks) = common::skip_unsupported(Networks::new()) else {
        return;
    };
    networks.refresh(false);
    assert_ne!(networks.len(), 0);
    for data in networks.values() {
        let _ = data.duplex();
        let _ = data.carrier();
        let _ = data.carrier_changes();
        let _ = data.rx_dropped();
        let _ = data.tx_dropped();
        let _ = data.rx_multicast();
        let _ = data.tx_multicast();
        let _ = data.collisions();
        let _ = data.rx_fifo_errors();
        let _ = data.tx_fifo_errors();
    }
}

#[test]
fn test_neighbors_does_not_panic() {
    let Some(mut networks) = common::skip_unsupported(Networks::new()) else {
        return;
    };
    networks.refresh(false);
    let neighbors = networks.neighbors();
    for neighbor in neighbors {
        let _ = neighbor.ip;
        let _ = neighbor.mac_address;
        let _ = neighbor.interface;
        let _ = neighbor.state;
        let _ = neighbor.is_router;
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_neighbors_and_link_details_are_well_formed() {
    use sinf::network::NeighborState;

    let Some(mut networks) = common::skip_unsupported(Networks::new()) else {
        return;
    };
    networks.refresh(false);
    assert!(networks.iter().any(|(_, data)| data.carrier().is_some()));
    for neighbor in networks.neighbors() {
        if let Some(interface) = neighbor.interface {
            assert!(!interface.is_empty());
        }
        match neighbor.state {
            NeighborState::Reachable => assert!(neighbor.mac_address.is_some()),
            NeighborState::Incomplete => assert!(neighbor.mac_address.is_none()),
            _ => {}
        }
    }
}
