use civcraft_plug::{CIVCRAFT, Event, HOT_PLUG};
use lance_graph_contract::canonical_node::ReadMode;
use lance_graph_contract::hotplug::{ActivationDrift, CapabilityAuthority, HotPlug};
use lance_graph_ogar::OgarAuthority;

#[test]
fn ogar_activates_the_plug_and_says_how_its_rows_are_read() {
    let activation = OgarAuthority.activate(&HOT_PLUG).expect("the plug fits");
    assert_eq!(activation.concepts, [("civcraft".to_owned(), CIVCRAFT)]);
    assert_eq!(
        activation.read_mode_for(CIVCRAFT),
        Ok(ReadMode::PLUG_AND_PLAY_V3)
    );
}

#[test]
fn a_game_that_ogar_does_not_know_is_refused() {
    let next = HotPlug {
        classids: &[0x1BFF],
        ..HOT_PLUG
    };
    let refused = OgarAuthority.activate(&next);
    assert_eq!(refused, Err(ActivationDrift::UnknownClassid(0x1BFF)));
}

#[test]
fn every_event_stands_where_ogar_has_it() {
    let class = ogar_vocab::civcraft();
    let ours: Vec<_> = Event::ALL.iter().map(|e| (*e as usize, e.name())).collect();
    let theirs = class.attributes.iter().map(|a| a.name.as_str());
    assert_eq!(ours, theirs.enumerate().collect::<Vec<_>>());
}
