use std::process::Command;

#[test]
fn invalid_arguments_report_usage_and_exit_with_status_two() {
    let cases: &[&[&str]] = &[
        &[],
        &["run"],
        &["unknown", "/dev/hidraw0"],
        &["run", "hidraw0"],
        &["run", "/dev/hidrawoops"],
        &["run", "/dev/input/event0"],
        &["run", "/dev/hidraw0", "extra"],
    ];

    for args in cases {
        let output = Command::new(env!("CARGO_BIN_EXE_ak820-keepalive"))
            .args(*args)
            .output()
            .expect("failed to launch daemon");

        assert_eq!(output.status.code(), Some(2), "arguments: {args:?}");
        assert!(output.stdout.is_empty(), "arguments: {args:?}");
        assert_eq!(
            String::from_utf8(output.stderr).expect("usage must be UTF-8"),
            "usage: ak820-keepalive run /dev/hidrawN\n",
            "arguments: {args:?}"
        );
    }
}
