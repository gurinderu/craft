use super::super::command::recognize;

#[test]
fn a_wrapper_s_flag_that_takes_no_value_leaves_the_next_word_its_command() {
    for command in [
        "sudo -E echo gh pr comment 7",
        "sudo --preserve-env echo gh pr comment 7",
        "env -i echo gh pr comment 7",
        "env --ignore-environment echo gh pr comment 7",
        "time -p echo gh pr comment 7",
        "xargs -0 echo gh pr comment 7",
        "nohup -- echo gh pr comment 7",
        "command -p echo gh pr comment 7",
        "sudo -u x -- echo gh pr comment 7",
        "timeout -s KILL 30 -- echo gh pr comment 7",
        "nohup -- -E gh pr comment 7",
    ] {
        assert_eq!(recognize(command), None, "{command}");
    }
}

#[test]
fn a_wrapper_s_option_that_takes_a_value_takes_the_next_word() {
    for command in [
        "sudo --user x gh pr comment 7",
        "sudo -g wheel -E gh pr comment 7",
        "env -u X -C /tmp gh pr comment 7",
        "timeout --signal KILL 30 gh pr comment 7",
        "timeout -k 5 30 gh pr comment 7",
        "xargs -I {} gh pr comment 7",
        "xargs -0 -n 1 gh pr comment 7",
        "stdbuf -o L gh pr comment 7",
        "time -o t.txt gh pr comment 7",
        "nohup -- gh pr comment 7",
        "sudo -- gh pr comment 7",
        "env -- A=1 gh pr comment 7",
        "sudo -- env -i gh pr comment 7",
        "sudo -E timeout -s KILL 30 gh pr comment 7",
    ] {
        assert!(recognize(command).is_some(), "{command}");
    }
}

#[test]
fn a_cluster_of_short_options_takes_the_next_word_only_when_its_valued_letter_is_last() {
    for command in [
        "sudo -Eu root gh pr comment 7",
        "sudo -iu x gh pr comment 7",
        "sudo -nu deploy gh pr comment 7",
        "xargs -0I {} gh pr comment 7",
        "sudo -uroot gh pr comment 7",
        "env -iu X gh pr comment 7",
    ] {
        assert!(recognize(command).is_some(), "{command}");
    }
    for command in [
        "sudo -uroot echo gh pr comment 7",
        "sudo -En echo gh pr comment 7",
        "xargs -I{} echo gh pr comment 7",
    ] {
        assert_eq!(recognize(command), None, "{command}");
    }
}
