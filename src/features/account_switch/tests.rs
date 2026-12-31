use super::*;
use crate::account::limits::LimitWindow;

fn limits(used_percent: u8) -> UsageLimits {
    UsageLimits {
        five_hour: Some(LimitWindow {
            used_percent,
            resets_ms: None,
        }),
        seven_day: None,
    }
}

fn profile(name: &str) -> Profile {
    Profile {
        name: name.to_string(),
        dir: PathBuf::from(name),
    }
}

fn two_more(at_limit: AtLimit) -> Profiles {
    Profiles {
        at_limit,
        others: vec![profile("Work"), profile("Home")],
        ..Profiles::default()
    }
}

fn find(
    profiles: &Profiles,
    active: &str,
    has_left: bool,
    full: &[&str],
    signed_out: &[&str],
) -> Option<(String, Reason)> {
    let read = |dir: &Path, _: bool| {
        let name = dir.to_str().unwrap();
        let used = match full.contains(&name) {
            true => 100,
            false => 40,
        };
        (!signed_out.contains(&name)).then(|| limits(used))
    };
    let offer = find_offer(
        profiles,
        Path::new(active),
        Path::new("Main"),
        has_left,
        &read,
    )?;
    Some((offer.to.name, offer.reason))
}

#[test]
fn a_full_account_offers_the_first_one_with_room_and_a_login() {
    let profiles = two_more(AtLimit::Ask);
    let at_limit = |name: &str| Some((name.to_string(), Reason::AtLimit));
    assert_eq!(find(&profiles, "Main", false, &[], &[]), None);
    let from_main = |full: &[&str], out: &[&str]| find(&profiles, "Main", false, full, out);
    assert_eq!(from_main(&["Main"], &[]), at_limit("Work"));
    assert_eq!(from_main(&["Main"], &["Work"]), at_limit("Home"));
    assert_eq!(from_main(&["Main", "Work"], &[]), at_limit("Home"));
    assert_eq!(from_main(&["Main", "Work", "Home"], &[]), None);
    assert_eq!(
        find(&profiles, "Work", false, &["Work"], &[]),
        at_limit("Main")
    );
    let off = two_more(AtLimit::Stay);
    assert_eq!(find(&off, "Main", false, &["Main"], &[]), None);
    let alone = Profiles::default();
    assert_eq!(find(&alone, "Main", false, &["Main"], &[]), None);
}

#[test]
fn main_comes_back_first_only_after_a_limit_and_only_by_itself() {
    let back = |name: &str| Some((name.to_string(), Reason::HasRoomAgain));
    let automatic = two_more(AtLimit::Switch);
    assert_eq!(find(&automatic, "Home", true, &[], &[]), back("Main"));
    assert_eq!(find(&automatic, "Home", true, &["Main"], &[]), back("Work"));
    assert_eq!(find(&automatic, "Main", true, &[], &[]), None);
    assert_eq!(find(&automatic, "Home", false, &[], &[]), None);
    let asking = two_more(AtLimit::Ask);
    assert_eq!(find(&asking, "Home", true, &[], &[]), None);
}

fn offer(is_automatic: bool) -> SwitchOffer {
    SwitchOffer {
        from: "Main".to_string(),
        to: profile("Work"),
        reason: Reason::AtLimit,
        is_automatic,
    }
}

fn read_text(switch: &AccountSwitch, now: Instant) -> String {
    switch.build_popup(now).unwrap().0.text
}

#[test]
fn the_countdown_waits_for_a_busy_chat_and_then_runs_for_five_seconds() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    let at = |ms: u64| start + Duration::from_millis(ms);
    switch.take_offer(Some(offer(true)));
    switch.follow_countdown(Some("Shop".to_string()), at(100));
    assert_eq!(
        read_text(&switch, at(100)),
        "Main is at its limit. Work opens when Shop is done."
    );
    switch.follow_countdown(None, at(200));
    assert_eq!(
        read_text(&switch, at(200)),
        "Main is at its limit. Work opens in 5."
    );
    for step in 1..=9 {
        switch.follow_countdown(None, at(200 + step * 500));
    }
    assert_eq!(
        read_text(&switch, at(4700)),
        "Main is at its limit. Work opens in 1."
    );
    assert!(!switch.has_answer());
    switch.follow_countdown(None, at(5200));
    assert_eq!(switch.take_answer(), Some(SwitchAnswer::Due));
}

#[test]
fn time_on_another_screen_does_not_count() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    switch.take_offer(Some(offer(true)));
    switch.follow_countdown(None, start);
    switch.follow_countdown(None, start + Duration::from_secs(60));
    assert!(!switch.has_answer());
    assert!(read_text(&switch, start + Duration::from_secs(60)).ends_with("in 5."));
}

#[test]
fn staying_hides_the_offer_until_the_limit_is_over() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    switch.take_offer(Some(offer(true)));
    switch.press();
    assert!(switch.offer().is_none());
    assert!(!switch.has_answer());
    switch.take_offer(Some(offer(true)));
    assert!(switch.offer().is_none());
    switch.take_offer(None);
    switch.take_offer(Some(offer(true)));
    assert!(switch.offer().is_some());
}

#[test]
fn without_the_automatic_choice_it_stays_and_asks_when_pressed() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    switch.take_offer(Some(offer(false)));
    switch.follow_countdown(None, start + Duration::from_secs(1));
    assert!(!switch.has_answer());
    let (popup, share) = switch.build_popup(start).unwrap();
    assert_eq!(popup.text, "Main is at its limit. Work is next.");
    assert_eq!(share, 1.0);
    switch.press();
    assert_eq!(switch.take_answer(), Some(SwitchAnswer::Asked));
}

#[test]
fn a_switch_that_did_not_work_says_why_and_waits_for_a_press() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    switch.take_offer(Some(offer(true)));
    switch.hold("Shop has a message you did not send.".to_string());
    switch.follow_countdown(None, start + Duration::from_secs(9));
    assert!(!switch.has_answer());
    assert_eq!(
        read_text(&switch, start),
        "Main is at its limit. Work is next. Shop has a message you did not send."
    );
    switch.press();
    assert_eq!(switch.take_answer(), Some(SwitchAnswer::Due));
}
