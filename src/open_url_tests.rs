use crate::open_url::build_open_command;

#[test]
fn the_url_is_the_last_argument_and_nothing_runs() {
    let url = "https://example.com/page";
    let command = build_open_command(url);
    let last = command.get_args().last().and_then(|arg| arg.to_str());
    assert_eq!(last, Some(url));
}
