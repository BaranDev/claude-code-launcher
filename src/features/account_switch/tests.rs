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
    let read = |dir: &Path| {
        let name = dir.to_str().unwrap();
        let used = match full.contains(&name) {
            true => 100,
            false => 40,
        };
        (!signed_out.contains(&name)).then(|| limits(used))
    };
    let check = check_accounts(
        profiles,
        Path::new(active),
        Path::new("Main"),
        has_left,
        &read,
    );
    let offer = check.offer?;
    Some((offer.to.name, offer.reason))
}

#[test]
fn a_full_account_offers_the_first_one_with_room_and_a_login() {
    let profiles = two_more(AtLimit::Ask);
    let at_limit = |name: &str| Some((name.to_string(), Reason::Full(FullLimit::FiveHour(100))));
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
        reason: Reason::Full(FullLimit::FiveHour(100)),
        is_automatic,
    }
}

fn read_text(switch: &AccountSwitch, now: Instant) -> String {
    switch.build_popup(now).unwrap().0.text
}

#[test]
fn the_countdown_runs_for_five_seconds() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    let at = |ms: u64| start + Duration::from_millis(ms);
    switch.take_offer(Some(offer(true)));
    switch.follow_countdown(at(200));
    assert_eq!(
        read_text(&switch, at(200)),
        "Main used 100% of its 5 hours. Work opens in 5."
    );
    for step in 1..=9 {
        switch.follow_countdown(at(200 + step * 500));
        switch.take_offer(Some(offer(true)));
    }
    assert!(read_text(&switch, at(4700)).contains("Work opens in 1."));
    assert!(!switch.has_answer());
    switch.follow_countdown(at(5200));
    assert_eq!(switch.take_answer(), Some(SwitchAnswer::Due));
}

#[test]
fn close_to_the_chosen_percentage_it_looks_more_often() {
    let mut profiles = two_more(AtLimit::Ask);
    let check = |profiles: &Profiles, used: u8| {
        let read = |_: &Path| Some(limits(used));
        let main = Path::new("Main");
        check_accounts(profiles, main, main, false, &read).is_close
    };
    assert!(!check(&profiles, 80));
    assert!(check(&profiles, 90));
    assert!(!check(&profiles, 99));
    profiles.switch_at.five_hour_percent = 60;
    assert!(check(&profiles, 50));
    profiles.at_limit = AtLimit::Stay;
    assert!(!check(&profiles, 55));
}

#[test]
fn time_on_another_screen_does_not_count() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    switch.take_offer(Some(offer(true)));
    switch.follow_countdown(start);
    switch.follow_countdown(start + Duration::from_secs(60));
    assert!(!switch.has_answer());
    assert!(read_text(&switch, start + Duration::from_secs(60)).contains("in 5."));
}

#[test]
fn pressing_during_the_countdown_stops_auto_switch() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    switch.take_offer(Some(offer(true)));
    let (popup, _) = switch.build_popup(switch.updated).unwrap();
    assert_eq!(popup.title, "Auto switch");
    assert_eq!(popup.help, "Click or F2 then c turns this off");
    switch.press();
    assert!(switch.take_stop());
    assert!(!switch.take_stop());
    assert!(!switch.has_answer());
    assert!(switch.offer().is_none());
    switch.take_offer(Some(offer(false)));
    assert!(switch.offer().is_none());
    switch.take_offer(Some(offer(true)));
    assert!(switch.offer().is_some());
}

#[test]
fn a_refused_message_comes_back_after_the_limit_is_over() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    switch.take_offer(Some(offer(false)));
    switch.refuse();
    switch.take_offer(Some(offer(false)));
    assert!(switch.offer().is_none());
    switch.take_offer(None);
    switch.take_offer(Some(offer(false)));
    assert!(switch.offer().is_some());
}

fn notice(reason: Reason, to: &str) -> SwitchOffer {
    SwitchOffer {
        to: profile(to),
        reason,
        ..offer(false)
    }
}

#[test]
fn the_message_shows_once_and_opens_the_accounts_when_pressed() {
    let mut switch = AccountSwitch::new(Path::new("launcher"));
    let start = switch.updated;
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let week = |used| Reason::Full(FullLimit::SevenDay(used));
    switch.take_offer(Some(notice(week(98), "Work")));
    switch.follow_countdown(at(0));
    let (popup, share) = switch.build_popup(at(0)).unwrap();
    assert_eq!(popup.title, "Switch accounts?");
    assert_eq!(popup.text, "Main used 98% of its week. Work has room.");
    assert_eq!(share, 1.0);
    for second in 1..=15 {
        switch.follow_countdown(at(second));
    }
    assert!(!switch.has_answer());
    assert!(switch.build_popup(at(15)).is_none());
    switch.take_offer(Some(notice(week(99), "Home")));
    switch.follow_countdown(at(60));
    assert!(switch.build_popup(at(60)).is_none());
    switch.take_offer(Some(notice(week(100), "Home")));
    switch.follow_countdown(at(61));
    assert!(switch.build_popup(at(61)).is_some());
    switch.press();
    assert_eq!(switch.take_answer(), Some(SwitchAnswer::Asked));
    switch.refuse();
    switch.take_offer(Some(notice(week(100), "Work")));
    assert!(switch.offer().is_none());
    let hours = Reason::Full(FullLimit::FiveHour(99));
    switch.take_offer(Some(notice(hours, "Work")));
    assert!(switch.offer().is_some());
}
