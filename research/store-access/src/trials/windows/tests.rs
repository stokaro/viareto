use super::*;
use crate::{Owned, Platform, Revoked, edition::trial::Trial};
use ::windows::core::Error;
use std::time::Duration;

const TICK: Duration = Duration::from_nanos(100);
const TERM: Duration = Duration::from_hours(336);

fn start() -> SystemTime {
    UNIX_EPOCH + Duration::new(1_767_225_600, 765_432_100)
}

fn marker() -> TrialProduct {
    TrialProduct {
        product: "TRIALPRODUCT".into(),
        sku: "TRIALPRODUCT/0001".into(),
    }
}

fn receipt() -> Receipt {
    Receipt {
        licensed_sku: "TRIALPRODUCT/0001".into(),
        product: "TRIALPRODUCT".into(),
        kind: "Durable".into(),
        owned: true,
        skus: vec![Sku {
            id: "TRIALPRODUCT/0001".into(),
            subscription: false,
            store_trial: false,
            // A WinRT DateTime counts 100 ns ticks from 1601, unlike Unix time.
            acquired: Some(DateTime::from_ticks(134_116_992_007_654_321)),
        }],
    }
}

fn restore(reply: Result<Option<Receipt>>, now: SystemTime) -> Desktop {
    let mut app = Desktop::start(Platform::Windows);
    let account = app.access.session;
    marker().apply(&mut app, account, reply, now);
    assert!(!app.access.unlocked());
    app
}

#[test]
fn the_two_store_maps_use_different_keys() {
    use std::collections::BTreeMap;

    // Real WinRT map interfaces backed by synthetic values. Only the keys
    // are significant. This also catches an accidental lookup by suffix.
    let map = |rows: &[(&str, u32)]| {
        let data: BTreeMap<_, _> = rows.iter().map(|(k, v)| (HSTRING::from(*k), *v)).collect();
        IMapView::<HSTRING, u32>::from(data)
    };
    let products = map(&[("TRIALPRODUCT", 1), ("PAIDPRODUCT", 2)]);
    let licenses = map(&[
        ("TRIALPRODUCT/0002", 3),
        ("TRIALPRODUCT/0001", 4),
        ("PAIDPRODUCT/0001", 5),
    ]);
    let trial = marker();
    assert_eq!(trial.pair(&products, &licenses).unwrap(), Some((1, 4)));
    assert_eq!(trial.pair(&licenses, &products).unwrap(), None);
    assert_eq!(trial.pair(&map(&[]), &licenses).unwrap(), None);
    assert_eq!(trial.pair(&products, &map(&[])).unwrap(), None);
    let unrelated = map(&[
        ("0001", 1),
        ("TRIALPRODUCT/0002", 2),
        ("PAIDPRODUCT/0001", 3),
    ]);
    assert_eq!(trial.pair(&products, &unrelated).unwrap(), None);
}

#[test]
fn the_acquisition_is_a_start_date_even_with_a_permanent_license() {
    let end = start() + TERM;
    let mut r = receipt();
    let mut other = r.skus[0].clone();
    other.id = "TRIALPRODUCT/0002".into();
    other.acquired = Some(DateTime::UNIX_EPOCH);
    r.skus.insert(0, other);
    let mut app = restore(Ok(Some(r)), start());
    app.expect_access(true);
    assert_eq!(app.edition().trial().deadline(), Some(end));
    let account = app.access.session;
    marker().apply(&mut app, account, Ok(Some(receipt())), end - TICK);
    app.expect_access(true);
    marker().apply(&mut app, account, Ok(Some(receipt())), end);
    app.expect_access(false);
    assert_eq!(app.edition().trial(), Trial::Ended);
    restore(Ok(Some(receipt())), end - TICK).expect_access(true);
    restore(Ok(Some(receipt())), end).expect_access(false);
    restore(Ok(Some(receipt())), end + TICK).expect_access(false);
}

#[test]
fn ownership_must_match_one_specific_add_on_and_sku() {
    let cases: &[fn(&mut Receipt)] = &[
        |r| r.product = "PAIDPRODUCT".into(),
        |r| r.kind = "Consumable".into(),
        |r| r.owned = false,
        |r| r.licensed_sku = "TRIALPRODUCT".into(),
        |r| r.licensed_sku = "PAIDPRODUCT/0001".into(),
        |r| r.licensed_sku = "TRIALPRODUCT/0002".into(),
        |r| r.skus.clear(),
        |r| r.skus[0].id = "TRIALPRODUCT/0002".into(),
        |r| r.skus[0].subscription = true,
        |r| r.skus[0].store_trial = true,
        |r| r.skus[0].acquired = None,
        |r| r.skus[0].acquired = Some(DateTime::MIN),
        |r| r.skus[0].acquired = Some(DateTime::MAX),
        |r| {
            let mut other = r.skus[0].clone();
            other.acquired = Some(DateTime::UNIX_EPOCH);
            r.skus.push(other);
        },
    ];
    for change in cases {
        let mut r = receipt();
        change(&mut r);
        let app = restore(Ok(Some(r)), start());
        app.expect_access(false);
        assert_eq!(app.edition().trial(), Trial::Unknown);
    }
    restore(Ok(None), start()).expect_access(false);
    restore(Err(Error::empty()), start()).expect_access(false);
}

#[test]
fn a_failed_or_inconsistent_read_cannot_move_the_deadline() {
    let mut app = restore(Ok(Some(receipt())), start() - TICK);
    app.expect_access(false);
    let account = app.access.session;
    marker().apply(&mut app, account, Ok(Some(receipt())), start());
    app.expect_access(true);
    let mut later = receipt();
    later.skus[0].acquired = Some(DateTime::try_from(start() + TICK).unwrap());
    let end = start() + TERM;
    for result in [Ok(None), Ok(Some(later)), Err(Error::empty())] {
        marker().apply(&mut app, account, result, end - TICK);
        assert_eq!(app.edition().trial().deadline(), Some(end));
        app.expect_access(true);
    }
    marker().apply(&mut app, account, Err(Error::empty()), end);
    app.expect_access(false);
}

#[test]
fn a_previous_account_cannot_start_a_trial_or_pause_the_clock() {
    let mut app = Desktop::start(Platform::Windows);
    let old = app.access.session;
    app.access.switch_account();
    let current = app.access.session;
    marker().apply(&mut app, old, Ok(Some(receipt())), start());
    app.expect_access(false);
    marker().apply(&mut app, current, Ok(Some(receipt())), start());
    app.expect_access(true);
    marker().apply(&mut app, old, Ok(Some(receipt())), start() + TERM);
    app.expect_access(false);
}

#[test]
fn a_verified_purchase_survives_expiration_of_the_trial() {
    let mut app = restore(Ok(Some(receipt())), start());
    let account = app.access.session;
    app.access.changed(account, Owned);
    marker().apply(&mut app, account, Ok(Some(receipt())), start() + TERM);
    app.expect_access(true);
    app.access.changed(account, Revoked);
    app.expect_access(false);
}
