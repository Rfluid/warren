use serde::{Deserialize, Serialize};

use crate::default_true;

/// Stable identifier for an agent backend (e.g. "claude").
pub type AgentId = String;

/// The kind of agent backend. Each kind carries its own launch conventions
/// (session flags, how the prompt is delivered); see [`Agent::prompt_delivery`].
/// `Custom` is the escape hatch — an arbitrary command whose launch behavior is
/// described explicitly by [`Agent::custom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    Custom,
}

impl AgentKind {
    /// All currently-supported kinds (drives the UI picker).
    pub fn supported() -> &'static [AgentKind] {
        &[AgentKind::ClaudeCode, AgentKind::Codex, AgentKind::Custom]
    }

    /// Parse from the CLI/string form (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
            "claudecode" | "claude" => Some(Self::ClaudeCode),
            "codex" | "openaicodex" => Some(Self::Codex),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// Human-readable label.
    pub fn label(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Codex => "Codex",
            Self::Custom => "Custom",
        }
    }

    /// Default launch command for this backend.
    pub fn default_command(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
            // No sensible default for a custom command — the user supplies it.
            Self::Custom => "",
        }
    }

    /// Asset path of this backend's icon (resolved by the UI's asset source).
    pub fn icon(&self) -> &'static str {
        match self {
            Self::ClaudeCode => "icons/claude.svg",
            Self::Codex => "icons/openai.svg",
            Self::Custom => "icons/custom.svg",
        }
    }

    /// Whether warren mints + passes a `--session-id`/`--name` for this backend
    /// (Claude Code only — the flags are Claude-specific).
    pub fn mints_session(&self) -> bool {
        matches!(self, Self::ClaudeCode)
    }
}

/// How a backend receives the run prompt on its command line. Built-in kinds
/// have fixed conventions; a [`AgentKind::Custom`] agent picks one explicitly.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromptDelivery {
    /// Trailing positional argument: `cmd … <prompt>`.
    #[default]
    Positional,
    /// After a flag: `cmd … <flag> <prompt>` (e.g. Claude's `-p`).
    Flag(String),
    /// Piped on stdin: `printf %s <prompt> | cmd …`.
    Stdin,
    /// Not placed on the command line at all — only exported as `$WARREN_PROMPT`;
    /// the custom command references it itself.
    EnvOnly,
}

/// Launch configuration for a [`AgentKind::Custom`] agent: whether it runs as an
/// interactive (PTY-backed, resumable) session or a detached headless process,
/// and how its prompt is delivered. Ignored for built-in kinds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomLaunch {
    /// Run interactively in a tmux session (resumable, picker-visible) when true;
    /// otherwise spawn detached/headless (fire-and-forget, output to a run log).
    #[serde(default = "default_true")]
    pub interactive: bool,
    /// How the run prompt reaches the command.
    #[serde(default)]
    pub prompt: PromptDelivery,
}

impl Default for CustomLaunch {
    fn default() -> Self {
        Self {
            interactive: true,
            prompt: PromptDelivery::Positional,
        }
    }
}

/// A runnable agent backend: which tool to launch and how. Agents are machine-
/// local (live in the registry, not a workspace) and reusable across workspaces.
/// The login/subscription stays on the workspace ([`CredentialRef`]); an agent
/// decides *which* binary runs and *how* it is invoked — including its own
/// login/config (e.g. via a `CLAUDE_CONFIG_DIR=… claude` command).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: AgentId,
    pub display_name: String,
    pub kind: AgentKind,
    /// Launch command (e.g. `claude`, or a custom wrapper/path).
    pub command: String,
    /// Whether this is the default agent for new workspaces.
    #[serde(default)]
    pub is_default: bool,
    /// Launch knobs for [`AgentKind::Custom`] agents. `None` for built-in kinds,
    /// which carry their own conventions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomLaunch>,
}

impl Agent {
    /// The custom launch config, or its default for `Custom` agents that predate
    /// the field. Returns `None` for built-in kinds.
    pub fn custom_launch(&self) -> Option<CustomLaunch> {
        match self.kind {
            AgentKind::Custom => Some(self.custom.clone().unwrap_or_default()),
            _ => None,
        }
    }

    /// Whether this agent runs as an interactive (PTY/tmux, resumable) session.
    /// Built-in kinds are interactive; a Custom agent follows its config.
    pub fn is_interactive(&self) -> bool {
        match self.kind {
            AgentKind::ClaudeCode | AgentKind::Codex => true,
            AgentKind::Custom => self.custom_launch().map(|c| c.interactive).unwrap_or(true),
        }
    }

    /// How the run prompt is delivered for this agent, given whether the run is
    /// headless (`-p`/`exec`) or interactive (positional).
    pub fn prompt_delivery(&self, headless: bool) -> PromptDelivery {
        match self.kind {
            AgentKind::ClaudeCode => {
                if headless {
                    PromptDelivery::Flag("-p".to_string())
                } else {
                    PromptDelivery::Positional
                }
            }
            // Codex is positional in both modes; the headless subcommand (`exec`)
            // is handled separately by the runner.
            AgentKind::Codex => PromptDelivery::Positional,
            AgentKind::Custom => self.custom_launch().map(|c| c.prompt).unwrap_or_default(),
        }
    }

    /// The subcommand inserted right after the command for a headless run (Codex
    /// uses `exec`), or `None`.
    pub fn headless_subcommand(&self) -> Option<&'static str> {
        match self.kind {
            AgentKind::Codex => Some("exec"),
            _ => None,
        }
    }
}
