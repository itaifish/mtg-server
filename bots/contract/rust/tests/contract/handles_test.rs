use mtg_bots_contract::handles::{HandleAllocator, Sighting};
use mtg_bots_contract::view::Handle;

fn sighting(engine: u32, public: &'static str) -> Sighting<u32, &'static str> {
    Sighting { engine, public }
}

#[test]
fn objects_seen_together_get_handles_in_public_order() {
    let mut first = HandleAllocator::default();
    let mut second = HandleAllocator::default();
    let library_order = [sighting(9, "c"), sighting(3, "a"), sighting(5, "b")];
    let other_order = [sighting(5, "b"), sighting(9, "c"), sighting(3, "a")];
    let handles = first.observe(&library_order);
    assert_eq!(handles, [Handle(2), Handle(0), Handle(1)]);
    let again = second.observe(&other_order);
    assert_eq!(again, [Handle(1), Handle(2), Handle(0)]);
}

#[test]
fn handles_follow_first_sight_and_survive_later_observations() {
    let mut allocator = HandleAllocator::default();
    allocator.observe(&[sighting(1, "z")]);
    let handles = allocator.observe(&[sighting(2, "a"), sighting(1, "z")]);
    assert_eq!(handles, [Handle(1), Handle(0)]);
}

#[test]
fn a_forgotten_object_gets_a_new_handle() {
    let mut allocator = HandleAllocator::default();
    allocator.observe(&[sighting(1, "a")]);
    allocator.forget(&1);
    assert_eq!(allocator.observe(&[sighting(1, "a")]), [Handle(1)]);
}
