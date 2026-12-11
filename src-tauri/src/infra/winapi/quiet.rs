use std::process::Command;

/// Create a `Command` that will not flash a console window on Windows.
///
/// Child console programs (docker, mvn.cmd, `cmd /C`, ...) allocate a fresh
/// console window when spawned from a GUI app; `CREATE_NO_WINDOW` suppresses
/// that. Everything the app runs must go through this helper.
pub fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}