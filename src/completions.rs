//! Scripts that let a shell complete the command line. `cli/tests.rs` checks that they know every option.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

impl Shell {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "bash" => Some(Shell::Bash),
            "zsh" => Some(Shell::Zsh),
            "fish" => Some(Shell::Fish),
            _ => None,
        }
    }

    pub fn script(self) -> &'static str {
        match self {
            Shell::Bash => include_str!("completions/marina-port.bash"),
            Shell::Zsh => include_str!("completions/marina-port.zsh"),
            Shell::Fish => include_str!("completions/marina-port.fish"),
        }
    }
}
