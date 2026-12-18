use claude_launcher::app;
use claude_launcher::features::picker::Outcome;

fn protocol_line(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Resume { dir, id } => Some(format!("resume\t{dir}\t{id}")),
        Outcome::NewChat { dir } => Some(format!("new\t{dir}\t")),
        Outcome::SwitchSkin(_) | Outcome::Leave => None,
    }
}

fn main() {
    let outcome = app::run();
    if let Some(line) = protocol_line(&outcome) {
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_lines() {
        assert_eq!(
            protocol_line(&Outcome::Resume {
                dir: "D:\\git clones\\x".into(),
                id: "abc".into()
            }),
            Some("resume\tD:\\git clones\\x\tabc".into())
        );
        assert_eq!(
            protocol_line(&Outcome::NewChat { dir: "/tmp".into() }),
            Some("new\t/tmp\t".into())
        );
        assert_eq!(protocol_line(&Outcome::Leave), None);
        assert_eq!(protocol_line(&Outcome::SwitchSkin("x".into())), None);
    }
}
